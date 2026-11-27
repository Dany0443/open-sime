#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod appearance;

use appearance::Palette;
use eframe::egui::{self, RichText};
use open_sime_native::{
    View,
    app::{AccountState, App},
    grades::{self, Estimate, Mark, Period},
    portal::{
        Role,
        client::{PortalClient, PortalData, PortalQuery},
        documents::Documents,
        http::Https,
    },
    timetable::{CalendarRange, LocalDate},
};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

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
        Self::Timetable,
        Self::Grades,
        Self::Attendance,
        Self::Homework,
        Self::Profile,
    ];

    fn title(self) -> &'static str {
        match self {
            Self::Home => "Acasă",
            Self::Timetable => "Orar",
            Self::Grades => "Reușita",
            Self::Attendance => "Absențe",
            Self::Homework => "Teme",
            Self::Profile => "Profil",
        }
    }
}

struct Desktop {
    agenda: Agenda,
    username: String,
    password: String,
    parent: bool,
    password_visible: bool,
    settings: bool,
    section: Section,
    day: LocalDate,
    period: Period,
    error: Option<&'static str>,
}

impl Desktop {
    fn new() -> Self {
        Self {
            agenda: Agenda::default(),
            username: String::new(),
            password: String::new(),
            parent: false,
            password_visible: false,
            settings: false,
            section: Section::Home,
            day: today(),
            period: Period::First,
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
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(((bounds.height() - 514.0) * 0.5).max(20.0));
                ui.vertical_centered(|ui| {
                    let width = (ui.available_width() - 40.0).clamp(280.0, 458.0);
                    ui.allocate_ui_with_layout(
                        egui::vec2(width, 0.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_width(width);
                            egui::Frame::new()
                                .fill(p.low)
                                .corner_radius(44)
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
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(46.0), egui::Sense::hover());
            appearance::scallop(ui.painter(), rect.center(), 18.0, p.primary);
            ui.label(appearance::display("Open SIME", 22.0));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add_sized(
                        [48.0, 48.0],
                        egui::Button::new(RichText::new("⚙").size(23.0).color(p.muted))
                            .frame(false),
                    )
                    .on_hover_text("Setări")
                    .clicked()
                {
                    self.settings = true;
                }
            });
        });
        ui.add_space(20.0);
        ui.label(appearance::display("Autentificare", 36.0));
        ui.label(
            RichText::new("Folosește contul tău de pe agenda.sime.md.")
                .size(16.0)
                .color(p.muted),
        );
        ui.add_space(20.0);
        ui.horizontal(|ui| {
            let width = (ui.available_width() - ui.spacing().item_spacing.x) / 2.0;
            for (parent, title) in [(false, "Elev"), (true, "Părinte")] {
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
                        appearance::pill(text, background, if active { 16 } else { 24 }),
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
        ui.add_enabled_ui(!busy, |ui| {
            let width = ui.available_width();
            ui.add_sized(
                [width, 60.0],
                egui::TextEdit::singleline(&mut self.username)
                    .char_limit(128)
                    .hint_text("Nume de utilizator")
                    .margin(egui::Margin::same(16)),
            );
            ui.add_space(10.0);
            let password = egui::Frame::new()
                .fill(p.input)
                .corner_radius(16)
                .stroke(egui::Stroke::new(1.0_f32, p.outline))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.horizontal(|ui| {
                        let pass = ui.add_sized(
                            [width - 51.0, 60.0],
                            egui::TextEdit::singleline(&mut self.password)
                                .password(!self.password_visible)
                                .char_limit(256)
                                .hint_text("Parolă")
                                .frame(false)
                                .margin(egui::Margin::same(16)),
                        );
                        let label = if self.password_visible {
                            "Ascunde parola"
                        } else {
                            "Arată parola"
                        };
                        let (rect, toggle) =
                            ui.allocate_exact_size(egui::vec2(48.0, 48.0), egui::Sense::click());
                        toggle.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label)
                        });
                        let center = rect.center();
                        let stroke = egui::Stroke::new(2.0_f32, p.muted);
                        ui.painter().add(egui::Shape::closed_line(
                            vec![
                                center + egui::vec2(-10.0, 0.0),
                                center + egui::vec2(-5.0, -5.0),
                                center + egui::vec2(0.0, -6.0),
                                center + egui::vec2(5.0, -5.0),
                                center + egui::vec2(10.0, 0.0),
                                center + egui::vec2(5.0, 5.0),
                                center + egui::vec2(0.0, 6.0),
                                center + egui::vec2(-5.0, 5.0),
                            ],
                            stroke,
                        ));
                        ui.painter().circle_filled(center, 3.0, p.muted);
                        if self.password_visible {
                            ui.painter().line_segment(
                                [
                                    center + egui::vec2(-8.0, -8.0),
                                    center + egui::vec2(8.0, 8.0),
                                ],
                                stroke,
                            );
                        }
                        if toggle.has_focus() {
                            ui.painter().circle_stroke(
                                center,
                                17.0,
                                egui::Stroke::new(2.0_f32, p.primary),
                            );
                        }
                        if toggle.on_hover_text(label).clicked() {
                            self.password_visible = !self.password_visible;
                        }
                        pass
                    })
                    .inner
                })
                .inner;
            ui.add_space(10.0);
            let submit = ui
                .vertical_centered(|ui| {
                    ui.add_enabled(
                        wait.is_zero(),
                        appearance::pill(
                            appearance::display(
                                if busy {
                                    "Se verifică…"
                                } else {
                                    "Intră în cont"
                                },
                                15.0,
                            )
                            .color(p.on_primary),
                            p.primary,
                            25,
                        )
                        .min_size(egui::vec2(width, 50.0)),
                    )
                })
                .inner;
            if wait.is_zero()
                && (submit.clicked()
                    || (password.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))))
            {
                if self.username.trim().is_empty() || self.password.is_empty() {
                    self.error = Some("Completează numele de utilizator și parola.");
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
                    .map(|_| "Autentificarea nu a putut porni.");
            }
        });
        if busy {
            ui.spinner();
        }
        if !wait.is_zero() {
            ui.label(format!(
                "Încearcă din nou peste {} s.",
                wait.as_secs().saturating_add(1)
            ));
            ui.ctx().request_repaint_after(Duration::from_secs(1));
        }
        let state_message = match self.agenda.account_state() {
            AccountState::SignInFailed(open_sime_native::portal::login::LoginError::Rejected) => {
                Some("Nume de utilizator sau parolă incorectă.")
            }
            AccountState::SignInFailed(_) if wait.is_zero() => {
                Some("Autentificarea nu a reușit. Încearcă din nou.")
            }
            AccountState::SessionExpired => Some("Sesiunea a expirat. Autentifică-te din nou."),
            _ => None,
        };
        if let Some(error) = self.error.or(state_message) {
            ui.label(error);
        }
    }

    fn navigation(&mut self, ctx: &egui::Context) {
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
                        if ui
                            .add_sized(
                                [ui.available_width(), 56.0],
                                egui::Button::new("Setări").frame(false),
                            )
                            .clicked()
                        {
                            self.settings = true;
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
                    ui.columns(Section::ALL.len(), |columns| {
                        for (column, section) in columns.iter_mut().zip(Section::ALL) {
                            self.nav_button(column, section, false, p);
                        }
                    });
                });
        }
    }

    fn nav_button(&mut self, ui: &mut egui::Ui, section: Section, wide: bool, p: Palette) {
        let active = section == self.section;
        let icon = match section {
            Section::Home => "⌂",
            Section::Timetable => "▦",
            Section::Grades => "★",
            Section::Attendance => "◷",
            Section::Homework => "▤",
            Section::Profile => "●",
        };
        let title = if wide {
            format!("{icon}    {}", section.title())
        } else {
            format!("{icon}\n{}", section.title())
        };
        let fill = if active {
            p.secondary_container
        } else {
            egui::Color32::TRANSPARENT
        };
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 56.0), egui::Sense::click());
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::Button, true, active, section.title())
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

    fn settings(&mut self, ctx: &egui::Context) {
        if !self.settings {
            return;
        }
        let p = Palette::current(ctx);
        let mut theme = ctx.options(|options| options.theme_preference);
        let modal = egui::Modal::new(egui::Id::new("settings"))
            .backdrop_color(egui::Color32::from_black_alpha(115))
            .frame(
                egui::Frame::new()
                    .fill(p.high)
                    .corner_radius(32)
                    .stroke(egui::Stroke::new(1.0_f32, p.divider))
                    .inner_margin(24),
            )
            .show(ctx, |ui| {
                ui.set_width((ctx.content_rect().width() - 80.0).clamp(220.0, 470.0));
                ui.horizontal(|ui| {
                    ui.label(appearance::display("Setări", 24.0));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add_sized([48.0, 48.0], egui::Button::new("×").frame(false))
                            .on_hover_text("Închide")
                            .clicked()
                        {
                            ui.close();
                        }
                    });
                });
                ui.separator();
                ui.label(appearance::display("Temă", 16.0));
                ui.horizontal(|ui| {
                    let dark = ctx.theme() == egui::Theme::Dark;
                    for (is_dark, value, label) in [
                        (false, egui::ThemePreference::Light, "Luminoasă"),
                        (true, egui::ThemePreference::Dark, "Întunecată"),
                    ] {
                        let selected = is_dark == dark;
                        let fill = if selected { p.primary } else { p.highest };
                        let text = RichText::new(label).color(if selected {
                            p.on_primary
                        } else {
                            p.text
                        });
                        if ui
                            .add_sized([110.0, 48.0], appearance::pill(text, fill, 24))
                            .clicked()
                        {
                            theme = value;
                        }
                    }
                });
            });
        if modal.should_close() {
            self.settings = false;
        }
        if theme != ctx.options(|options| options.theme_preference) {
            ctx.set_theme(theme);
        }
    }

    fn signed_in(&mut self, ui: &mut egui::Ui) {
        let mut student = self
            .agenda
            .selected_student()
            .unwrap_or_default()
            .to_owned();
        let selected = self
            .agenda
            .students()
            .iter()
            .find(|item| item.id == student);
        let name = selected
            .and_then(|entry| entry.name.as_deref())
            .unwrap_or("Elev");
        let initials: String = name
            .split_whitespace()
            .take(2)
            .filter_map(|part| part.chars().next())
            .flat_map(char::to_uppercase)
            .collect();
        let p = Palette::current(ui.ctx());
        let mut logout = false;
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(appearance::display(self.section.title(), 26.0));
                if let Some(student) = selected.and_then(|entry| entry.name.as_deref()) {
                    ui.label(RichText::new(student).color(p.muted).size(13.0));
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.menu_button(appearance::display(initials, 15.0), |ui| {
                    if ui.button("Profil și profesori").clicked() {
                        self.section = Section::Profile;
                        ui.close();
                    }
                    if self.agenda.students().len() > 1 {
                        ui.separator();
                        for (index, entry) in self.agenda.students().iter().enumerate() {
                            let name = entry
                                .name
                                .clone()
                                .unwrap_or_else(|| format!("Elev {}", index + 1));
                            if ui
                                .selectable_value(&mut student, entry.id.clone(), name)
                                .clicked()
                            {
                                ui.close();
                            }
                        }
                    }
                    ui.separator();
                    if ui.button("Deconectare").clicked() {
                        logout = true;
                        ui.close();
                    }
                })
                .response
                .on_hover_text("Cont utilizator");
                if ui.button("⚙").on_hover_text("Setări").clicked() {
                    self.settings = true;
                }
                let dark = ui.ctx().theme() == egui::Theme::Dark;
                if ui
                    .button(if dark { "☀" } else { "☾" })
                    .on_hover_text("Schimbă tema")
                    .clicked()
                {
                    ui.ctx().set_theme(if dark {
                        egui::ThemePreference::Light
                    } else {
                        egui::ThemePreference::Dark
                    });
                }
            });
        });
        if logout {
            self.agenda.logout();
            self.username.clear();
            self.section = Section::Home;
        }
        if self.agenda.account_state() != AccountState::SignedIn {
            return;
        }
        self.agenda.select_student(&student);
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            if self.section == Section::Timetable {
                if ui.button("Ziua anterioară").clicked()
                    && let Some(day) = self.day.shift_days(-1)
                {
                    self.day = day;
                }
                ui.label(self.day.to_string());
                if ui.button("Ziua următoare").clicked()
                    && let Some(day) = self.day.shift_days(1)
                {
                    self.day = day;
                }
                if ui.button("Azi").clicked() {
                    self.day = today();
                }
            }
            if self.section == Section::Attendance {
                ui.selectable_value(&mut self.period, Period::First, "Semestrul I");
                ui.selectable_value(&mut self.period, Period::Second, "Semestrul II");
                ui.selectable_value(&mut self.period, Period::Unknown, "Perioadă necunoscută");
            }
            let wait = self.agenda.retry_after();
            if ui
                .add_enabled(wait.is_zero(), egui::Button::new("Actualizează"))
                .clicked()
            {
                self.agenda.refresh(self.query());
            }
            if !wait.is_zero() {
                ui.label(format!(
                    "Actualizare peste {} s",
                    wait.as_secs().saturating_add(1)
                ));
                ui.ctx().request_repaint_after(Duration::from_secs(1));
            }
        });
        let query = self.query();
        if matches!(self.agenda.data(&query), View::Idle) && self.agenda.retry_after().is_zero() {
            self.agenda.refresh(query);
        }
        if self.section == Section::Home
            && !matches!(self.agenda.data(&query), View::Idle)
            && self.agenda.retry_after().is_zero()
            && let Ok(week) = CalendarRange::school_week(today())
        {
            let schedule = PortalQuery::Timetable(week);
            if matches!(self.agenda.data(&schedule), View::Idle) {
                self.agenda.refresh(schedule);
            }
        }
        ui.separator();
        egui::ScrollArea::vertical()
            .id_salt((query, &student))
            .show(ui, |ui| {
                if self.section == Section::Home {
                    self.home_timetable(ui);
                }
                let data = match self.agenda.data(&query) {
                    View::Idle => {
                        ui.label("Date indisponibile.");
                        None
                    }
                    View::Loading { previous } => {
                        ui.spinner();
                        previous
                    }
                    View::Unavailable { previous, .. } => {
                        ui.label(if previous.is_some() {
                            "Actualizare eșuată. Se afișează datele verificate anterior."
                        } else {
                            "Date indisponibile. Încearcă să actualizezi."
                        });
                        previous
                    }
                    View::Ready(data) => Some(data),
                };
                if let Some(data) = data {
                    self.show_data(ui, data);
                }
            });
    }

    fn home_timetable(&self, ui: &mut egui::Ui) {
        let today = today();
        ui.heading("Orarul de azi");
        if let Ok(week) = CalendarRange::school_week(today) {
            let schedule = self.agenda.data(&PortalQuery::Timetable(week));
            match schedule {
                View::Ready(PortalData::Timetable(data)) => show_lessons(ui, data, today),
                View::Loading { .. } => {
                    ui.spinner();
                }
                View::Unavailable {
                    previous: Some(PortalData::Timetable(data)),
                    ..
                } => {
                    ui.label("Orar verificat anterior.");
                    show_lessons(ui, data, today);
                }
                _ => {
                    ui.label("Orarul este indisponibil.");
                }
            }
        }
        ui.add_space(12.0);
    }

    fn show_data(&self, ui: &mut egui::Ui, data: &PortalData) {
        match data {
            PortalData::Overview(data) => match self.section {
                Section::Profile => {
                    for (name, value) in [
                        ("Elev", &data.profile.name),
                        ("Clasă", &data.profile.class_name),
                        ("Instituție", &data.profile.school_name),
                        ("Diriginte", &data.profile.class_master),
                    ] {
                        if let Some(value) = value {
                            ui.label(format!("{name}: {value}"));
                        }
                    }
                }
                Section::Attendance => {
                    let report = data.attendance.for_period(self.period);
                    if let Some(totals) = report.reported() {
                        ui.label(format!("Total raportat: {}", totals.total));
                    }
                    if report.coverage() != open_sime_native::attendance::Coverage::Complete {
                        ui.label("Detaliile absențelor sunt incomplete sau indisponibile.");
                    }
                    for row in report.records() {
                        use open_sime_native::attendance::Status;
                        let status = match row.status {
                            Status::Excused => "Motivată",
                            Status::Unexcused => "Nemotivată",
                            Status::Unknown => "Statut necunoscut",
                        };
                        ui.label(format!("{} · {} · {status}", row.date, row.subject));
                    }
                }
                Section::Homework => show_homework(ui, data.homework.as_deref()),
                _ => {
                    if let Some(name) = &data.profile.name {
                        ui.heading(name);
                    }
                    ui.add_space(12.0);
                    ui.heading("Note recente");
                    if let Some(grades) = &data.recent_grades {
                        for grade in grades {
                            ui.label(format!("{} · {}", grade.subject, grade.mark.label));
                        }
                    } else {
                        ui.label("Notele recente sunt indisponibile.");
                    }
                    ui.add_space(12.0);
                    ui.heading("Teme");
                    show_homework(ui, data.homework.as_deref());
                }
            },
            PortalData::Timetable(data) => show_lessons(ui, data, self.day),
            PortalData::Grades(book) => {
                for (heading, period, result) in [
                    ("Semestrul I", Period::First, &book.first),
                    ("Semestrul II", Period::Second, &book.second),
                ] {
                    ui.heading(heading);
                    if let Ok(subjects) = result {
                        for subject in subjects {
                            egui::CollapsingHeader::new(&subject.label)
                                .id_salt(heading)
                                .show(ui, |ui| {
                                    let marks: Vec<_> = subject
                                        .marks
                                        .iter()
                                        .map(|mark| Mark {
                                            id: &mark.id,
                                            subject: &subject.label,
                                            grade: mark.value,
                                            period: mark.period,
                                            thesis: mark.thesis,
                                        })
                                        .collect();
                                    let provisional = grades::estimate(
                                        &subject.label,
                                        subject.scale,
                                        period,
                                        &marks,
                                    );
                                    if let Some(Estimate::Numeric {
                                        hundredths,
                                        eligible,
                                    }) = provisional
                                    {
                                        ui.label(format!(
                                            "Media provizorie: {},{:02} · {} note eligibile",
                                            hundredths / 100,
                                            hundredths % 100,
                                            eligible
                                        ));
                                    }
                                    if let Some(teacher) = &subject.teacher {
                                        ui.label(teacher);
                                    }
                                    for mark in &subject.marks {
                                        ui.horizontal(|ui| {
                                            ui.strong(&mark.label);
                                            if let Some(date) = mark.date {
                                                ui.label(date.to_string());
                                            }
                                            if mark.thesis {
                                                ui.label("Teză");
                                            }
                                            if let Some(detail) = &mark.assessment {
                                                ui.label(detail);
                                            }
                                        });
                                    }
                                    if subject.marks.is_empty() {
                                        ui.label("Nu sunt note afișate pentru această disciplină.");
                                    }
                                });
                        }
                    } else {
                        ui.label("Raportul pentru acest semestru este indisponibil.");
                    }
                    ui.add_space(16.0);
                }
            }
        }
    }
}

fn show_lessons(ui: &mut egui::Ui, data: &open_sime_native::timetable::Timetable, day: LocalDate) {
    match data.day(day) {
        Some([]) => {
            ui.label("Nicio oră în orar.");
        }
        Some(lessons) => {
            for lesson in lessons {
                ui.heading(&lesson.subject);
                let format_time = |minutes: u16| format!("{:02}:{:02}", minutes / 60, minutes % 60);
                ui.label(format!(
                    "{} – {}",
                    format_time(lesson.start_minute),
                    format_time(lesson.end_minute)
                ));
                if let Some(teacher) = &lesson.teacher {
                    ui.label(teacher);
                }
                if let Some(room) = &lesson.room {
                    ui.label(format!("Sala {room}"));
                }
                ui.separator();
            }
        }
        None => {
            ui.label("Orarul pentru această zi este indisponibil.");
        }
    }
}

fn show_homework(ui: &mut egui::Ui, rows: Option<&[open_sime_native::subject::Homework]>) {
    match rows {
        Some([]) => {
            ui.label("Nicio temă.");
        }
        Some(rows) => {
            for task in rows {
                ui.strong(&task.subject);
                ui.label(&task.description);
                if let Some(day) = task.due {
                    ui.label(day.to_string());
                }
                ui.separator();
            }
        }
        None => {
            ui.label("Temele sunt indisponibile.");
        }
    }
}

impl eframe::App for Desktop {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.agenda.poll();
        let signed_in = self.agenda.account_state() == AccountState::SignedIn;
        if signed_in {
            self.navigation(ctx);
        }
        let p = Palette::current(ctx);
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(p.surface)
                    .inner_margin(if signed_in {
                        egui::Margin::symmetric(24, 12)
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
        self.settings(ctx);
    }
}

// School dates use Europe/Chisinau rather than the machine's current timezone.
// Modern Moldova uses the European summer-time change at 01:00 UTC.
fn today() -> LocalDate {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    school_date(now)
}

fn school_date(seconds: u64) -> LocalDate {
    let utc = unix_day(seconds / 86400);
    let year = utc[..4].parse::<u64>().unwrap_or(1970);
    let last_sunday = |month: u8| {
        let end = format!("{year:04}-{month:02}-31")
            .parse::<LocalDate>()
            .expect("month with 31 days");
        let week = CalendarRange::school_week(end).expect("supported year");
        if end == week.bounds().1 {
            end.to_string()
        } else {
            week.bounds()
                .1
                .shift_days(-7)
                .expect("valid date")
                .to_string()
        }
    };
    let start = last_sunday(3);
    let end = last_sunday(10);
    let hour = (seconds % 86400) / 3600;
    let summer =
        (utc > start || (utc == start && hour >= 1)) && (utc < end || (utc == end && hour < 1));
    unix_day((seconds + if summer { 10800 } else { 7200 }) / 86400)
        .parse()
        .expect("supported date")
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
    eframe::run_native(
        "Open SIME Native",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([1000.0, 720.0])
                .with_min_inner_size([380.0, 540.0]),
            ..Default::default()
        },
        Box::new(|cc| {
            appearance::apply(&cc.egui_ctx);
            Ok(Box::new(Desktop::new()))
        }),
    )
}
