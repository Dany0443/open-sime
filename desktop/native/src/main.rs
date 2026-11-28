#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod appearance;
mod attendance_view;
mod grade_view;
mod home_view;
mod locale;
mod profile_view;
mod schedule_view;
mod settings;
mod student_switcher;

use appearance::Palette;
use eframe::egui::{self, RichText};
use locale::{Locale, Message};
use open_sime_native::{
    View,
    app::{AccountState, App, SyncState},
    grades::Period,
    portal::{
        Role,
        client::{PortalClient, PortalData, PortalQuery},
        documents::Documents,
        http::Https,
    },
    timetable::{CalendarRange, LocalDate, school_time_at_utc},
};
use std::{
    collections::HashMap,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

type Agenda = App<PortalClient<Https, Documents>>;

#[derive(Clone, Copy, Hash, PartialEq)]
enum Section {
    Home,
    Timetable,
    Grades,
    Attendance,
    Homework,
    Profile,
}

impl Section {
    const ALL: [Self; 6] = [
        Self::Home,
        Self::Grades,
        Self::Timetable,
        Self::Attendance,
        Self::Homework,
        Self::Profile,
    ];

    fn title(self, locale: Locale) -> &'static str {
        match self {
            Self::Home => locale.text(Message::TabHome),
            Self::Timetable => locale.text(Message::TabTimetable),
            Self::Grades => locale.text(Message::TabMarks),
            Self::Attendance => locale.text(Message::TabAbsences),
            Self::Homework => locale.text(Message::TabHomework),
            Self::Profile => locale.text(Message::TabProfileShort),
        }
    }
}

struct Desktop {
    agenda: Agenda,
    username: String,
    password: String,
    parent: bool,
    password_visible: bool,
    settings: settings::Settings,
    student_labels: HashMap<String, student_switcher::StudentLabels>,
    subject_details: Option<(String, String, egui::Id)>,
    restore_subject_focus: Option<egui::Id>,
    section: Section,
    section_entered: Option<(Section, f64)>,
    day: LocalDate,
    period: Option<Period>,
    error: Option<Message>,
}

impl Desktop {
    fn new(ctx: &egui::Context) -> Self {
        Self {
            agenda: Agenda::default(),
            username: String::new(),
            password: String::new(),
            parent: false,
            password_visible: false,
            settings: settings::Settings::load(ctx),
            student_labels: HashMap::new(),
            subject_details: None,
            restore_subject_focus: None,
            section: Section::Home,
            section_entered: None,
            day: today(),
            period: None,
            error: None,
        }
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
                let settings = ui
                    .add_sized(
                        [48.0, 48.0],
                        egui::Button::new(RichText::new("⚙").size(23.0).color(p.muted))
                            .frame(false),
                    )
                    .on_hover_text(locale.text(Message::SettingsTitle));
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
        ui.horizontal(|ui| {
            let width = (ui.available_width() - ui.spacing().item_spacing.x) / 2.0;
            for (parent, title) in [
                (false, locale.text(Message::RoleStudent)),
                (true, locale.text(Message::RoleParent)),
            ] {
                let active = self.parent == parent;
                let background = if active { p.primary } else { p.high };
                let text = RichText::new(title).strong().color(if active {
                    p.on_primary
                } else {
                    p.muted
                });
                if ui
                    .add_sized(
                        [width, 48.0],
                        appearance::pill(text, background, if active { 16 } else { 24 })
                            .stroke(p.control_border()),
                    )
                    .clicked()
                {
                    self.parent = parent;
                }
            }
        });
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
                self.password_visible = false;
                let ctx = ui.ctx().clone();
                let role = if self.parent {
                    Role::Parent
                } else {
                    Role::Student
                };
                self.error = self
                    .agenda
                    .sign_in(
                        || Https::new().map(|http| PortalClient::new(http, Documents)),
                        role,
                        self.username.clone(),
                        std::mem::take(&mut self.password),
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
            AccountState::SignInFailed(open_sime_native::portal::login::LoginError::Rejected) => {
                Some(Message::ErrInvalidCredentials)
            }
            AccountState::SignInFailed(_) if wait.is_zero() => Some(Message::AuthFailed),
            AccountState::SessionExpired => Some(Message::ErrSessionExpired),
            _ => None,
        };
        if let Some(error) = self.error.or(state_message) {
            ui.label(locale.text(error));
        }
    }

    fn navigation(&mut self, ctx: &egui::Context) {
        let locale = Locale::current(ctx);
        let p = Palette::current(ctx);
        let width = ctx.content_rect().width();
        if width >= 600.0 {
            let wide = width >= 840.0;
            let rail_width = if wide { 280.0 } else { 80.0 };
            egui::SidePanel::left("primary-navigation")
                .exact_width(rail_width)
                .resizable(false)
                .frame(
                    egui::Frame::new()
                        .fill(p.surface)
                        .stroke(egui::Stroke::new(1.0_f32, p.divider))
                        .inner_margin(egui::Margin::symmetric(11, 19)),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.add_space(if wide { 12.0 } else { 8.0 });
                        appearance::brand_icon(ui, 40.0);
                        if wide {
                            ui.label(RichText::new("Open SIME").strong().size(22.0));
                        }
                    });
                    ui.add_space(8.0);
                    ui.separator();
                    for section in Section::ALL
                        .into_iter()
                        .filter(|section| *section != Section::Profile)
                    {
                        self.nav_button(ui, section, wide, p);
                    }
                    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                        let settings = ui.add_sized(
                            [ui.available_width(), 56.0],
                            egui::Button::new(locale.text(Message::SettingsTitle)).frame(false),
                        );
                        if settings.clicked() {
                            self.settings.open(settings.id);
                        }
                        self.nav_button(ui, Section::Profile, wide, p);
                        ui.separator();
                    });
                });
        } else {
            egui::TopBottomPanel::bottom("primary-navigation")
                .exact_height(80.0)
                .frame(
                    egui::Frame::new()
                        .fill(p.low)
                        .inner_margin(egui::Margin::same(4)),
                )
                .show(ctx, |ui| {
                    ui.columns(Section::ALL.len() - 1, |columns| {
                        for (column, section) in columns.iter_mut().zip(Section::ALL) {
                            self.nav_button(column, section, false, p);
                        }
                    });
                });
        }
    }

    fn nav_button(&mut self, ui: &mut egui::Ui, section: Section, wide: bool, p: Palette) {
        let locale = Locale::current(ui.ctx());
        let active = section == self.section;
        let icon = match section {
            Section::Home => "⌂",
            Section::Timetable => "▦",
            Section::Grades => "★",
            Section::Attendance => "◷",
            Section::Homework => "▤",
            Section::Profile => "●",
        };
        let full_title = section.title(locale);
        let compact_title = match (locale, section) {
            (Locale::Ru, Section::Grades) => locale.text(Message::TabGradesCompact),
            (Locale::Ru, Section::Homework) => locale.text(Message::TabHomeworkCompact),
            _ => full_title,
        };
        let title = if wide {
            format!("{icon}    {full_title}")
        } else {
            format!("{icon}\n{compact_title}")
        };
        let fill = if active {
            p.secondary_container
        } else {
            egui::Color32::TRANSPARENT
        };
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 56.0), egui::Sense::click());
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::Button,
                true,
                active,
                section.title(locale),
            )
        });
        let fill = if response.hovered() && !active {
            p.high
        } else {
            fill
        };
        ui.painter().rect_filled(rect, 24, fill);
        if response.has_focus() {
            ui.painter().rect_stroke(
                rect.shrink(1.0),
                24,
                egui::Stroke::new(2.0_f32, p.primary),
                egui::StrokeKind::Inside,
            );
        }
        let (position, alignment) = if wide {
            (
                rect.left_center() + egui::vec2(16.0, 0.0),
                egui::Align2::LEFT_CENTER,
            )
        } else {
            (rect.center(), egui::Align2::CENTER_CENTER)
        };
        ui.painter().text(
            position,
            alignment,
            title,
            egui::FontId::proportional(if wide { 14.0 } else { 12.0 }),
            if active { p.text } else { p.muted },
        );
        if response.clicked() {
            self.section = section;
        }
    }

    fn signed_in(&mut self, ui: &mut egui::Ui) {
        let locale = Locale::current(ui.ctx());
        let Some(current) = self.agenda.selected_student() else {
            return;
        };
        let mut student = current.to_owned();
        if let View::Ready(PortalData::Overview(data)) = self.agenda.data(&PortalQuery::Overview) {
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
        let initials = appearance::initials(if self.parent {
            locale.text(Message::RoleParent)
        } else {
            name.unwrap_or_else(|| locale.text(Message::RoleStudent))
        });
        let p = Palette::current(ui.ctx());
        let mut logout = false;
        ui.horizontal(|ui| {
            let heading_width = (ui.available_width() - 128.0).max(92.0);
            ui.allocate_ui_with_layout(
                egui::vec2(heading_width, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_width(heading_width);
                    ui.label(appearance::display(self.section.title(locale), 26.0));
                    if self.parent {
                        let class = details
                            .and_then(student_switcher::StudentLabels::class_name)
                            .map(|class| format!("{}{class}", locale.text(Message::ClassPrefix)));
                        let subtitle = match (name, class) {
                            (Some(name), Some(class)) => Some(format!("{name} · {class}")),
                            (Some(name), None) => Some(name.to_owned()),
                            (None, class) => class,
                        };
                        if let Some(subtitle) = subtitle {
                            ui.label(RichText::new(subtitle).color(p.muted).size(13.0));
                        }
                    }
                },
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.menu_button(appearance::display(initials, 15.0), |ui| {
                    if ui.button(locale.text(Message::TabProfile)).clicked() {
                        self.section = Section::Profile;
                        ui.close();
                    }
                    ui.separator();
                    if ui.button(locale.text(Message::Logout)).clicked() {
                        logout = true;
                        ui.close();
                    }
                })
                .response
                .on_hover_text(locale.text(Message::AccountMenuAria));
                let settings = ui
                    .button("⚙")
                    .on_hover_text(locale.text(Message::SettingsTitle));
                if settings.clicked() {
                    self.settings.open(settings.id);
                }
                let dark = ui.ctx().theme() == egui::Theme::Dark;
                if ui
                    .button(if dark { "☀" } else { "☾" })
                    .on_hover_text(locale.text(Message::ThemeChange))
                    .clicked()
                {
                    self.settings.toggle_theme(ui.ctx());
                }
            });
        });
        if logout {
            self.student_labels.clear();
            self.period = None;
            self.agenda.logout();
            self.username.clear();
            self.section = Section::Home;
        }
        if self.agenda.account_state() != AccountState::SignedIn {
            return;
        }
        if let Some(next) = student_switcher::strip(
            ui,
            self.agenda.students(),
            &self.student_labels,
            &student,
            matches!(
                self.agenda.data(&self.query()),
                View::Idle | View::Loading { .. }
            ),
        ) {
            student = next;
        }
        if self.agenda.selected_student() != Some(student.as_str()) {
            self.period = None;
            ui.ctx().request_repaint();
        }
        self.agenda.select_student(&student);
        ui.separator();
        let seconds = unix_seconds();
        let now = school_clock(seconds);
        if self.section == Section::Timetable {
            schedule_view::picker(ui, &mut self.day, now.day);
        }
        if matches!(self.section, Section::Home | Section::Timetable) {
            ui.ctx()
                .request_repaint_after(Duration::from_secs(60 - seconds % 60));
        }
        let sync = self.agenda.sync_state();
        ui.horizontal_wrapped(|ui| {
            let wait = self.agenda.retry_after();
            if ui
                .add_enabled(
                    wait.is_zero() && sync != SyncState::Running,
                    egui::Button::new(locale.text(if sync == SyncState::Running {
                        Message::SyncSyncing
                    } else {
                        Message::SyncNow
                    })),
                )
                .clicked()
            {
                self.agenda.sync(PortalQuery::for_sync(
                    now.day,
                    (self.section == Section::Timetable).then_some(self.day),
                ));
                ui.ctx().request_repaint();
            }
            let grades_partial = matches!(
                self.agenda.data(&PortalQuery::Grades),
                View::Ready(PortalData::Grades(book)) if book.first.is_err() || book.second.is_err()
            );
            if sync == SyncState::Incomplete || (sync == SyncState::Complete && grades_partial) {
                ui.label(locale.text(Message::SyncIncomplete));
            }
            if !wait.is_zero() {
                ui.label(locale.format(
                    Message::RefreshIn,
                    &[("count", wait.as_secs().saturating_add(1).to_string())],
                ));
                ui.ctx().request_repaint_after(Duration::from_secs(1));
            }
        });
        let query = self.query();
        let today_schedule = CalendarRange::school_week(now.day)
            .ok()
            .map(PortalQuery::Timetable);
        if self.agenda.sync_state() != SyncState::Running && self.agenda.retry_after().is_zero() {
            if matches!(self.agenda.data(&query), View::Idle) {
                self.agenda.refresh(query);
            }
            if self.section == Section::Home
                && !matches!(self.agenda.data(&query), View::Idle | View::Loading { .. })
                && let Some(schedule) = today_schedule
                && matches!(self.agenda.data(&schedule), View::Idle)
            {
                self.agenda.refresh(schedule);
            }
            if self.section == Section::Profile {
                self.load_teacher_sources(today_schedule);
            }
        }
        ui.separator();
        let entrance = view_entrance(ui.ctx(), self.section, &mut self.section_entered);
        let selected = egui::ScrollArea::vertical()
            .id_salt((
                self.section,
                query,
                &student,
                (self.section == Section::Timetable).then_some(self.day),
            ))
            .show(ui, |ui| {
                if entrance < 1.0 {
                    ui.multiply_opacity(entrance);
                    ui.add_space(6.0 * (1.0 - entrance));
                }
                if self.section == Section::Home {
                    let overview = self.agenda.data(&query);
                    match overview {
                        View::Loading { previous: None } => {
                            ui.label(locale.text(Message::SyncSyncing));
                        }
                        View::Unavailable {
                            previous: Some(_), ..
                        } => {
                            ui.label(locale.text(Message::SyncCached));
                        }
                        View::Unavailable { previous: None, .. } => {
                            ui.label(locale.text(Message::SyncFailed));
                        }
                        _ => {}
                    }
                    let overview = match verified(overview) {
                        Some(PortalData::Overview(overview)) => Some(overview.as_ref()),
                        _ => None,
                    };
                    let grades = match verified(self.agenda.data(&PortalQuery::Grades)) {
                        Some(PortalData::Grades(grades)) => Some(grades),
                        _ => None,
                    };
                    let schedule =
                        today_schedule.map_or(View::Idle, |query| self.agenda.data(&query));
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
                    schedule_view::timetable(ui, self.agenda.data(&query), self.day, now);
                    return None;
                }
                let data = match self.agenda.data(&query) {
                    View::Idle => {
                        ui.label(locale.text(Message::DataUnavailable));
                        None
                    }
                    View::Loading { previous } => {
                        appearance::spinner(ui);
                        previous
                    }
                    View::Unavailable { previous, .. } => {
                        ui.label(if previous.is_some() {
                            locale.text(Message::SyncCached)
                        } else {
                            locale.text(Message::FetchFailed)
                        });
                        previous
                    }
                    View::Ready(data) => Some(data),
                };
                match data {
                    Some(PortalData::Grades(book)) => grade_view::grades(ui, book),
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
                                            if selected { 16 } else { 24 },
                                        )
                                        .stroke(p.control_border())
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
                            ui.push_id((&student, *period), |ui| {
                                attendance_view::show(ui, &data.attendance, *period, grades)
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
                                &data.profile,
                                name,
                                index.unwrap_or_default(),
                                self.agenda.data(&PortalQuery::Grades),
                                today_schedule.map_or(View::Idle, |query| self.agenda.data(&query)),
                            );
                            None
                        }
                        _ => None,
                    },
                    Some(PortalData::Timetable(_)) => None,
                    None => None,
                }
            })
            .inner;
        if let Some((label, trigger)) = selected {
            self.subject_details = Some((student, label, trigger));
        }
    }

    fn subject_sheet(&mut self, ctx: &egui::Context) {
        let Some((student, label, trigger)) = &self.subject_details else {
            return;
        };
        if self.agenda.account_state() != AccountState::SignedIn
            || !matches!(self.section, Section::Grades | Section::Attendance)
            || self.agenda.selected_student() != Some(student.as_str())
        {
            self.subject_details = None;
            return;
        }
        let Some(PortalData::Grades(book)) = verified(self.agenda.data(&PortalQuery::Grades))
        else {
            self.subject_details = None;
            return;
        };
        let overview = match verified(self.agenda.data(&PortalQuery::Overview)) {
            Some(PortalData::Overview(data)) => Some(data.as_ref()),
            _ => None,
        };
        let timetable = CalendarRange::school_week(today()).ok().and_then(|range| {
            match verified(self.agenda.data(&PortalQuery::Timetable(range))) {
                Some(PortalData::Timetable(data)) => Some(data),
                _ => None,
            }
        });
        if grade_view::details(ctx, student, label, book, overview, timetable) {
            self.restore_subject_focus = Some(*trigger);
            self.subject_details = None;
            ctx.request_repaint();
        }
    }

    fn load_teacher_sources(&mut self, timetable: Option<PortalQuery>) {
        let overview = self.agenda.data(&PortalQuery::Overview);
        if matches!(overview, View::Loading { .. })
            || verified(overview).is_none()
            || !self.agenda.retry_after().is_zero()
        {
            return;
        }
        let queries = [Some(PortalQuery::Grades), timetable];
        if queries
            .iter()
            .flatten()
            .any(|query| matches!(self.agenda.data(query), View::Loading { .. }))
        {
            return;
        }
        // The existing worker verifies ownership and serializes portal reads.
        // Request each missing source only once.
        for query in queries.into_iter().flatten() {
            if matches!(self.agenda.data(&query), View::Idle) {
                self.agenda.refresh(query);
                break;
            }
        }
    }
}

fn view_entrance(
    ctx: &egui::Context,
    section: Section,
    entered: &mut Option<(Section, f64)>,
) -> f32 {
    let now = ctx.input(|input| input.time);
    if !entered.is_some_and(|(previous, _)| previous == section) {
        *entered = Some((section, now));
    }
    if appearance::options(ctx).reduce_motion {
        return 1.0;
    }
    let elapsed = now - entered.expect("active section").1;
    let progress = (elapsed / 0.22).clamp(0.0, 1.0) as f32;
    if progress < 1.0 {
        ctx.request_repaint();
    }
    web_view_ease(progress)
}

fn web_view_ease(progress: f32) -> f32 {
    if progress == 0.0 || progress == 1.0 {
        return progress;
    }
    // CSS cubic-bezier(0.22, 1, 0.36, 1): solve x(t), then evaluate y(t).
    let mut lower = 0.0;
    let mut upper = 1.0;
    for _ in 0..12 {
        let t = (lower + upper) * 0.5;
        let s = 1.0 - t;
        let x = 3.0 * (0.22 * s * s * t + 0.36 * s * t * t) + t * t * t;
        if x < progress {
            lower = t;
        } else {
            upper = t;
        }
    }
    let s = 1.0 - (lower + upper) * 0.5;
    1.0 - s * s * s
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
        View::Loading { previous } | View::Unavailable { previous, .. } => previous,
        View::Idle => None,
    }
}

impl eframe::App for Desktop {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.agenda.poll();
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
        if !signed_in {
            self.student_labels.clear();
            self.period = None;
            self.section_entered = None;
        }
        if signed_in {
            self.navigation(ctx);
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
                    self.signed_in(ui);
                } else {
                    self.login(ui);
                }
            });
        self.subject_sheet(ctx);
        self.settings.show(ctx);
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
    let utc = unix_day(seconds / 86400).parse().expect("supported date");
    let minute = ((seconds % 86400) / 60) as u16;
    let (day, minute) = school_time_at_utc(utc, minute).expect("supported school date");
    schedule_view::SchoolClock { day, minute }
}

// Gregorian civil date from days since the Unix epoch.
fn unix_day(days: u64) -> String {
    let shifted = days + 719468;
    let era = shifted / 146097;
    let day_of_era = shifted % 146097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36524 - day_of_era / 146096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let march_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * march_month + 2) / 5 + 1;
    let month = if march_month < 10 {
        march_month + 3
    } else {
        march_month - 9
    };
    let year = year + u64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

fn main() -> eframe::Result {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--version")) {
        println!("Open SIME Native {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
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
        Box::new(|cc| {
            appearance::apply(&cc.egui_ctx);
            Ok(Box::new(Desktop::new(&cc.egui_ctx)))
        }),
    )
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
    assert_eq!(frame(1.0, Section::Home), 0.0);
    let halfway = frame(1.11, Section::Home);
    assert!((0.95..0.98).contains(&halfway));
    assert_eq!(frame(1.22, Section::Home), 1.0);
    assert_eq!(frame(1.35, Section::Home), 1.0);
    assert_eq!(frame(1.36, Section::Grades), 0.0);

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
