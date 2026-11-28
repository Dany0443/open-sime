#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod appearance;
mod attendance_view;
mod grade_view;
mod home_view;
mod icons;
mod locale;
mod motion;
mod navigation;
mod profile_view;
mod schedule_view;
mod settings;
mod student_switcher;
mod topbar;

use appearance::Palette;
use eframe::egui::{self, RichText};
use locale::{Locale, Message};
use open_sime_native::{
    LoadError, View,
    app::{AccountState, App, SyncState},
    grades::Period,
    portal::{
        Role,
        client::{PortalClient, PortalData, PortalQuery},
        documents::Documents,
        http::Https,
        login::{LoginError, sign_in},
        remember,
    },
    timetable::{CalendarRange, LocalDate, school_time_at_unix_seconds},
};
use serde::{Deserialize, Serialize};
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

type Agenda = App<PortalClient<Https, Documents>>;

#[derive(Clone, Copy, Default, Deserialize, Hash, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Section {
    Timetable,
    Grades,
    Attendance,
    Homework,
    Profile,
    #[default]
    #[serde(other)]
    Home,
}

impl Section {
    fn title(self, locale: Locale, simple: bool) -> &'static str {
        if simple {
            return locale.text(match self {
                Self::Home => Message::TabHome,
                Self::Timetable => Message::SimpleTabTimetable,
                Self::Grades => Message::SimpleTabGrades,
                Self::Attendance => Message::SimpleTabAttendance,
                Self::Homework => Message::SimpleTabHomework,
                Self::Profile => Message::SimpleTabProfile,
            });
        }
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
    motion: grade_view::SheetMotion,
}

struct Desktop {
    agenda: Agenda,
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
    section_entered: Option<(Section, motion::Spring)>,
    scroll_to_top: bool,
    day: LocalDate,
    period: Option<Period>,
    error: Option<Message>,
}

impl Desktop {
    fn new(settings: settings::Settings, session_file: Option<PathBuf>) -> Self {
        let section = settings.section();
        Self {
            agenda: Agenda::default(),
            username: String::new(),
            password: String::new(),
            parent: false,
            password_visible: false,
            remember_session: false,
            session_file,
            restoring_session: false,
            restore_retry_at: None,
            remember_failed: Arc::default(),
            settings,
            student_labels: HashMap::new(),
            subject_details: None,
            restore_subject_focus: None,
            section,
            section_entered: None,
            scroll_to_top: false,
            day: today(),
            period: None,
            error: None,
        }
    }

    fn restore_session(&mut self, ctx: &egui::Context) {
        self.restore_retry_at = None;
        let Some(path) = self.session_file.clone().filter(|path| path.is_file()) else {
            self.restoring_session = false;
            return;
        };
        let ctx = ctx.clone();
        self.restoring_session = true;
        if self
            .agenda
            .start_session(
                move || remember::resume(&path),
                move || ctx.request_repaint(),
            )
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

    fn query(&self) -> PortalQuery {
        match self.section {
            Section::Grades => PortalQuery::Grades,
            Section::Timetable => CalendarRange::school_week(self.day)
                .map_or(PortalQuery::Overview, PortalQuery::Timetable),
            _ => PortalQuery::Overview,
        }
    }

    fn login(&mut self, ui: &mut egui::Ui) {
        let p = Palette::current(ui.ctx());
        let bounds = ui.max_rect();
        if !appearance::options(ui.ctx()).simple {
            appearance::scallop(
                ui.painter(),
                bounds.left_top() + egui::vec2(80.0, 100.0),
                272.0,
                p.primary_container,
            );
            appearance::scallop(
                ui.painter(),
                bounds.right_bottom() - egui::vec2(70.0, 60.0),
                224.0,
                p.tertiary_container,
            );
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
        login_role_selector(ui, &mut self.parent, locale, p);
        ui.add_space(10.0);
        let busy = self.agenda.account_state() == AccountState::SigningIn;
        let wait = self.agenda.retry_after();
        let simple = appearance::options(ui.ctx()).simple;
        ui.add_enabled_ui(!busy, |ui| {
            let width = ui.available_width();
            login_field(ui, locale.text(Message::Username), &mut self.username, None);
            ui.add_space(8.0);
            let password = login_field(
                ui,
                locale.text(Message::Password),
                &mut self.password,
                Some(&mut self.password_visible),
            );
            ui.add_space(8.0);
            if self.session_file.is_some() {
                ui.scope(|ui| {
                    ui.spacing_mut().interact_size.y = 48.0;
                    ui.checkbox(
                        &mut self.remember_session,
                        locale.text(Message::AuthRemember),
                    );
                });
            }
            let submit = ui
                .vertical_centered(|ui| {
                    ui.add_enabled(
                        wait.is_zero(),
                        appearance::pill(
                            appearance::display(
                                if busy && self.restoring_session {
                                    locale.text(Message::AuthRestoring)
                                } else if busy {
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
                        .min_size(egui::vec2(width, if simple { 64.0 } else { 50.0 })),
                    )
                })
                .inner;
            if wait.is_zero()
                && (submit.clicked()
                    || (password.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))))
            {
                if self.username.trim().is_empty() || self.password.is_empty() {
                    self.error = Some(Message::AuthMissing);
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
                            let signed = sign_in(
                                PortalClient::new(Https::new()?, Documents),
                                role,
                                &username,
                                &password,
                            )?;
                            drop(password);
                            if let Some(path) = path
                                && remember::save(&path, &signed).is_err()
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
        if let Some(error) = self.error.or(state_message) {
            ui.label(locale.text(error));
        }
    }

    fn signed_in(&mut self, ui: &mut egui::Ui, focused: bool) {
        let locale = Locale::current(ui.ctx());
        let Some(current) = self.agenda.selected_student() else {
            return;
        };
        let mut student = current.to_owned();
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
        let subtitle = if parent_session && self.agenda.students().len() < 2 {
            let class = details
                .and_then(student_switcher::StudentLabels::class_name)
                .map(|class| format!("{}{class}", locale.text(Message::ClassPrefix)));
            match (name, class) {
                (Some(name), Some(class)) => Some(format!("{name} • {class}")),
                (Some(name), None) => Some(name.to_owned()),
                (None, class) => class,
            }
        } else {
            None
        };
        let simple = appearance::options(ui.ctx()).simple;
        let offline = matches!(
            self.agenda.data(&PortalQuery::Overview),
            View::Unavailable {
                error: open_sime_native::LoadError::Network,
                ..
            }
        );
        topbar::sync_progress(
            ui,
            self.agenda.sync_state() == SyncState::Running
                || matches!(
                    self.agenda.data(&PortalQuery::Overview),
                    View::Loading { previous: None, .. }
                ),
        );
        let action = topbar::show(
            ui,
            self.section.title(locale, simple),
            subtitle.as_deref(),
            avatar,
            offline,
            &mut self.settings,
        );
        if matches!(action, Some(topbar::AccountAction::Profile)) {
            self.section = Section::Profile;
            self.scroll_to_top = true;
        }
        if matches!(action, Some(topbar::AccountAction::Logout)) && self.forget_session() {
            self.student_labels.clear();
            self.period = None;
            self.agenda.logout();
            self.username.clear();
            self.remember_session = false;
            self.restoring_session = false;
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
                    self.agenda.visible_data(&self.query()),
                    View::Idle | View::Loading { .. }
                ),
            )
        {
            student = next;
        }
        if self.agenda.selected_student() != Some(student.as_str()) {
            self.period = None;
            self.section_entered = None;
            ui.ctx().request_repaint();
        }
        self.agenda.select_student(&student);
        ui.separator();
        if self.remember_failed.load(Ordering::Relaxed) {
            ui.label(locale.text(Message::AuthRememberFailed));
        }
        if self.error == Some(Message::AuthForgetFailed) {
            ui.label(locale.text(Message::AuthForgetFailed));
        }
        let seconds = unix_seconds();
        let now = school_clock(seconds);
        if self.section == Section::Timetable {
            self.day = schedule_view::selected_weekday(self.day, now.day);
        }
        if matches!(
            self.section,
            Section::Home | Section::Timetable | Section::Profile
        ) {
            ui.ctx()
                .request_repaint_after(Duration::from_secs(60 - seconds % 60));
        }
        let query = self.query();
        self.agenda.prioritize_sync(&query);
        let today_schedule = CalendarRange::school_week(now.day)
            .ok()
            .map(PortalQuery::Timetable);
        let viewed_day = (self.section == Section::Timetable).then_some(self.day);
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
                break;
            }
        }
        if self.section == Section::Profile {
            self.load_teacher_sources(teacher_calendar);
        }
        if self.section == Section::Timetable {
            schedule_view::picker(ui, &mut self.day, now.day);
            ui.add_space(8.0);
        }
        let entering = !self
            .section_entered
            .is_some_and(|(section, _)| section == self.section);
        let entrance = view_entrance(ui.ctx(), self.section, &mut self.section_entered);
        let mut scroll = egui::ScrollArea::vertical().id_salt((
            self.section,
            query,
            &student,
            (self.section == Section::Timetable).then_some(self.day),
        ));
        if std::mem::take(&mut self.scroll_to_top) || entering {
            scroll = scroll.vertical_scroll_offset(0.0);
        }
        let selected = scroll
            .show(ui, |ui| {
                if entrance < 1.0 {
                    ui.multiply_opacity(entrance);
                }
                if self.section == Section::Home {
                    let overview = self.agenda.visible_data(&query);
                    match overview {
                        View::Idle
                        | View::Loading {
                            previous: None,
                            preview: None,
                        } => {
                            ui.label(locale.text(Message::SyncSyncing));
                        }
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
                    if let Some(destination) = home_view::home(ui, overview, schedule, grades, now)
                    {
                        self.section = match destination {
                            home_view::Destination::Grades => Section::Grades,
                            home_view::Destination::Homework => Section::Homework,
                        };
                        ui.ctx().request_repaint();
                    }
                    return None;
                }
                if self.section == Section::Timetable {
                    schedule_view::timetable(ui, self.agenda.visible_data(&query), self.day, now);
                    return None;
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
                    return selected.or(fallback);
                }
                match data {
                    Some(PortalData::Overview(data)) => match self.section {
                        Section::Attendance => {
                            let period = self.period.get_or_insert_with(|| {
                                if data.current_period == Period::Second {
                                    Period::Second
                                } else {
                                    Period::First
                                }
                            });
                            ui.horizontal_wrapped(|ui| {
                                let p = Palette::current(ui.ctx());
                                for (value, label) in [
                                    (Period::First, Message::Semester1),
                                    (Period::Second, Message::Semester2),
                                ] {
                                    let selected = value == *period;
                                    let (fill, color) = if selected {
                                        (p.primary, p.on_primary)
                                    } else {
                                        (p.high, p.muted)
                                    };
                                    let label = locale.text(label);
                                    let response = ui.add(
                                        appearance::pill(
                                            appearance::display(label, 14.0).color(color),
                                            fill,
                                            24,
                                        )
                                        .stroke(p.control_border())
                                        .selected(selected)
                                        .min_size(egui::vec2(104.0, 48.0)),
                                    );
                                    response.widget_info(|| {
                                        egui::WidgetInfo::selected(
                                            egui::WidgetType::Button,
                                            true,
                                            selected,
                                            label,
                                        )
                                    });
                                    if response.clicked() {
                                        *period = value;
                                    }
                                }
                            });
                            let grades = match verified(self.agenda.data(&PortalQuery::Grades)) {
                                Some(PortalData::Grades(grades)) => Some(grades),
                                _ => None,
                            };
                            let subjects = grade_view::available_reports(Some(data), grades);
                            ui.push_id((&student, *period), |ui| {
                                attendance_view::show(
                                    ui,
                                    &data.attendance,
                                    *period,
                                    subjects,
                                    details_loading,
                                )
                            })
                            .inner
                        }
                        Section::Homework => {
                            home_view::homework(ui, data.homework.as_deref(), now.day);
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
        if let Some((label, trigger)) = selected {
            self.subject_details = Some(OpenSubject {
                student,
                label,
                trigger,
                motion: Default::default(),
            });
        }
    }

    fn subject_sheet(&mut self, ctx: &egui::Context) {
        let Some(OpenSubject {
            student,
            label,
            trigger,
            motion,
        }) = &mut self.subject_details
        else {
            return;
        };
        if self.agenda.account_state() != AccountState::SignedIn
            || !matches!(self.section, Section::Grades | Section::Attendance)
            || self.agenda.selected_student() != Some(student.as_str())
        {
            self.subject_details = None;
            return;
        }
        let week = CalendarRange::school_week(today()).ok();
        if !motion.closing() {
            self.agenda.load_if_idle(PortalQuery::Overview);
            if let Some(range) = week {
                self.agenda.load_if_idle(PortalQuery::Timetable(range));
            }
        }
        let pending =
            |view: &View<'_, PortalData>| matches!(view, View::Idle | View::Loading { .. });

        let grades = self.agenda.data(&PortalQuery::Grades);
        let mut cached = using_cached(&grades);
        let book = match verified(grades) {
            Some(PortalData::Grades(book)) => Some(book),
            _ => None,
        };
        cached |= book.is_some_and(|book| book.semester_cached(Period::Unknown));
        let overview = self.agenda.visible_data(&PortalQuery::Overview);
        let overview_pending = pending(&overview);
        cached |= using_cached(&overview);
        let overview = match verified(overview) {
            Some(PortalData::Overview(data)) => Some(data.as_ref()),
            _ => None,
        };
        cached |= overview.is_some_and(|data| data.has_cached_sections);
        let fallback =
            overview.and_then(|overview| grade_view::subject_with_dashboard(overview, book, label));
        let Some(book) = fallback
            .as_ref()
            .or(book)
            .filter(|book| grade_view::has_subject(book.subjects_by_period(), label))
        else {
            self.restore_subject_focus = Some(*trigger);
            self.subject_details = None;
            ctx.request_repaint();
            return;
        };
        let mut timetable_pending = false;
        let timetable = week.and_then(|range| {
            let view = self.agenda.visible_data(&PortalQuery::Timetable(range));
            timetable_pending = pending(&view);
            cached |= using_cached(&view);
            match verified(view) {
                Some(PortalData::Timetable(data)) => Some(data),
                _ => None,
            }
        });
        let sources = grade_view::DetailSources {
            overview,
            timetable,
            overview_pending,
            timetable_pending,
            cached,
            dashboard_grades: fallback.is_some(),
        };
        if grade_view::details(ctx, student, label, book, sources, motion) {
            self.restore_subject_focus = Some(*trigger);
            self.subject_details = None;
            ctx.request_repaint();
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
    entered: &mut Option<(Section, motion::Spring)>,
) -> f32 {
    let now = ctx.input(|input| input.time);
    if !entered.is_some_and(|(previous, _)| previous == section) {
        *entered = Some((section, motion::Spring::new(now, false)));
    }
    let (_, spring) = entered.as_mut().expect("active section");
    let progress = spring.sample(
        now,
        true,
        motion::EFFECTS,
        appearance::options(ctx).reduce_motion,
    );
    if spring.moving() {
        ctx.request_repaint();
    }
    egui::lerp(0.84..=1.0, progress.clamp(0.0, 1.0))
}

fn cubic_ease(progress: f32, x1: f32, x2: f32) -> f32 {
    cubic_bezier(progress, [x1, 1.0], [x2, 1.0])
}

fn cubic_bezier(progress: f32, [x1, y1]: [f32; 2], [x2, y2]: [f32; 2]) -> f32 {
    if progress == 0.0 || progress == 1.0 {
        return progress;
    }
    // Solve x(t) for the elapsed fraction, then sample y at that position.
    let mut lower = 0.0;
    let mut upper = 1.0;
    for _ in 0..12 {
        let t = (lower + upper) * 0.5;
        let s = 1.0 - t;
        let x = 3.0 * (x1 * s * s * t + x2 * s * t * t) + t * t * t;
        if x < progress {
            lower = t;
        } else {
            upper = t;
        }
    }
    let t = (lower + upper) * 0.5;
    let s = 1.0 - t;
    3.0 * (y1 * s * s * t + y2 * s * t * t) + t * t * t
}

fn login_role_selector(ui: &mut egui::Ui, parent: &mut bool, locale: Locale, p: Palette) {
    let (track, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 56.0), egui::Sense::hover());
    let role_id = |role| response.id.with(role);
    if ui.memory(|memory| {
        memory.allows_interaction(ui.layer_id())
            && matches!(memory.focused(), Some(id) if id == role_id(false) || id == role_id(true))
    }) {
        let target = ui.input_mut(|input| {
            if input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft) {
                Some(false)
            } else if input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight) {
                Some(true)
            } else {
                None
            }
        });
        if let Some(target) = target {
            *parent = target;
            ui.memory_mut(|memory| {
                memory.move_focus(egui::FocusDirection::None);
                memory.request_focus(role_id(target));
            });
        }
    }
    let options = appearance::options(ui.ctx());
    let inner = track.shrink(4.0);
    let size = egui::vec2(inner.width() / 2.0, inner.height());
    let slide = motion::selection(
        ui.ctx(),
        response.id.with("role-indicator"),
        *parent,
        motion::SPATIAL,
        options.reduce_motion,
    )
    .clamp(0.0, 1.0);
    let painter = ui.painter();
    painter.rect(
        track,
        28,
        p.high,
        p.control_border(),
        egui::StrokeKind::Inside,
    );
    painter.rect(
        egui::Rect::from_min_size(inner.min + egui::vec2(size.x * slide, 0.0), size),
        24,
        p.primary_container,
        if options.high_contrast {
            egui::Stroke::new(2.0_f32, p.primary)
        } else {
            egui::Stroke::NONE
        },
        egui::StrokeKind::Inside,
    );
    let current = *parent;
    for (index, label) in [Message::RoleStudent, Message::RoleParent]
        .into_iter()
        .enumerate()
    {
        let role = index == 1;
        let title = locale.text(label);
        let rect =
            egui::Rect::from_min_size(inner.min + egui::vec2(size.x * index as f32, 0.0), size);
        let option = ui.interact(rect, role_id(role), egui::Sense::click());
        option.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, role == current, title)
        });
        let radius = motion::press_radius(ui.ctx(), &option, 24.0, 12.0, options.reduce_motion);
        if option.hovered() || option.is_pointer_button_down_on() {
            let strength = if option.is_pointer_button_down_on() {
                0.12
            } else {
                0.08
            };
            painter.rect_filled(rect, radius, p.text.gamma_multiply(strength));
        }
        if option.has_focus() {
            painter.rect_stroke(
                rect,
                radius,
                egui::Stroke::new(2.0_f32, p.primary),
                egui::StrokeKind::Inside,
            );
        }
        let font = if role == current {
            egui::FontId::new(14.0, egui::FontFamily::Name("display".into()))
        } else {
            egui::FontId::proportional(14.0)
        };
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            title,
            font,
            p.text,
        );
        if option.clicked() {
            option.request_focus();
            *parent = role;
            ui.ctx().request_repaint();
        }
    }
}

fn login_field(
    ui: &mut egui::Ui,
    label: &str,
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
        ui.ctx()
            .accesskit_node_builder(input.id, |node| node.set_label(label));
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
    } else {
        let color = if row.response.contains_pointer() {
            p.text
        } else {
            p.outline
        };
        egui::Stroke::new(1.0_f32, color)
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
    let floating = input.has_focus() || !value.is_empty();
    let duration = if appearance::options(ui.ctx()).reduce_motion {
        0.0
    } else {
        0.15
    };
    let lift = ui
        .ctx()
        .animate_bool_with_time(input.id.with("label"), floating, duration);
    ui.painter().text(
        input.rect.min + egui::vec2(16.0, egui::lerp(17.0..=6.0, lift)),
        egui::Align2::LEFT_TOP,
        label,
        egui::FontId::proportional(egui::lerp(16.0..=12.0, lift)),
        if focused { p.primary } else { p.muted },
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
    if focused {
        ui.painter()
            .circle_stroke(center, 17.0, egui::Stroke::new(2.0_f32, p.primary));
    }
    if toggle.on_hover_text(label).clicked() {
        *visible = !*visible;
    }
    focused
}

fn verified(view: View<'_, PortalData>) -> Option<&PortalData> {
    match view {
        View::Ready(data) => Some(data),
        View::Loading { previous, preview } => previous.or(preview),
        View::Unavailable { previous, .. } => previous,
        View::Idle => None,
    }
}

impl eframe::App for Desktop {
    fn raw_input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        if self.agenda.account_state() == AccountState::SignedIn
            && self.subject_details.is_none()
            && ctx.memory(|memory| memory.top_modal_layer().is_none())
        {
            tune_wheel_scroll(self.section, &mut input.events);
        }
    }

    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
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
        let signed_in = self.agenda.account_state() == AccountState::SignedIn;
        if signed_in {
            self.restoring_session = false;
        } else {
            self.student_labels.clear();
            self.period = None;
            self.scroll_to_top = false;
            if self.section_entered.take().is_some() {
                self.day = today();
            }
        }
        if signed_in && navigation::show(ctx, &mut self.section, &mut self.settings) {
            self.scroll_to_top = true;
        }
        let p = Palette::current(ctx);
        let inset = if ctx.content_rect().width() < 600.0 {
            12
        } else {
            24
        };
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(p.surface)
                    .inner_margin(if signed_in {
                        egui::Margin::symmetric(inset, 12)
                    } else {
                        egui::Margin::ZERO
                    }),
            )
            .show(ctx, |ui| {
                if self.agenda.account_state() == AccountState::SignedIn {
                    self.signed_in(ui, focused);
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
        if self.agenda.account_state() == AccountState::SignedIn {
            self.settings.remember_section(self.section);
        }
        self.settings.show(ctx, self.agenda.last_complete_sync());
    }
}

fn tune_wheel_scroll(section: Section, events: &mut [egui::Event]) {
    if !matches!(section, Section::Home | Section::Grades) {
        return;
    }
    for event in events {
        if let egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta,
            modifiers: egui::Modifiers::NONE,
        } = event
        {
            delta.y *= 1.5;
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

struct StartupSmoke {
    desktop: Desktop,
    requested: bool,
    rendered: Rc<Cell<bool>>,
}

impl eframe::App for StartupSmoke {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if let Some(painted) = ctx.input(|input| {
            input.events.iter().find_map(|event| match event {
                egui::Event::Screenshot { image, .. } => {
                    Some(image.pixels.first().is_some_and(|background| {
                        image.pixels.iter().any(|pixel| pixel != background)
                    }))
                }
                _ => None,
            })
        }) {
            self.rendered.set(painted);
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        self.desktop.update(ctx, frame);
        if !self.requested {
            self.requested = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
            ctx.request_repaint();
        }
    }
}

fn main() -> eframe::Result {
    let argument = std::env::args_os().nth(1);
    if argument.as_deref() == Some(std::ffi::OsStr::new("--version")) {
        println!("{VERSION_LABEL}");
        return Ok(());
    }
    let smoke_test = argument.as_deref() == Some(std::ffi::OsStr::new("--smoke-test"));
    let rendered = Rc::new(Cell::new(false));
    let render_result = Rc::clone(&rendered);
    let viewport = egui::ViewportBuilder::default()
        .with_app_id("md.sime.opensime.native")
        .with_inner_size([1000.0, 720.0])
        .with_min_inner_size([380.0, 540.0]);
    let viewport =
        match eframe::icon_data::from_png_bytes(include_bytes!("../../src-tauri/icons/icon.png")) {
            Ok(icon) => viewport.with_icon(icon),
            Err(_) => viewport,
        };
    eframe::run_native(
        "Open SIME Native",
        eframe::NativeOptions {
            viewport,
            ..Default::default()
        },
        Box::new(move |cc| {
            appearance::apply(&cc.egui_ctx);
            if smoke_test {
                let desktop = Desktop::new(settings::Settings::in_memory(&cc.egui_ctx), None);
                return Ok(Box::new(StartupSmoke {
                    desktop,
                    requested: false,
                    rendered: render_result,
                }));
            }
            let mut desktop = Desktop::new(
                settings::Settings::load(&cc.egui_ctx),
                settings::saved_session_path(),
            );
            desktop.restore_session(&cc.egui_ctx);
            Ok(Box::new(desktop))
        }),
    )?;
    if smoke_test && !rendered.get() {
        return Err(eframe::Error::AppCreation(
            std::io::Error::other("Startup smoke test did not render the sign-in window").into(),
        ));
    }
    Ok(())
}

const VERSION_LABEL: &str = concat!("Open SIME Native ", env!("CARGO_PKG_VERSION"));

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
    assert_eq!(student.toggled(), Some(Toggled::True));
    assert_eq!(initial_parent.toggled(), Some(Toggled::False));
    frame(vec![egui::Event::AccessKitActionRequest(ActionRequest {
        action: Action::Click,
        target: *parent,
        data: None,
    })]);
    let update = frame(Vec::new());
    let (_, selected) = update.nodes.iter().find(|(id, _)| id == parent).unwrap();
    assert_eq!(selected.toggled(), Some(Toggled::True));
    let keyboard = frame(vec![egui::Event::Key {
        key: egui::Key::ArrowLeft,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }]);
    assert_eq!(keyboard.focus, *student_id);
    let (_, selected) = keyboard
        .nodes
        .iter()
        .find(|(id, _)| id == student_id)
        .unwrap();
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
fn faster_wheel_scroll_only_applies_to_unmodified_lines_on_home_and_grades() {
    use egui::{Event, Modifiers, MouseWheelUnit};

    for (section, speed) in [
        (Section::Home, 1.5),
        (Section::Grades, 1.5),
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
fn view_entrance_runs_once_per_section_and_respects_reduced_motion() {
    let ctx = egui::Context::default();
    let mut entered = None;
    let mut frame = |time, section| {
        let mut opacity = -1.0;
        let _ = ctx.run(
            egui::RawInput {
                time: Some(time),
                ..Default::default()
            },
            |ctx| opacity = view_entrance(ctx, section, &mut entered),
        );
        opacity
    };
    assert_eq!(frame(1.0, Section::Home), 0.84);
    let halfway = frame(1.11, Section::Home);
    assert!((0.98..1.0).contains(&halfway));
    assert_eq!(frame(1.25, Section::Home), 1.0);
    assert_eq!(frame(1.35, Section::Home), 1.0);
    assert_eq!(frame(1.36, Section::Grades), 0.84);

    appearance::configure(
        &ctx,
        appearance::AppearanceOptions {
            reduce_motion: true,
            ..Default::default()
        },
    );
    assert_eq!(frame(1.37, Section::Timetable), 1.0);
}

#[cfg(test)]
#[test]
fn sign_in_labels_remain_visible_above_entered_text() {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    appearance::configure(
        &ctx,
        appearance::AppearanceOptions {
            reduce_motion: true,
            ..Default::default()
        },
    );
    let label = "Nume de utilizator";
    let render = |value: &mut String, request_focus| {
        let mut field = egui::Id::NULL;
        let mut top = 0.0;
        let output = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let response = login_field(ui, label, value, None);
                field = response.id;
                top = response.rect.top();
                if request_focus {
                    response.request_focus();
                }
            });
        });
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
    let (field, top, empty) = render(&mut value, true);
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
    let (field, top, focused) = render(&mut value, false);
    assert_eq!(position(&focused, label) - top, 6.0);

    ctx.memory_mut(|memory| memory.surrender_focus(field));
    value = "Elev Sintetic".into();
    let (_, _, filled) = render(&mut value, false);
    assert!(position(&filled, label) < position(&filled, "Elev Sintetic"));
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
