#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui::{self, Color32, RichText};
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

#[derive(Clone, Copy, PartialEq)]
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
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() * 0.15).max(24.0));
            ui.heading(RichText::new("Open SIME").size(36.0));
            ui.label("Agenda școlară");
            ui.add_space(24.0);
            ui.allocate_ui_with_layout(
                egui::vec2(284.0, 36.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    if ui
                        .add_sized(
                            [135.0, 34.0],
                            egui::Button::selectable(!self.parent, "Elev"),
                        )
                        .clicked()
                    {
                        self.parent = false;
                    }
                    if ui
                        .add_sized(
                            [135.0, 34.0],
                            egui::Button::selectable(self.parent, "Părinte"),
                        )
                        .clicked()
                    {
                        self.parent = true;
                    }
                },
            );
            let busy = self.agenda.account_state() == AccountState::SigningIn;
            let wait = self.agenda.retry_after();
            ui.add_enabled_ui(!busy, |ui| {
                ui.label("Nume de utilizator");
                ui.add_sized(
                    [284.0, 36.0],
                    egui::TextEdit::singleline(&mut self.username)
                        .char_limit(128)
                        .hint_text("Nume de utilizator"),
                );
                ui.label("Parolă");
                let password = ui.add_sized(
                    [284.0, 36.0],
                    egui::TextEdit::singleline(&mut self.password)
                        .password(true)
                        .char_limit(256)
                        .hint_text("Parolă"),
                );
                let ready =
                    !self.username.trim().is_empty() && !self.password.is_empty() && wait.is_zero();
                let submit = ui.add_enabled(
                    ready,
                    egui::Button::new("Autentificare").min_size(egui::vec2(284.0, 38.0)),
                );
                if ready
                    && (submit.clicked()
                        || (password.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))))
                {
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
                AccountState::SignInFailed(
                    open_sime_native::portal::login::LoginError::Rejected,
                ) => Some("Nume de utilizator sau parolă incorectă."),
                AccountState::SignInFailed(_) if wait.is_zero() => {
                    Some("Autentificarea nu a reușit. Încearcă din nou.")
                }
                AccountState::SessionExpired => Some("Sesiunea a expirat. Autentifică-te din nou."),
                _ => None,
            };
            if let Some(error) = self.error.or(state_message) {
                ui.label(error);
            }
        });
    }

    fn signed_in(&mut self, ui: &mut egui::Ui) {
        let mut student = self
            .agenda
            .selected_student()
            .unwrap_or_default()
            .to_owned();
        ui.horizontal_wrapped(|ui| {
            ui.heading("Open SIME");
            if self.agenda.students().len() > 1 {
                let name = self
                    .agenda
                    .students()
                    .iter()
                    .find(|item| item.id == student)
                    .and_then(|item| item.name.as_deref())
                    .unwrap_or("Elev");
                egui::ComboBox::from_id_salt("student")
                    .selected_text(name)
                    .show_ui(ui, |ui| {
                        for (index, entry) in self.agenda.students().iter().enumerate() {
                            let name = entry
                                .name
                                .clone()
                                .unwrap_or_else(|| format!("Elev {}", index + 1));
                            ui.selectable_value(&mut student, entry.id.clone(), name);
                        }
                    });
            }
            if ui.button("Deconectare").clicked() {
                self.agenda.logout();
                self.username.clear();
                self.section = Section::Home;
            }
        });
        if self.agenda.account_state() != AccountState::SignedIn {
            return;
        }
        self.agenda.select_student(&student);
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            for section in Section::ALL {
                ui.selectable_value(&mut self.section, section, section.title());
            }
        });
        ui.add_space(16.0);
        ui.horizontal_wrapped(|ui| {
            ui.heading(self.section.title());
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
        egui::CentralPanel::default().show(ctx, |ui| {
            if self.agenda.account_state() == AccountState::SignedIn {
                self.signed_in(ui);
            } else {
                self.login(ui);
            }
        });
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
            let mut style = (*cc.egui_ctx.style()).clone();
            style.spacing.item_spacing = egui::vec2(10.0, 9.0);
            cc.egui_ctx.set_style(style);
            cc.egui_ctx
                .options_mut(|options| options.theme_preference = egui::ThemePreference::System);
            let mut dark = egui::Visuals::dark();
            dark.selection.bg_fill = Color32::from_rgb(62, 74, 134);
            cc.egui_ctx.set_visuals_of(egui::Theme::Dark, dark);
            Ok(Box::new(Desktop::new()))
        }),
    )
}
