#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod appearance;
mod attendance_view;
#[cfg(target_os = "linux")]
mod desktop_theme;
mod grade_view;
mod home_view;
mod icons;
mod locale;
mod motion;
mod navigation;
mod profile_view;
mod schedule_view;
mod settings;
mod smoke;
mod student_switcher;
mod topbar;

use appearance::Palette;
use eframe::egui::{self, RichText};
use locale::{Locale, Message};
use open_sime_desktop::{
    LoadError, View,
    app::{AccountState, App, SyncState},
    grades::Period,
    portal::{
        Role,
        client::{PortalClient, PortalData, PortalQuery},
        documents::Documents,
        http::Https,
        login::{LoginError, SignedIn, sign_in},
        remember,
    },
    timetable::{CalendarRange, LocalDate, school_time_at_unix_seconds},
    worker::AgendaTransport,
};
use std::{
    cell::Cell,
    collections::HashMap,
    path::PathBuf,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use zeroize::Zeroizing;

type LivePortal = PortalClient<Https, Documents>;

trait DesktopPortal: AgendaTransport<Query = PortalQuery, Data = PortalData> + Sized + 'static {
    fn connect() -> Result<Self, LoginError>;
    fn resume(path: &std::path::Path) -> Result<SignedIn<Self>, LoginError>;
    fn save(path: &std::path::Path, signed: &SignedIn<Self>) -> bool;
}

impl DesktopPortal for LivePortal {
    fn connect() -> Result<Self, LoginError> {
        Ok(Self::new(Https::new()?, Documents))
    }

    fn resume(path: &std::path::Path) -> Result<SignedIn<Self>, LoginError> {
        remember::resume(path)
    }

    fn save(path: &std::path::Path, signed: &SignedIn<Self>) -> bool {
        remember::save(path, signed).is_ok()
    }
}

#[derive(Clone, Copy, Hash, PartialEq)]
enum Section {
    Timetable,
    Grades,
    Attendance,
    Homework,
    Profile,
    Home,
}

impl Section {
    fn title(self, locale: Locale) -> &'static str {
        match self {
            Self::Home => locale.text(Message::TabHome),
            Self::Timetable => locale.text(Message::TabTimetable),
            Self::Grades => locale.text(Message::TabMarks),
            Self::Attendance => locale.text(Message::TabAbsences),
            Self::Homework => locale.text(Message::TabHomework),
            Self::Profile => locale.text(Message::TabProfile),
        }
    }
}

struct OpenSubject {
    student: String,
    label: String,
    trigger: egui::Id,
    motion: motion::ModalMotion,
    open_homework: bool,
}

struct HomeworkFilter {
    student: String,
    subject: String,
    focus: bool,
}

impl HomeworkFilter {
    fn for_student(&mut self, student: &str) -> Option<(&str, bool)> {
        (self.student == student).then(|| (self.subject.as_str(), std::mem::take(&mut self.focus)))
    }
}

struct SectionEntrance {
    section: Section,
    springs: Option<[motion::Spring; 2]>,
}

struct Desktop<T: DesktopPortal = LivePortal> {
    agenda: App<T>,
    username: String,
    password: String,
    parent: bool,
    password_visible: bool,
    remember_session: bool,
    session_file: Option<PathBuf>,
    restoring_session: bool,
    restore_retry_at: Option<Instant>,
    remember_failed: Arc<AtomicBool>,
    settings: settings::Settings,
    student_labels: HashMap<String, student_switcher::StudentLabels>,
    subject_details: Option<OpenSubject>,
    restore_subject_focus: Option<egui::Id>,
    section: Section,
    section_entered: Option<SectionEntrance>,
    scroll_to_top: bool,
    timetable_day: Option<LocalDate>,
    attendance_period: Option<Period>,
    homework_filter: Option<HomeworkFilter>,
    error: Option<Message>,
}

impl Desktop {
    fn new(settings: settings::Settings, session_file: Option<PathBuf>) -> Self {
        Self::with_portal(settings, session_file)
    }
}

impl<T: DesktopPortal> Desktop<T> {
    fn with_portal(settings: settings::Settings, session_file: Option<PathBuf>) -> Self {
        Self {
            agenda: App::default(),
            username: String::new(),
            password: String::new(),
            parent: true,
            password_visible: false,
            remember_session: session_file.is_some(),
            session_file,
            restoring_session: false,
            restore_retry_at: None,
            remember_failed: Arc::default(),
            settings,
            student_labels: HashMap::new(),
            subject_details: None,
            restore_subject_focus: None,
            section: Section::Home,
            section_entered: None,
            scroll_to_top: false,
            timetable_day: None,
            attendance_period: None,
            homework_filter: None,
            error: None,
        }
    }

    fn update_account_view(&mut self, previous: AccountState, current: AccountState) {
        if current == AccountState::SignedIn {
            self.restoring_session = false;
            if previous != AccountState::SignedIn {
                self.section = Section::Home;
                self.section_entered = None;
                self.scroll_to_top = true;
                self.timetable_day = None;
            }
        } else {
            self.student_labels.clear();
            self.attendance_period = None;
            self.homework_filter = None;
            self.scroll_to_top = false;
            self.section_entered = None;
        }
    }

    fn restore_session(&mut self, ctx: &egui::Context) {
        self.restore_retry_at = None;
        let Some(path) = self
            .session_file
            .clone()
            .filter(|path| !matches!(path.try_exists(), Ok(false)))
        else {
            self.restoring_session = false;
            return;
        };
        let ctx = ctx.clone();
        self.restoring_session = true;
        if self
            .agenda
            .start_session(move || T::resume(&path), move || ctx.request_repaint())
            .is_err()
        {
            self.restoring_session = false;
            self.error = Some(Message::AuthRestoreFailed);
        }
    }

    fn saved_session_retry_delay(&mut self, now: Instant, focused: bool) -> Option<Duration> {
        const RESTORE_INTERVAL: Duration = Duration::from_secs(60);
        if !self.restoring_session
            || !matches!(
                self.agenda.account_state(),
                AccountState::SignInFailed(
                    LoginError::SavedSessionUnreachable | LoginError::RateLimited { .. }
                )
            )
        {
            self.restore_retry_at = None;
            return None;
        }
        let due = *self.restore_retry_at.get_or_insert(now + RESTORE_INTERVAL);
        (focused && self.username.is_empty() && self.password.is_empty()).then(|| {
            due.saturating_duration_since(now)
                .max(self.agenda.retry_after())
        })
    }

    fn forget_session(&mut self) -> bool {
        let failed = self
            .session_file
            .as_deref()
            .is_some_and(|path| remember::forget(path).is_err());
        if failed {
            self.error = Some(Message::AuthForgetFailed);
        } else if self.error == Some(Message::AuthForgetFailed) {
            self.error = None;
        }
        !failed
    }

    fn logout(&mut self) {
        if self.agenda.account_state() != AccountState::SignedIn || !self.forget_session() {
            return;
        }
        self.agenda.logout();
        self.student_labels.clear();
        self.attendance_period = None;
        self.homework_filter = None;
        self.subject_details = None;
        self.username.clear();
        self.parent = true;
        self.remember_session = self.session_file.is_some();
        self.remember_failed.store(false, Ordering::Relaxed);
        self.restoring_session = false;
    }

    fn query(&self, today: LocalDate) -> PortalQuery {
        match self.section {
            Section::Grades => PortalQuery::Grades,
            Section::Timetable => {
                CalendarRange::school_week(schedule_view::selected_day(self.timetable_day, today))
                    .map_or(PortalQuery::Overview, PortalQuery::Timetable)
            }
            _ => PortalQuery::Overview,
        }
    }

    fn login(&mut self, ui: &mut egui::Ui) {
        let p = Palette::current(ui.ctx());
        let bounds = ui.max_rect();
        let time = motion::decoration_time(ui.ctx());
        for (center, radius, turn_seconds, color) in [
            (
                bounds.left_top() + egui::vec2(80.0, 100.0),
                272.0,
                52.0,
                p.primary_container,
            ),
            (
                bounds.right_bottom() - egui::vec2(70.0, 60.0),
                224.0,
                -44.0,
                p.tertiary_container,
            ),
        ] {
            let angle = motion::decoration_angle(time, turn_seconds);
            let star = appearance::scallop_mesh(center, radius, angle, color);
            ui.painter().add(egui::Shape::mesh(star));
        }
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(((bounds.height() - 514.0) * 0.5).max(20.0));
                ui.vertical_centered(|ui| {
                    let width = (ui.available_width() - 40.0).clamp(280.0, 440.0);
                    ui.allocate_ui_with_layout(
                        egui::vec2(width, 0.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_width(width);
                            egui::Frame::new()
                                .fill(p.low)
                                .corner_radius(44)
                                .shadow(egui::epaint::Shadow {
                                    offset: [0, 8],
                                    blur: 32,
                                    spread: 0,
                                    color: egui::Color32::from_black_alpha(15),
                                })
                                .inner_margin(egui::Margin::symmetric(28, 32))
                                .show(ui, |ui| {
                                    ui.set_width(width - 56.0);
                                    self.login_card(ui, p);
                                });
                        },
                    );
                });
                ui.add_space(20.0);
            });
    }

    fn login_card(&mut self, ui: &mut egui::Ui, p: Palette) {
        let locale = Locale::current(ui.ctx());
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(46.0), egui::Sense::hover());
            appearance::scallop(ui.painter(), rect.center(), 18.0, p.primary);
            ui.label(appearance::display("Open SIME", 22.0));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let settings = topbar::icon_button(
                    ui,
                    icons::Icon::Settings,
                    locale.text(Message::SettingsTitle),
                );
                if settings.clicked() {
                    self.settings.open(settings.id);
                }
            });
        });
        ui.add_space(20.0);
        ui.label(appearance::display(locale.text(Message::AuthTitle), 36.0));
        ui.label(
            RichText::new(locale.text(Message::AuthLead))
                .size(16.0)
                .color(p.muted),
        );
        ui.add_space(20.0);
        if let Some(student) = appearance::segmented_pair(
            ui,
            ui.available_width(),
            !self.parent,
            [
                locale.text(Message::RoleParent),
                locale.text(Message::RoleStudent),
            ],
        ) {
            self.parent = !student;
        }
        ui.add_space(10.0);
        let busy = self.agenda.account_state() == AccountState::SigningIn;
        let wait = self.agenda.retry_after();
        ui.add_enabled_ui(!busy, |ui| {
            let width = ui.available_width();
            let missing = self.error == Some(Message::AuthMissing);
            let username = login_field(
                ui,
                locale.text(Message::Username),
                missing && self.username.trim().is_empty(),
                &mut self.username,
                None,
            );
            ui.add_space(8.0);
            let password = login_field(
                ui,
                locale.text(Message::Password),
                missing && self.password.is_empty(),
                &mut self.password,
                Some(&mut self.password_visible),
            );
            if missing && (username.changed() || password.changed()) {
                self.error = None;
                ui.ctx().request_repaint();
            }
            if self.error == Some(Message::AuthMissing) {
                let text = locale.text(Message::AuthMissing);
                let notice = ui.label(RichText::new(text).color(p.error));
                ui.ctx().accesskit_node_builder(notice.id, |node| {
                    node.set_role(egui::accesskit::Role::Alert);
                    node.clear_value();
                    node.set_label(text);
                    node.set_live(egui::accesskit::Live::Assertive);
                });
            }
            ui.add_space(8.0);
            if self.session_file.is_some() {
                remember_session_checkbox(
                    ui,
                    &mut self.remember_session,
                    locale.text(Message::AuthRemember),
                    p,
                );
            }
            let submit = ui
                .vertical_centered(|ui| {
                    ui.add_enabled(
                        wait.is_zero(),
                        appearance::pill(
                            appearance::display(
                                if busy {
                                    locale.text(Message::LoginChecking)
                                } else {
                                    locale.text(Message::LoginSubmit)
                                },
                                15.0,
                            )
                            .color(p.on_primary),
                            p.primary,
                            25,
                        )
                        .stroke(p.control_border())
                        .min_size(egui::vec2(width, 50.0)),
                    )
                })
                .inner;
            if submit.gained_focus() && !ui.clip_rect().contains_rect(submit.rect) {
                submit.scroll_to_me(None);
            }
            if busy || !ui.memory(|memory| memory.allows_interaction(ui.layer_id())) {
                return;
            }
            let enter = ui.input(|input| input.key_pressed(egui::Key::Enter));
            if enter && username.lost_focus() {
                focus_login_field(&password);
                return;
            }
            if wait.is_zero() && (submit.clicked() || (enter && password.lost_focus())) {
                if self.username.trim().is_empty() || self.password.is_empty() {
                    self.error = Some(Message::AuthMissing);
                    focus_login_field(if self.username.trim().is_empty() {
                        &username
                    } else {
                        &password
                    });
                    return;
                }
                if !self.forget_session() {
                    return;
                }
                self.restoring_session = false;
                self.password_visible = false;
                let ctx = ui.ctx().clone();
                let role = if self.parent {
                    Role::Parent
                } else {
                    Role::Student
                };
                let username = self.username.clone();
                let password = Zeroizing::new(std::mem::take(&mut self.password));
                let path = self.session_file.clone().filter(|_| self.remember_session);
                let remember_failed = Arc::clone(&self.remember_failed);
                remember_failed.store(false, Ordering::Relaxed);
                self.error = self
                    .agenda
                    .start_session(
                        move || {
                            let signed = sign_in(T::connect()?, role, &username, &password)?;
                            drop(password);
                            if let Some(path) = path
                                && !T::save(&path, &signed)
                            {
                                remember_failed.store(true, Ordering::Relaxed);
                            }
                            Ok(signed)
                        },
                        move || ctx.request_repaint(),
                    )
                    .err()
                    .map(|_| Message::AuthStartFailed);
            }
        });
        if busy {
            appearance::spinner(ui);
        }
        if !wait.is_zero() {
            ui.label(locale.format(
                Message::RetryIn,
                &[("count", wait.as_secs().saturating_add(1).to_string())],
            ));
            ui.ctx().request_repaint_after(Duration::from_secs(1));
        }
        let state_message = match self.agenda.account_state() {
            AccountState::SignInFailed(LoginError::Rejected) => {
                Some(Message::ErrInvalidCredentials)
            }
            AccountState::SignInFailed(LoginError::SavedSessionExpired) => {
                Some(Message::ErrSessionExpired)
            }
            AccountState::SignInFailed(
                LoginError::SavedSessionUnreachable | LoginError::RateLimited { .. },
            ) if self.restoring_session && wait.is_zero() => Some(Message::AuthRestoreWaiting),
            AccountState::SignInFailed(_) if self.restoring_session && wait.is_zero() => {
                Some(Message::AuthRestoreFailed)
            }
            AccountState::SignInFailed(_) if wait.is_zero() => Some(Message::AuthFailed),
            AccountState::SessionExpired => Some(Message::ErrSessionExpired),
            _ => None,
        };
        if let Some(error) = self.error.or(state_message)
            && error != Message::AuthMissing
        {
            ui.label(locale.text(error));
        }
    }

    fn signed_in(&mut self, ui: &mut egui::Ui, focused: bool) {
        let locale = Locale::current(ui.ctx());
        let Some(current) = self.agenda.selected_student() else {
            return;
        };
        let student = current.to_owned();
        if let Some(PortalData::Overview(data)) = verified(self.agenda.data(&PortalQuery::Overview))
        {
            let labels = match self.student_labels.get_mut(&student) {
                Some(labels) => labels,
                None => self.student_labels.entry(student.clone()).or_default(),
            };
            labels.update(
                data.profile.name.as_deref(),
                data.profile.class_name.as_deref(),
            );
        }
        let details = self.student_labels.get(&student);
        let roster_name = self
            .agenda
            .students()
            .iter()
            .find(|item| item.id == student)
            .and_then(|entry| entry.name.as_deref());
        let name = details
            .and_then(student_switcher::StudentLabels::name)
            .or(roster_name);
        let parent_session = matches!(self.agenda.account_role(), Some(Role::Parent));
        let avatar = if parent_session {
            locale.text(Message::RoleParent)
        } else {
            name.unwrap_or_else(|| locale.text(Message::RoleStudent))
        };
        let seconds = unix_seconds();
        let now = school_clock(seconds);
        let today_schedule = CalendarRange::school_week(now.day)
            .ok()
            .map(PortalQuery::Timetable);
        let offline = matches!(
            self.agenda.data(&PortalQuery::Overview),
            View::Unavailable {
                error: open_sime_desktop::LoadError::Network,
                ..
            }
        );
        let home_schedule_loading = self.section == Section::Home
            && today_schedule.is_some_and(|query| {
                matches!(
                    self.agenda.visible_data(&query),
                    View::Loading { previous: None, .. }
                )
            });
        topbar::sync_progress(
            ui,
            self.agenda.sync_state() == SyncState::Running
                || home_schedule_loading
                || matches!(
                    self.agenda.data(&PortalQuery::Overview),
                    View::Loading { previous: None, .. }
                ),
        );
        let action = topbar::show(
            ui,
            self.section.title(locale),
            None,
            avatar,
            offline,
            &mut self.settings,
        );
        if matches!(action, Some(topbar::AccountAction::Profile)) {
            self.section = Section::Profile;
            self.scroll_to_top = true;
        }
        if matches!(action, Some(topbar::AccountAction::Logout)) {
            self.logout();
        }
        if self.agenda.account_state() != AccountState::SignedIn {
            return;
        }
        if parent_session
            && let Some(next) = student_switcher::strip(
                ui,
                self.agenda.students(),
                &self.student_labels,
                &student,
                matches!(
                    self.agenda.visible_data(&self.query(now.day)),
                    View::Idle
                        | View::Loading {
                            previous: None,
                            preview: None,
                        }
                ),
            )
            && self.agenda.select_student(&next)
        {
            self.attendance_period = None;
            self.homework_filter = None;
            self.section_entered = None;
            // The selector still shows the previous child in this pass.
            ui.ctx().request_repaint();
            ui.separator();
            return;
        }
        ui.separator();
        if self.remember_failed.load(Ordering::Relaxed) {
            ui.label(locale.text(Message::AuthRememberFailed));
        }
        if self.error == Some(Message::AuthForgetFailed) {
            ui.label(locale.text(Message::AuthForgetFailed));
        }
        if let Some(delay) = school_clock_repaint_delay(self.section, seconds) {
            ui.ctx().request_repaint_after(delay);
        }
        let viewed_day = (self.section == Section::Timetable).then(|| {
            let day = schedule_view::picker(ui, &mut self.timetable_day, now.day);
            ui.add_space(8.0);
            day
        });
        let query = self.query(now.day);
        self.agenda.prioritize_sync(&query);
        let sync_before = self.agenda.sync_state();
        if let Some(delay) = self.agenda.sync_automatically(
            Instant::now(),
            focused,
            refresh_queries(query, now.day, viewed_day, self.section == Section::Profile),
        ) {
            ui.ctx().request_repaint_after(delay);
        }
        if sync_before != self.agenda.sync_state() {
            ui.ctx().request_repaint();
        }
        let teacher_calendar = PortalQuery::teacher_calendar(now.day);
        for resource in visible_queries(self.section, query, today_schedule) {
            if self.agenda.load_if_idle(resource) {
                ui.ctx().request_repaint();
                break;
            }
        }
        if self.section == Section::Profile {
            self.load_teacher_sources(teacher_calendar);
        }
        let (entering, opacity, offset) = view_entrance(
            ui.ctx(),
            self.section,
            verified(self.agenda.visible_data(&query)).is_some(),
            &mut self.section_entered,
        );
        ui.spacing_mut().scroll = appearance::content_scroll_style();
        let mut scroll =
            egui::ScrollArea::vertical().id_salt((self.section, query, &student, viewed_day));
        if std::mem::take(&mut self.scroll_to_top) || entering {
            scroll = scroll.vertical_scroll_offset(0.0);
        }
        let mut follow_today = false;
        let selected = scroll
            .show(ui, |ui| {
                if opacity < 1.0 {
                    ui.multiply_opacity(opacity);
                }
                ui.add_space(offset);
                if self.section == Section::Home {
                    let overview = self.agenda.visible_data(&query);
                    match overview {
                        View::Unavailable {
                            previous: Some(_), ..
                        } => {
                            ui.label(locale.text(Message::SyncCached));
                        }
                        View::Unavailable {
                            error: LoadError::RateLimited { .. },
                            previous: None,
                        } => {
                            ui.label(locale.text(Message::PortalBusy));
                        }
                        View::Unavailable {
                            error: LoadError::StudentMismatch,
                            previous: None,
                        } => {
                            ui.label(locale.text(Message::ErrStudentMismatch));
                        }
                        View::Unavailable { previous: None, .. } => {
                            ui.label(locale.text(Message::SyncFailed));
                        }
                        _ => {}
                    }
                    let grades = match verified(self.agenda.data(&PortalQuery::Grades)) {
                        Some(PortalData::Grades(grades)) => Some(grades),
                        _ => None,
                    };
                    let schedule =
                        today_schedule.map_or(View::Idle, |query| self.agenda.visible_data(&query));
                    use home_view::Destination;
                    let destination = ui
                        .push_id(("student-home", &student), |ui| {
                            home_view::home(ui, overview, schedule, grades, now)
                        })
                        .inner?;
                    self.section = match destination {
                        Destination::Grades => Section::Grades,
                        Destination::Attendance => Section::Attendance,
                        Destination::Timetable => {
                            follow_today = true;
                            Section::Timetable
                        }
                        Destination::Homework => {
                            self.homework_filter = None;
                            Section::Homework
                        }
                        Destination::Subject(label, trigger) => return Some((label, trigger)),
                    };
                    self.scroll_to_top = true;
                    ui.ctx().request_repaint();
                    return None;
                }
                if let Some(day) = viewed_day {
                    let book = match verified(self.agenda.data(&PortalQuery::Grades)) {
                        Some(PortalData::Grades(book)) => Some(book),
                        _ => None,
                    };
                    let overview = match verified(self.agenda.visible_data(&PortalQuery::Overview))
                    {
                        Some(PortalData::Overview(data)) => Some(data.as_ref()),
                        _ => None,
                    };
                    let action = schedule_view::timetable(
                        ui,
                        self.agenda.visible_data(&query),
                        day,
                        now,
                        Some(schedule_view::SubjectLinks {
                            student: &student,
                            reports: grade_view::available_reports(overview, book),
                        }),
                    );
                    return match action {
                        Some(schedule_view::TimetableAction::OpenSubject(label, trigger)) => {
                            Some((label, trigger))
                        }
                        Some(schedule_view::TimetableAction::FollowToday) => {
                            follow_today = true;
                            None
                        }
                        None => None,
                    };
                }
                let view = self.agenda.visible_data(&query);
                let details_loading = matches!(
                    view,
                    View::Loading {
                        preview: Some(_),
                        ..
                    }
                );
                let using_preview = matches!(
                    view,
                    View::Loading {
                        previous: None,
                        preview: Some(_),
                    }
                );
                let data = match view {
                    View::Idle => {
                        ui.label(locale.text(Message::SyncSyncing));
                        None
                    }
                    View::Loading { previous, preview } => {
                        if preview.is_none() {
                            appearance::spinner(ui);
                        }
                        previous.or(preview)
                    }
                    View::Unavailable { previous, error } => {
                        ui.label(locale.text(match (previous, error) {
                            (Some(_), _) => Message::SyncCached,
                            (None, LoadError::RateLimited { .. }) => Message::PortalBusy,
                            (None, LoadError::StudentMismatch) => Message::ErrStudentMismatch,
                            _ => Message::FetchFailed,
                        }));
                        previous
                    }
                    View::Ready(data) => Some(data),
                };
                if matches!(data, Some(PortalData::Overview(data)) if data.has_cached_sections) {
                    ui.label(locale.text(Message::OverviewCachedSections));
                }
                if self.section == Section::Grades {
                    let book = match data {
                        Some(PortalData::Grades(book)) => Some(book),
                        _ => None,
                    };
                    return ui
                        .push_id(("student-grades", &student), |ui| {
                            let selected =
                                book.and_then(|book| grade_view::grades(ui, book, using_preview));
                            let overview = self.agenda.data(&PortalQuery::Overview);
                            let cached = using_cached(&overview);
                            let fallback = match verified(overview) {
                                Some(PortalData::Overview(overview)) => {
                                    grade_view::dashboard_grades(ui, overview, book, cached)
                                }
                                _ => None,
                            };
                            selected.or(fallback)
                        })
                        .inner;
                }
                match data {
                    Some(PortalData::Overview(data)) => match self.section {
                        Section::Attendance => {
                            let period = attendance_view::semester_picker(
                                ui,
                                data.current_period,
                                &mut self.attendance_period,
                            );
                            let grades = match verified(self.agenda.data(&PortalQuery::Grades)) {
                                Some(PortalData::Grades(grades)) => Some(grades),
                                _ => None,
                            };
                            let subjects = grade_view::available_reports(Some(data), grades);
                            ui.push_id((&student, period), |ui| {
                                attendance_view::show(
                                    ui,
                                    &data.attendance,
                                    period,
                                    subjects,
                                    details_loading,
                                )
                            })
                            .inner
                        }
                        Section::Homework => {
                            let filter = self
                                .homework_filter
                                .as_mut()
                                .and_then(|filter| filter.for_student(&student));
                            if home_view::homework(ui, data.homework.as_deref(), now.day, filter) {
                                self.homework_filter = None;
                                self.scroll_to_top = true;
                                ui.ctx().request_repaint();
                            }
                            None
                        }
                        Section::Profile => {
                            let index = self
                                .agenda
                                .students()
                                .iter()
                                .position(|entry| entry.id == student);
                            let name = index
                                .and_then(|index| self.agenda.students()[index].name.as_deref());
                            profile_view::profile(
                                ui,
                                data,
                                name,
                                index.unwrap_or_default(),
                                self.agenda.visible_data(&PortalQuery::Grades),
                                teacher_calendar
                                    .map_or(View::Idle, |query| self.agenda.visible_data(&query)),
                            );
                            None
                        }
                        _ => None,
                    },
                    Some(PortalData::Grades(_) | PortalData::Timetable(_)) => None,
                    None => None,
                }
            })
            .inner;
        if follow_today {
            schedule_view::follow_today(ui, &mut self.timetable_day, now.day);
            self.scroll_to_top = true;
        }
        if let Some((label, trigger)) = selected {
            self.subject_details = Some(OpenSubject {
                student,
                label,
                trigger,
                motion: Default::default(),
                open_homework: false,
            });
        }
    }

    fn subject_sheet(&mut self, ctx: &egui::Context) {
        let Some(OpenSubject {
            student,
            label,
            trigger,
            motion,
            open_homework,
        }) = &mut self.subject_details
        else {
            return;
        };
        if self.agenda.account_state() != AccountState::SignedIn
            || !matches!(
                self.section,
                Section::Home | Section::Grades | Section::Attendance | Section::Timetable
            )
            || self.agenda.selected_student() != Some(student.as_str())
        {
            self.subject_details = None;
            return;
        }
        if !motion.closing() {
            self.agenda.load_if_idle(PortalQuery::Overview);
        }

        let grades = self.agenda.data(&PortalQuery::Grades);
        let mut cached = using_cached(&grades);
        let book = match verified(grades) {
            Some(PortalData::Grades(book)) => Some(book),
            _ => None,
        };
        cached |= book.is_some_and(|book| book.semester_cached(Period::Unknown));
        let overview = self.agenda.visible_data(&PortalQuery::Overview);
        cached |= using_cached(&overview);
        let overview = match verified(overview) {
            Some(PortalData::Overview(data)) => Some(data.as_ref()),
            _ => None,
        };
        cached |= overview.is_some_and(|data| data.has_cached_sections);
        let fallback =
            overview.and_then(|overview| grade_view::subject_with_dashboard(overview, book, label));
        let book = fallback
            .as_ref()
            .or(book)
            .filter(|book| grade_view::has_subject(book.subjects_by_period(), label));
        let sources = grade_view::DetailSources {
            overview,
            cached,
            dashboard_grades: fallback.is_some(),
        };
        let event = book.map_or(grade_view::DetailEvent::Closed, |book| {
            grade_view::details(ctx, student, label, book, sources, motion)
        });
        match event {
            grade_view::DetailEvent::Showing => {}
            grade_view::DetailEvent::ClosingForHomework => *open_homework = true,
            grade_view::DetailEvent::Closed => {
                if *open_homework {
                    self.homework_filter = Some(HomeworkFilter {
                        student: student.clone(),
                        subject: label.clone(),
                        focus: true,
                    });
                    self.section = Section::Homework;
                    self.scroll_to_top = true;
                } else {
                    self.restore_subject_focus = Some(*trigger);
                }
                self.subject_details = None;
                ctx.request_repaint();
            }
        }
    }

    fn load_teacher_sources(&mut self, timetable: Option<PortalQuery>) {
        let overview = self.agenda.data(&PortalQuery::Overview);
        if verified(overview).is_none() {
            return;
        }
        // The existing worker verifies ownership and serializes portal reads.
        // Request each missing source only once.
        for query in [Some(PortalQuery::Grades), timetable].into_iter().flatten() {
            if self.agenda.load_if_idle(query) {
                break;
            }
        }
    }
}

fn visible_queries(
    section: Section,
    page: PortalQuery,
    today_schedule: Option<PortalQuery>,
) -> impl Iterator<Item = PortalQuery> {
    let follow_up = if section == Section::Home {
        today_schedule
    } else {
        (page != PortalQuery::Overview).then_some(PortalQuery::Overview)
    };
    [Some(page), follow_up].into_iter().flatten()
}

fn refresh_queries(
    page: PortalQuery,
    today: LocalDate,
    viewed_day: Option<LocalDate>,
    include_teachers: bool,
) -> impl Iterator<Item = PortalQuery> {
    std::iter::once(page).chain(
        PortalQuery::for_sync(today, viewed_day).filter(move |query| {
            *query != page
                && (include_teachers || !matches!(query, PortalQuery::TeacherCalendar(_)))
        }),
    )
}

fn using_cached(view: &View<'_, PortalData>) -> bool {
    matches!(
        view,
        View::Loading {
            previous: Some(_),
            ..
        } | View::Unavailable {
            previous: Some(_),
            ..
        }
    )
}

fn view_entrance(
    ctx: &egui::Context,
    section: Section,
    has_content: bool,
    entered: &mut Option<SectionEntrance>,
) -> (bool, f32, f32) {
    let entering = !entered
        .as_ref()
        .is_some_and(|previous| previous.section == section);
    if entering {
        *entered = Some(SectionEntrance {
            section,
            springs: None,
        });
    }
    if !has_content {
        return (entering, 1.0, 0.0);
    }
    let now = ctx.input(|input| input.time);
    let [position, opacity] = entered
        .as_mut()
        .expect("active section")
        .springs
        .get_or_insert_with(|| [motion::Spring::new(now, false); 2]);
    let offset = position.sample(now, true, motion::SPATIAL);
    let fade = opacity.sample(now, true, motion::EFFECTS);
    if position.moving() || opacity.moving() {
        ctx.request_repaint();
    }
    (
        entering,
        egui::lerp(0.86..=1.0, fade.clamp(0.0, 1.0)),
        8.0 * (1.0 - offset.clamp(0.0, 1.0)),
    )
}

fn focus_login_field(field: &egui::Response) {
    field.request_focus();
    field.scroll_to_me(None);
    field.ctx.request_repaint();
}

fn remember_session_checkbox(ui: &mut egui::Ui, checked: &mut bool, label: &str, p: Palette) {
    let width = ui.available_width();
    let label_offset = 52.0;
    let text = ui.painter().layout(
        label.into(),
        egui::FontId::proportional(15.0),
        p.text,
        (width - label_offset - 8.0).max(1.0),
    );
    let height = (text.size().y + 16.0).max(48.0);
    let (row, mut action) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    if action.clicked() {
        *checked = !*checked;
        action.mark_changed();
    }
    action.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::Checkbox,
            action.enabled(),
            *checked,
            label,
        )
    });
    if action.gained_focus() && !ui.clip_rect().contains_rect(row) {
        action.scroll_to_me(None);
    }

    let center = row.left_center() + egui::vec2(24.0, 0.0);
    let painter = ui.painter();
    if appearance::focus_visible(&action) {
        painter.circle_stroke(center, 20.0, egui::Stroke::new(2.0_f32, p.primary));
    }
    let selected = motion::selection(ui.ctx(), action.id.with("check"), *checked, motion::EFFECTS)
        .clamp(0.0, 1.0);
    let indicator = egui::Rect::from_center_size(center, egui::Vec2::splat(20.0));
    let border = p.outline.lerp_to_gamma(p.primary, selected);
    painter.rect(
        indicator,
        if *checked { 4 } else { 3 },
        p.primary.gamma_multiply(selected),
        egui::Stroke::new(2.0_f32, border),
        egui::StrokeKind::Inside,
    );
    if selected > 0.0 {
        let points =
            [(-4.7, 0.0), (-1.4, 3.5), (5.1, -3.5)].map(|(x, y)| center + egui::vec2(x, y));
        painter.add(egui::Shape::line(
            points.to_vec(),
            egui::Stroke::new(2.2_f32, p.on_primary.gamma_multiply(selected)),
        ));
    }
    let origin = row.left_center() + egui::vec2(label_offset, -text.size().y * 0.5);
    painter.galley(origin, text, egui::Color32::PLACEHOLDER);
}

fn login_field(
    ui: &mut egui::Ui,
    label: &str,
    invalid: bool,
    value: &mut String,
    visible: Option<&mut bool>,
) -> egui::Response {
    let p = Palette::current(ui.ctx());
    let locale = Locale::current(ui.ctx());
    let background = ui.painter().add(egui::Shape::Noop);
    let row = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let has_toggle = visible.is_some();
        let width = ui.available_width() - if has_toggle { 54.0 } else { 0.0 };
        let input = ui.add_sized(
            [width, 60.0],
            egui::TextEdit::singleline(value)
                .password(visible.as_ref().is_some_and(|show| !**show))
                .char_limit(if has_toggle { 256 } else { 128 })
                .font(egui::FontId::proportional(16.0))
                .desired_width(f32::INFINITY)
                .frame(false)
                .margin(egui::Margin {
                    left: 16,
                    right: if has_toggle { 2 } else { 56 },
                    top: 24,
                    bottom: 6,
                }),
        );
        ui.ctx().accesskit_node_builder(input.id, |node| {
            node.set_label(label);
            node.set_required();
            if invalid {
                node.set_invalid(egui::accesskit::Invalid::True);
            }
        });
        let toggle_focused = visible.is_some_and(|visible| password_toggle(ui, locale, p, visible));
        if has_toggle {
            ui.add_space(6.0);
        }
        (input, toggle_focused)
    });
    let (input, toggle_focused) = row.inner;
    let focused = input.has_focus() || toggle_focused;
    let border = if focused {
        egui::Stroke::new(2.0_f32, p.primary)
    } else if invalid {
        egui::Stroke::new(2.0_f32, p.error)
    } else {
        let color = if row.response.contains_pointer() {
            p.text
        } else {
            p.outline
        };
        egui::Stroke::new(p.control_border().width.max(1.0), color)
    };
    ui.painter().set(
        background,
        egui::epaint::RectShape::new(
            row.response.rect,
            16.0,
            p.input,
            border,
            egui::StrokeKind::Inside,
        ),
    );
    // Move the label clear of entered text even if typing starts mid-animation.
    let filled = !value.is_empty();
    let progress = motion::selection(
        ui.ctx(),
        input.id.with("label"),
        input.has_focus() || filled,
        motion::FAST_SPATIAL,
    )
    .clamp(0.0, 1.0);
    let lift = if filled { 1.0 } else { progress };
    let label_color = if invalid {
        p.error
    } else if focused {
        p.primary
    } else {
        p.muted
    };
    ui.painter().text(
        input.rect.min + egui::vec2(16.0, egui::lerp(17.0..=6.0, lift)),
        egui::Align2::LEFT_TOP,
        label,
        egui::FontId::proportional(egui::lerp(16.0..=12.0, lift)),
        label_color,
    );
    input
}

fn password_toggle(ui: &mut egui::Ui, locale: Locale, p: Palette, visible: &mut bool) -> bool {
    let label = locale.text(if *visible {
        Message::HidePassword
    } else {
        Message::ShowPassword
    });
    let (rect, toggle) = ui.allocate_exact_size(egui::vec2(48.0, 48.0), egui::Sense::click());
    toggle.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    let center = rect.center();
    let stroke = egui::Stroke::new(2.0_f32, p.muted);
    let outline = [
        (-10.0, 0.0),
        (-5.0, -5.0),
        (0.0, -6.0),
        (5.0, -5.0),
        (10.0, 0.0),
        (5.0, 5.0),
        (0.0, 6.0),
        (-5.0, 5.0),
    ];
    ui.painter().add(egui::Shape::closed_line(
        outline
            .into_iter()
            .map(|(x, y)| center + egui::vec2(x, y))
            .collect(),
        stroke,
    ));
    ui.painter().circle_filled(center, 3.0, p.muted);
    if *visible {
        ui.painter().line_segment(
            [
                center + egui::vec2(-8.0, -8.0),
                center + egui::vec2(8.0, 8.0),
            ],
            stroke,
        );
    }
    let focused = toggle.has_focus();
    if appearance::focus_visible(&toggle) {
        ui.painter()
            .circle_stroke(center, 17.0, egui::Stroke::new(2.0_f32, p.primary));
    }
    if toggle.on_hover_text(label).clicked() {
        *visible = !*visible;
    }
    focused
}

fn verified<T>(view: View<'_, T>) -> Option<&T> {
    match view {
        View::Ready(data) => Some(data),
        View::Loading { previous, preview } => previous.or(preview),
        View::Unavailable { previous, .. } => previous,
        View::Idle => None,
    }
}

impl<T: DesktopPortal> eframe::App for Desktop<T> {
    fn raw_input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        if self.agenda.account_state() == AccountState::SignedIn
            && self.subject_details.is_none()
            && ctx.memory(|memory| memory.top_modal_layer().is_none())
        {
            tune_wheel_scroll(self.section, &mut input.events);
        }
    }

    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        #[cfg(target_os = "linux")]
        self.settings.poll_system_theme(ctx);
        let previous = self.agenda.account_state();
        self.agenda.poll();
        if previous != self.agenda.account_state()
            && self.agenda.account_state() == AccountState::SessionExpired
        {
            self.forget_session();
        }
        let focused = ctx.input(|input| input.focused);
        // Egui still blocks the underlying widgets on the sheet's closing frame.
        if let Some(trigger) = self.restore_subject_focus {
            if ctx.memory(|memory| memory.top_modal_layer().is_none()) {
                ctx.memory_mut(|memory| memory.request_focus(trigger));
                self.restore_subject_focus = None;
            } else {
                ctx.request_repaint();
            }
        }
        let current = self.agenda.account_state();
        self.update_account_view(previous, current);
        let signed_in = current == AccountState::SignedIn;
        let resuming = self.restoring_session && current == AccountState::SigningIn;
        if (signed_in || resuming)
            && navigation::show(ctx, &mut self.section, &mut self.settings, signed_in)
        {
            self.scroll_to_top = true;
        }
        let p = Palette::current(ctx);
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(p.surface)
                    .inner_margin(if signed_in || resuming {
                        egui::Margin::symmetric(24, 12)
                    } else {
                        egui::Margin::ZERO
                    }),
            )
            .show(ctx, |ui| {
                if signed_in {
                    self.signed_in(ui, focused);
                } else if resuming {
                    restoring_home(ui);
                } else {
                    self.login(ui);
                }
            });
        if let Some(delay) = self.saved_session_retry_delay(Instant::now(), focused) {
            if delay.is_zero() {
                self.restore_session(ctx);
                ctx.request_repaint();
            } else {
                ctx.request_repaint_after(delay);
            }
        }
        self.subject_sheet(ctx);
        if self.settings.show(
            ctx,
            self.agenda.last_complete_sync(),
            self.agenda.account_state() == AccountState::SignedIn,
        ) {
            self.logout();
            ctx.request_repaint();
        }
    }
}

fn restoring_home(ui: &mut egui::Ui) {
    let locale = Locale::current(ui.ctx());
    topbar::sync_progress(ui, true);
    ui.add_space(4.0);
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), 48.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| appearance::heading(ui, locale.text(Message::TabHome), 26.0, 1),
    );
    ui.label(locale.text(Message::AuthRestoring));
    ui.separator();
    egui::ScrollArea::vertical().show(ui, |ui| {
        let _ = home_view::home(
            ui,
            View::Idle,
            View::Idle,
            None,
            school_clock(unix_seconds()),
        );
    });
}

fn tune_wheel_scroll(section: Section, events: &mut [egui::Event]) {
    let multiplier = match section {
        Section::Home | Section::Grades => 1.5,
        Section::Attendance => 1.35,
        _ => return,
    };
    for event in events {
        if let egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta,
            modifiers: egui::Modifiers::NONE,
        } = event
        {
            delta.y *= multiplier;
        }
    }
}

// School dates use Europe/Chisinau rather than the machine's current timezone.
// Modern Moldova uses the European summer-time change at 01:00 UTC.
fn today() -> LocalDate {
    school_clock(unix_seconds()).day
}

fn unix_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn school_clock(seconds: u64) -> schedule_view::SchoolClock {
    let (day, minute) = school_time_at_unix_seconds(seconds).expect("supported school date");
    schedule_view::SchoolClock { day, minute }
}

fn school_clock_repaint_delay(section: Section, seconds: u64) -> Option<Duration> {
    matches!(
        section,
        Section::Home | Section::Timetable | Section::Profile | Section::Homework
    )
    .then(|| Duration::from_secs(60 - seconds % 60))
}

fn native_options() -> eframe::NativeOptions {
    let viewport = egui::ViewportBuilder::default()
        .with_app_id("md.sime.opensime.native")
        .with_inner_size([1216.0, 724.0])
        .with_min_inner_size([960.0, 620.0]);
    let viewport = match eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")) {
        Ok(icon) => viewport.with_icon(icon),
        Err(_) => viewport,
    };
    eframe::NativeOptions {
        viewport,
        // Avoid the per-pixel noise added by egui-wgpu on the Windows DX12 path.
        #[cfg(windows)]
        dithering: false,
        ..Default::default()
    }
}

#[test]
fn native_dithering_is_disabled_only_on_windows() {
    assert_eq!(native_options().dithering, !cfg!(windows));
}

fn main() -> eframe::Result {
    let argument = std::env::args_os().nth(1);
    if argument.as_deref() == Some(std::ffi::OsStr::new("--version")) {
        println!("{VERSION_LABEL}");
        return Ok(());
    }
    let smoke_test = argument.as_deref() == Some(std::ffi::OsStr::new("--smoke-test"));
    let passed = Rc::new(Cell::new(Some("sign-in window")));
    let smoke_result = Rc::clone(&passed);
    eframe::run_native(
        "Open SIME Desktop",
        native_options(),
        Box::new(move |cc| {
            appearance::apply(&cc.egui_ctx);
            if smoke_test {
                return Ok(Box::new(smoke::StartupSmoke::new(
                    &cc.egui_ctx,
                    smoke_result,
                )));
            }
            let mut desktop = Desktop::new(
                settings::Settings::load(&cc.egui_ctx),
                settings::saved_session_path(),
            );
            desktop.restore_session(&cc.egui_ctx);
            Ok(Box::new(desktop))
        }),
    )?;
    if smoke_test && let Some(stage) = passed.get() {
        return Err(eframe::Error::AppCreation(
            std::io::Error::other(format!("Packaged smoke test failed at {stage}")).into(),
        ));
    }
    Ok(())
}

const VERSION_LABEL: &str = concat!("Open SIME Desktop ", env!("CARGO_PKG_VERSION"));

#[cfg(test)]
#[test]
fn restoring_session_shows_home_loading_without_credentials_or_student_data() {
    let ctx = egui::Context::default();
    appearance::apply(&ctx);
    ctx.enable_accesskit();
    let mut settings = settings::Settings::in_memory(&ctx);
    Locale::En.apply(&ctx);
    let mut section = Section::Home;
    let output = ctx.run(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1216.0, 724.0),
            )),
            ..Default::default()
        },
        |ctx| {
            assert!(!navigation::show(ctx, &mut section, &mut settings, false));
            egui::CentralPanel::default().show(ctx, restoring_home);
        },
    );
    let tree = output.platform_output.accesskit_update.unwrap();
    assert!(tree.nodes.iter().any(|(_, node)| {
        node.role() == egui::accesskit::Role::Heading && node.label() == Some("Home")
    }));
    assert!(tree.nodes.iter().any(|(_, node)| {
        node.role() == egui::accesskit::Role::Button
            && node.label() == Some("Grades")
            && node.is_disabled()
    }));
    assert!(!tree.nodes.iter().any(|(_, node)| {
        node.role() == egui::accesskit::Role::TextInput
            || node.value() == Some(Locale::En.text(Message::NoLessonsTodayTitle))
    }));
}

#[cfg(test)]
#[test]
fn sign_in_keyboard_and_missing_fields_keep_focus_in_the_form() {
    use egui::accesskit::{Action, ActionRequest, Invalid, Role};

    let ctx = egui::Context::default();
    appearance::apply(&ctx);
    ctx.enable_accesskit();
    let mut desktop = Desktop::new(settings::Settings::in_memory(&ctx), None);
    let mut frame = |events| {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(420.0, 620.0),
                )),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| desktop.login(ui));
            },
        )
        .platform_output
        .accesskit_update
        .unwrap()
    };
    let initial = frame(vec![]);
    let node_id = |message| {
        initial
            .nodes
            .iter()
            .find(|(_, node)| node.label() == Some(Locale::Ro.text(message)))
            .unwrap()
            .0
    };
    let username = node_id(Message::Username);
    let password = node_id(Message::Password);
    let enter = || egui::Event::Key {
        key: egui::Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    let blank = frame(vec![egui::Event::AccessKitActionRequest(ActionRequest {
        action: Action::Click,
        target: node_id(Message::LoginSubmit),
        data: None,
    })]);
    assert_eq!(blank.focus, username);
    let shows_error = |update: &egui::accesskit::TreeUpdate| {
        update.nodes.iter().any(|(_, node)| {
            node.role() == Role::Alert
                && node.label() == Some(Locale::Ro.text(Message::AuthMissing))
        })
    };
    let invalid = |update: &egui::accesskit::TreeUpdate, id| {
        update
            .nodes
            .iter()
            .find(|(node_id, _)| *node_id == id)
            .unwrap()
            .1
            .invalid()
    };
    let marked = frame(vec![]);
    assert!(shows_error(&marked));
    assert_eq!(invalid(&marked, username), Some(Invalid::True));
    assert_eq!(invalid(&marked, password), Some(Invalid::True));

    let entry = frame(vec![egui::Event::Text("synthetic-user".into())]);
    assert!(!shows_error(&entry));
    let next = frame(vec![enter()]);
    assert_eq!(next.focus, password);
    assert!(!shows_error(&next));

    let missing_password = frame(vec![enter()]);
    assert_eq!(missing_password.focus, password);
    let marked = frame(vec![]);
    assert!(shows_error(&marked));
    assert_eq!(invalid(&marked, username), None);
    assert_eq!(invalid(&marked, password), Some(Invalid::True));
}

#[cfg(test)]
#[test]
fn compact_sign_in_scrolls_a_focused_submit_button_into_view() {
    use egui::accesskit::{Action, ActionRequest, Node, Toggled, TreeUpdate};

    let ctx = egui::Context::default();
    appearance::apply(&ctx);
    let mut desktop = Desktop::new(
        settings::Settings::in_memory(&ctx),
        Some(PathBuf::from("synthetic-session.enc")),
    );
    ctx.enable_accesskit();
    let mut frame = |time, events| {
        ctx.run(
            egui::RawInput {
                time: Some(time),
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(380.0, 540.0),
                )),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| desktop.login(ui));
            },
        )
        .platform_output
        .accesskit_update
        .unwrap()
    };
    let is_submit = |node: &Node| node.label() == Some(Locale::Ro.text(Message::LoginSubmit));
    let submit = |tree: &TreeUpdate| {
        let (id, node) = tree.nodes.iter().find(|(_, node)| is_submit(node)).unwrap();
        (*id, node.bounds().unwrap())
    };
    let first_frame = frame(0.0, vec![]);
    let (remember, checkbox) = first_frame
        .nodes
        .iter()
        .find(|(_, node)| node.label() == Some(Locale::Ro.text(Message::AuthRemember)))
        .unwrap();
    assert_eq!(checkbox.toggled(), Some(Toggled::True));
    let (id, initial) = submit(&first_frame);
    assert!(initial.y1 > 540.0);
    frame(
        0.1,
        vec![egui::Event::AccessKitActionRequest(ActionRequest {
            action: Action::Focus,
            target: id,
            data: None,
        })],
    );
    frame(0.3, vec![]);
    let scrolled = frame(0.6, vec![]);
    assert_eq!(scrolled.focus, id);
    let bounds = submit(&scrolled).1;
    assert!(
        bounds.y0 >= 0.0 && bounds.y1 <= 540.0,
        "{initial:?} -> {bounds:?}"
    );
    let updated = frame(
        0.7,
        vec![egui::Event::AccessKitActionRequest(ActionRequest {
            action: Action::Click,
            target: *remember,
            data: None,
        })],
    );
    let (_, checkbox) = updated.nodes.iter().find(|(id, _)| id == remember).unwrap();
    assert_eq!(checkbox.toggled(), Some(Toggled::False));
}

#[cfg(test)]
#[test]
fn login_account_roles_expose_and_change_the_radio_selection() {
    use egui::accesskit::{Action, ActionRequest, Role, Toggled};

    let ctx = egui::Context::default();
    appearance::apply(&ctx);
    ctx.enable_accesskit();
    let mut desktop = Desktop::new(settings::Settings::in_memory(&ctx), None);
    let mut frame = |events| {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(420.0, 720.0),
                )),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| desktop.login(ui));
            },
        )
        .platform_output
        .accesskit_update
        .unwrap()
    };
    let initial = frame(Vec::new());
    let radio = |message| {
        initial
            .nodes
            .iter()
            .find(|(_, node)| {
                node.role() == Role::RadioButton && node.label() == Some(Locale::Ro.text(message))
            })
            .unwrap()
    };
    let (student_id, student) = radio(Message::RoleStudent);
    let (parent, initial_parent) = radio(Message::RoleParent);
    assert!(initial_parent.bounds().unwrap().x1 <= student.bounds().unwrap().x0);
    assert_eq!(initial_parent.toggled(), Some(Toggled::True));
    assert_eq!(student.toggled(), Some(Toggled::False));
    frame(vec![egui::Event::AccessKitActionRequest(ActionRequest {
        action: Action::Click,
        target: *student_id,
        data: None,
    })]);
    let update = frame(Vec::new());
    let (_, selected) = update
        .nodes
        .iter()
        .find(|(id, _)| id == student_id)
        .unwrap();
    assert_eq!(selected.toggled(), Some(Toggled::True));
    let keyboard = frame(vec![egui::Event::Key {
        key: egui::Key::ArrowLeft,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }]);
    assert_eq!(keyboard.focus, *parent);
    let (_, selected) = keyboard.nodes.iter().find(|(id, _)| id == parent).unwrap();
    assert_eq!(selected.toggled(), Some(Toggled::True));
}

#[cfg(test)]
#[test]
fn saved_session_retry_respects_focus_manual_sign_in_and_portal_cooldown() {
    let ctx = egui::Context::default();
    let mut desktop = Desktop::new(settings::Settings::in_memory(&ctx), None);
    let fail_restore = |desktop: &mut Desktop, error| {
        let (notified, notification) = std::sync::mpsc::channel();
        desktop.restoring_session = true;
        desktop.restore_retry_at = None;
        desktop
            .agenda
            .start_session(
                move || Err(error),
                move || {
                    let _ = notified.send(());
                },
            )
            .unwrap();
        notification.recv_timeout(Duration::from_secs(2)).unwrap();
        desktop.agenda.poll();
    };

    fail_restore(&mut desktop, LoginError::SavedSessionUnreachable);
    let now = Instant::now();
    let due = now + Duration::from_secs(60);
    assert_eq!(
        desktop.saved_session_retry_delay(now, true),
        Some(Duration::from_secs(60))
    );
    assert_eq!(desktop.saved_session_retry_delay(due, false), None);
    desktop.username.push_str("synthetic");
    assert_eq!(desktop.saved_session_retry_delay(due, true), None);
    desktop.username.clear();
    assert_eq!(
        desktop.saved_session_retry_delay(due, true),
        Some(Duration::ZERO)
    );

    for error in [
        LoginError::SavedSessionExpired,
        LoginError::UnverifiedDashboard,
        LoginError::UnexpectedResponse,
        LoginError::Unavailable,
    ] {
        fail_restore(&mut desktop, error);
        assert_eq!(desktop.saved_session_retry_delay(now, true), None);
    }

    fail_restore(
        &mut desktop,
        LoginError::RateLimited {
            retry_after: Duration::from_secs(120),
        },
    );
    assert!(matches!(
        desktop.saved_session_retry_delay(now, true),
        Some(wait) if wait > Duration::from_secs(60)
    ));
}

#[cfg(test)]
#[test]
fn faster_wheel_scroll_only_applies_to_unmodified_lines_on_home_grades_and_absences() {
    use egui::{Event, Modifiers, MouseWheelUnit};

    for (section, speed) in [
        (Section::Home, 1.5),
        (Section::Grades, 1.5),
        (Section::Attendance, 1.35),
        (Section::Timetable, 1.0),
    ] {
        for (unit, modifiers, expected) in [
            (MouseWheelUnit::Line, Modifiers::NONE, speed),
            (MouseWheelUnit::Point, Modifiers::NONE, 1.0),
            (MouseWheelUnit::Page, Modifiers::NONE, 1.0),
            (MouseWheelUnit::Line, Modifiers::CTRL, 1.0),
            (MouseWheelUnit::Line, Modifiers::SHIFT, 1.0),
        ] {
            let mut input = [Event::MouseWheel {
                unit,
                delta: egui::vec2(0.25, -2.0),
                modifiers,
            }];
            tune_wheel_scroll(section, &mut input);
            assert!(matches!(input[0], Event::MouseWheel { delta, .. }
                if delta == egui::vec2(0.25, -2.0 * expected)));
        }
    }
}

#[cfg(test)]
#[test]
fn successful_sign_in_starts_on_home_and_active_navigation_stays_put() {
    let ctx = egui::Context::default();
    let mut desktop = Desktop::new(settings::Settings::in_memory(&ctx), None);
    assert!(desktop.section == Section::Home);

    for restoring in [false, true] {
        desktop.section = Section::Grades;
        desktop.restoring_session = restoring;
        desktop.scroll_to_top = false;
        desktop.timetable_day = Some("2026-01-05".parse().unwrap());
        desktop.update_account_view(AccountState::SigningIn, AccountState::SignedIn);
        assert!(desktop.section == Section::Home);
        assert!(desktop.query(today()) == PortalQuery::Overview);
        assert!(!desktop.restoring_session);
        assert!(desktop.scroll_to_top);
        assert!(desktop.timetable_day.is_none());

        desktop.section = Section::Attendance;
        desktop.scroll_to_top = false;
        desktop.update_account_view(AccountState::SignedIn, AccountState::SignedIn);
        assert!(desktop.section == Section::Attendance);
        assert!(!desktop.scroll_to_top);
    }
}

#[cfg(test)]
#[test]
fn startup_prioritizes_the_open_page_and_includes_both_grade_reports() {
    let day = "2026-11-24".parse().unwrap();
    let calendar = PortalQuery::Timetable(CalendarRange::school_week(day).unwrap());
    for page in [PortalQuery::Overview, PortalQuery::Grades, calendar] {
        let mut queries = refresh_queries(page, day, None, false);
        assert!(queries.next() == Some(page));
        assert!(
            queries.eq([PortalQuery::Overview, calendar, PortalQuery::Grades,]
                .into_iter()
                .filter(|query| *query != page))
        );
    }
    let profile_queries = refresh_queries(PortalQuery::Overview, day, None, true);
    assert!(profile_queries.last() == PortalQuery::teacher_calendar(day));
}

#[cfg(test)]
#[test]
fn timetable_queries_use_only_the_selected_week_and_current_school_week() {
    let ctx = egui::Context::default();
    let mut desktop = Desktop::new(settings::Settings::in_memory(&ctx), None);
    let today = "2026-01-07".parse().unwrap();
    let selected = "2025-12-31".parse().unwrap();
    let this_week = PortalQuery::Timetable(CalendarRange::school_week(today).unwrap());
    let previous_week = PortalQuery::Timetable(CalendarRange::school_week(selected).unwrap());

    desktop.section = Section::Timetable;
    desktop.timetable_day = Some(selected);
    assert!(desktop.query(today) == previous_week);
    assert!(
        refresh_queries(desktop.query(today), today, Some(selected), false).eq([
            previous_week,
            PortalQuery::Overview,
            this_week,
            PortalQuery::Grades,
        ])
    );

    desktop.timetable_day = None;
    assert!(desktop.query(today) == this_week);
    desktop.section = Section::Home;
    desktop.timetable_day = Some(selected);
    assert!(desktop.query(today) == PortalQuery::Overview);
    assert!(
        visible_queries(Section::Home, desktop.query(today), Some(this_week))
            .eq([PortalQuery::Overview, this_week])
    );
}

#[cfg(test)]
#[test]
fn view_entrance_reveals_ready_pages_with_a_short_slide() {
    let ctx = egui::Context::default();
    let mut entered = None;
    let mut frame = |time, section, view| {
        let has_content = verified(view).is_some();
        let mut result = (false, -1.0, -1.0);
        let _ = ctx.run(
            egui::RawInput {
                time: Some(time),
                ..Default::default()
            },
            |ctx| result = view_entrance(ctx, section, has_content, &mut entered),
        );
        result
    };
    let ready = || View::Ready(&());
    let loading = || View::Loading {
        previous: None,
        preview: None,
    };
    assert_eq!(frame(0.0, Section::Home, View::Idle), (true, 1.0, 0.0));
    assert_eq!(frame(0.9, Section::Home, loading()), (false, 1.0, 0.0));
    assert_eq!(frame(1.0, Section::Home, ready()), (false, 0.86, 8.0));
    let (entering, halfway, offset) = frame(1.11, Section::Home, ready());
    assert!(!entering);
    assert!((0.98..1.0).contains(&halfway));
    assert!((0.0..8.0).contains(&offset));
    assert_eq!(frame(1.6, Section::Home, ready()), (false, 1.0, 0.0));
    assert_eq!(frame(1.66, Section::Grades, loading()), (true, 1.0, 0.0));
    assert_eq!(frame(2.0, Section::Grades, ready()), (false, 0.86, 8.0));

    let cached = || View::Unavailable {
        error: LoadError::Network,
        previous: Some(&()),
    };
    let unavailable = View::Unavailable {
        error: LoadError::Network,
        previous: None,
    };
    assert_eq!(
        frame(2.1, Section::Timetable, unavailable),
        (true, 1.0, 0.0)
    );
    assert_eq!(frame(2.2, Section::Timetable, cached()), (false, 0.86, 8.0));
    assert_eq!(frame(2.8, Section::Timetable, ready()), (false, 1.0, 0.0));
    assert_eq!(frame(2.9, Section::Timetable, cached()), (false, 1.0, 0.0));
}

#[cfg(test)]
#[test]
fn sign_in_labels_remain_visible_above_entered_text() {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let label = "Nume de utilizator";
    let render = |time, value: &mut String, request_focus| {
        let mut field = egui::Id::NULL;
        let mut top = 0.0;
        let output = ctx.run(
            egui::RawInput {
                time: Some(time),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let response = login_field(ui, label, false, value, None);
                    field = response.id;
                    top = response.rect.top();
                    if request_focus {
                        response.request_focus();
                    }
                });
            },
        );
        (field, top, output)
    };
    let position = |output: &egui::FullOutput, content| {
        output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) if text.galley.job.text == content => Some(text.pos.y),
                _ => None,
            })
            .min_by(f32::total_cmp)
            .expect("field text stays visible")
    };

    let mut value = String::new();
    let (field, top, empty) = render(0.0, &mut value, true);
    assert_eq!(position(&empty, label) - top, 17.0);
    assert!(
        empty
            .platform_output
            .accesskit_update
            .unwrap()
            .nodes
            .iter()
            .any(|(id, node)| id.0 == field.value() && node.label() == Some(label))
    );
    render(0.05, &mut value, false);
    let (field, top, focused) = render(0.6, &mut value, false);
    assert_eq!(position(&focused, label) - top, 6.0);

    ctx.memory_mut(|memory| memory.surrender_focus(field));
    value = "Elev Sintetic".into();
    let (_, _, filled) = render(0.61, &mut value, false);
    assert!(position(&filled, label) < position(&filled, "Elev Sintetic"));
}

#[cfg(test)]
#[test]
fn homework_repaints_at_the_school_day_boundary() {
    let midnight = 1_774_818_000;
    let before = midnight - 1;
    assert_ne!(school_clock(before).day, school_clock(midnight).day);
    assert_eq!(
        school_clock_repaint_delay(Section::Homework, before),
        Some(Duration::from_secs(1))
    );
    assert_eq!(
        school_clock_repaint_delay(Section::Homework, midnight),
        Some(Duration::from_secs(60))
    );
}

#[cfg(test)]
#[test]
fn homework_filter_retains_focus_only_for_its_own_student() {
    let mut filter = HomeworkFilter {
        student: "synthetic-a".into(),
        subject: "Synthetic Biology".into(),
        focus: true,
    };
    assert_eq!(filter.for_student("synthetic-b"), None);
    assert_eq!(
        filter.for_student("synthetic-a"),
        Some(("Synthetic Biology", true))
    );
    assert_eq!(
        filter.for_student("synthetic-a"),
        Some(("Synthetic Biology", false))
    );
    assert_eq!(filter.for_student("synthetic-b"), None);
}

#[cfg(test)]
#[test]
fn school_clock_uses_chisinau_at_dst_and_local_midnight() {
    // The local clock jumps from 02:59 to 04:00 at 01:00 UTC on 29 March 2026.
    let before = school_clock(1_774_745_940);
    let after = school_clock(1_774_746_000);
    assert_eq!(before.day.to_string(), "2026-03-29");
    assert_eq!(before.minute, 179);
    assert_eq!(after.day, before.day);
    assert_eq!(after.minute, 240);

    let before_fall = school_clock(1_792_889_940);
    let after_fall = school_clock(1_792_890_000);
    assert_eq!(before_fall.day.to_string(), "2026-10-25");
    assert_eq!(before_fall.minute, 239);
    assert_eq!(after_fall.day, before_fall.day);
    assert_eq!(after_fall.minute, 180);

    let midnight = school_clock(1_774_818_000);
    assert_eq!(midnight.day.to_string(), "2026-03-30");
    assert_eq!(midnight.minute, 0);
}
