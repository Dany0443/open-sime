//! Offline runtime check for the distributed desktop executable.

use std::{
    cell::Cell,
    path::Path,
    rc::Rc,
    time::{Duration, Instant},
};

use eframe::{App, Frame, egui};
use egui::accesskit::{Action, ActionRequest, NodeId, Role as AccessibleRole};
use open_sime_desktop::{
    View,
    attendance::ReportedTotals,
    grades::{Grade, Period, Scale},
    overview::{AttendanceReport, Overview, Profile, RecentGrade},
    portal::{
        Dashboard, PortalTransport, Role, SessionError,
        client::{Gradebook, PortalData, PortalQuery},
        login::{Landing, LoginError, LoginTransport, SignedIn, Student},
    },
    subject::{RecordedMark, Subject},
    timetable::{Lesson, Timetable},
    worker::AgendaTransport,
};

use crate::{
    AccountState, Desktop, DesktopPortal, Locale, Message, Section, settings::Settings, today,
};

const FIRST: &str = "smoke-a";
const SECOND: &str = "smoke-b";
const LOGIN: &str = "synthetic-login";
const PASSWORD: &str = "synthetic-password";

pub struct StartupSmoke {
    desktop: Desktop<FixturePortal>,
    stage: Stage,
    pending: Option<egui::Event>,
    started: Instant,
    failure: Rc<Cell<Option<&'static str>>>,
}

#[derive(Clone, Copy)]
enum Stage {
    Opening,
    SignInScreenshot,
    InvalidForm,
    FilledForm,
    SubmitForm,
    Home,
    Grades,
    Timetable,
    ChildSwitch,
    SecondChildGrades,
    SubjectSheet,
    SignedInScreenshot,
}

#[derive(Clone, Copy, Default)]
struct SmokeControls {
    sign_in: Option<NodeId>,
    grades: Option<NodeId>,
    timetable: Option<NodeId>,
    next_child: Option<NodeId>,
    subject_button: Option<NodeId>,
    subject_sheet_open: bool,
    rendered_section: Option<Section>,
    first_subject: bool,
    second_subject: bool,
}

impl egui::Plugin for SmokeControls {
    fn debug_name(&self) -> &'static str {
        "packaged smoke controls"
    }

    fn output_hook(&mut self, output: &mut egui::FullOutput) {
        *self = Self::default();
        let Some(tree) = &output.platform_output.accesskit_update else {
            return;
        };
        for (id, node) in &tree.nodes {
            let text = node.label().or(node.value());
            self.first_subject |= text == Some(subject(FIRST));
            self.second_subject |= text == Some(subject(SECOND));
            let Some(name) = node.label() else { continue };
            if node.role() == AccessibleRole::Heading
                && node.level() == Some(1)
                && let Some(section) = [Section::Home, Section::Grades, Section::Timetable]
                    .into_iter()
                    .find(|section| section.title(Locale::En) == name)
            {
                self.rendered_section = Some(section);
            }
            if !node.supports_action(Action::Click) {
                continue;
            }
            match node.role() {
                AccessibleRole::Button if name == Locale::En.text(Message::LoginSubmit) => {
                    self.sign_in = Some(*id);
                }
                AccessibleRole::Button if name == Section::Grades.title(Locale::En) => {
                    self.grades = Some(*id);
                }
                AccessibleRole::Button if name == Section::Timetable.title(Locale::En) => {
                    self.timetable = Some(*id);
                }
                AccessibleRole::Button if name == subject(SECOND) => {
                    self.subject_button = Some(*id);
                }
                AccessibleRole::Button if name == Locale::En.text(Message::SubjectClose) => {
                    self.subject_sheet_open = true;
                }
                AccessibleRole::ListBoxOption if name == label(SECOND) => {
                    self.next_child = Some(*id);
                }
                _ => {}
            }
        }
    }
}

impl StartupSmoke {
    pub fn new(ctx: &egui::Context, failure: Rc<Cell<Option<&'static str>>>) -> Self {
        let desktop = Desktop::with_portal(Settings::in_memory(ctx), None);
        Locale::En.apply(ctx);
        ctx.enable_accesskit();
        ctx.add_plugin(SmokeControls::default());
        Self {
            desktop,
            stage: Stage::Opening,
            pending: None,
            started: Instant::now(),
            failure,
        }
    }

    fn advance(&mut self, ctx: &egui::Context, stage: Stage, description: &'static str) {
        self.stage = stage;
        self.failure.set(Some(description));
        ctx.request_repaint();
    }

    fn screenshot(ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
    }

    fn received_screenshot(ctx: &egui::Context) -> Option<bool> {
        ctx.input(|input| {
            input.events.iter().find_map(|event| match event {
                egui::Event::Screenshot { image, .. } => {
                    Some(image.pixels.first().is_some_and(|background| {
                        image.pixels.iter().any(|pixel| pixel != background)
                    }))
                }
                _ => None,
            })
        })
    }

    fn activate(&mut self, target: Option<NodeId>) -> bool {
        let Some(target) = target else { return false };
        self.pending = Some(egui::Event::AccessKitActionRequest(ActionRequest {
            action: Action::Click,
            target,
            data: None,
        }));
        true
    }

    fn timetable_has(&self, child: &str) -> bool {
        let today = today();
        let day = crate::schedule_view::selected_day(self.desktop.timetable_day, today);
        let query = self.desktop.query(today);
        matches!(
            self.desktop.agenda.data(&query),
            View::Ready(PortalData::Timetable(timetable))
                if timetable.day(day).is_some_and(|lessons|
                    lessons.iter().map(|lesson| lesson.subject.as_str()).eq([subject(child)]))
        )
    }

    fn grades_have(&self, child: &str, score: u16) -> bool {
        matches!(
            self.desktop.agenda.data(&PortalQuery::Grades),
            View::Ready(PortalData::Grades(book))
                if matches!(book.first.as_deref(), Ok([row])
                    if row.label == subject(child)
                        && matches!(row.marks.as_slice(), [mark]
                            if matches!(mark.value, Grade::Numeric(value) if value == score)))
        )
    }
}

impl App for StartupSmoke {
    fn raw_input_hook(&mut self, _: &egui::Context, input: &mut egui::RawInput) {
        input
            .events
            .retain(|event| matches!(event, egui::Event::Screenshot { .. }));
        input.events.extend(self.pending.take());
    }

    fn update(&mut self, ctx: &egui::Context, frame: &mut Frame) {
        self.desktop.update(ctx, frame);
        let close = || ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        if self.started.elapsed() >= Duration::from_secs(20) {
            close();
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(100));
        let agenda = &self.desktop.agenda;
        // The accessibility output describes the preceding rendered frame.
        let controls = *ctx.plugin::<SmokeControls>().lock();
        match self.stage {
            Stage::Opening => {
                self.advance(ctx, Stage::SignInScreenshot, "sign-in screenshot");
                Self::screenshot(ctx);
            }
            Stage::SignInScreenshot => match Self::received_screenshot(ctx) {
                Some(true) if self.activate(controls.sign_in) => {
                    self.advance(ctx, Stage::InvalidForm, "empty sign-in validation");
                }
                Some(_) => close(),
                None => {}
            },
            Stage::InvalidForm => {
                if self.desktop.error != Some(Message::AuthMissing)
                    || agenda.account_state() != AccountState::SignedOut
                {
                    close();
                    return;
                }
                self.desktop.parent = true;
                self.desktop.username = LOGIN.into();
                self.desktop.password = PASSWORD.into();
                self.advance(ctx, Stage::FilledForm, "synthetic sign-in form");
            }
            Stage::FilledForm => {
                // Capture the button after the first frame with the filled fields.
                self.advance(ctx, Stage::SubmitForm, "synthetic sign-in form");
            }
            Stage::SubmitForm => {
                if self.activate(controls.sign_in) {
                    self.advance(ctx, Stage::Home, "synthetic sign-in and Home");
                }
            }
            Stage::Home => {
                if self.desktop.section == Section::Home
                    && controls.rendered_section == Some(Section::Home)
                    && agenda.selected_student() == Some(FIRST)
                    && matches!(agenda.data(&PortalQuery::Overview), View::Ready(PortalData::Overview(overview))
                        if overview.profile.name.as_deref() == Some(label(FIRST)))
                    && self.activate(controls.grades)
                {
                    self.advance(ctx, Stage::Grades, "first child's Grades");
                }
            }
            Stage::Grades => {
                if self.desktop.section == Section::Grades
                    && controls.rendered_section == Some(Section::Grades)
                    && self.grades_have(FIRST, 800)
                    && controls.first_subject
                    && self.activate(controls.timetable)
                {
                    self.advance(ctx, Stage::Timetable, "first child's Timetable");
                }
            }
            Stage::Timetable => {
                if self.desktop.section == Section::Timetable
                    && controls.rendered_section == Some(Section::Timetable)
                    && self.timetable_has(FIRST)
                    && controls.first_subject
                    && self.activate(controls.next_child)
                {
                    self.advance(ctx, Stage::ChildSwitch, "second child's Timetable");
                }
            }
            Stage::ChildSwitch => {
                if agenda.selected_student() == Some(SECOND)
                    && controls.rendered_section == Some(Section::Timetable)
                    && self.timetable_has(SECOND)
                    && controls.second_subject
                    && !controls.first_subject
                    && self.activate(controls.grades)
                {
                    self.advance(ctx, Stage::SecondChildGrades, "second child's Grades");
                }
            }
            Stage::SecondChildGrades => {
                if agenda.selected_student() == Some(SECOND)
                    && controls.rendered_section == Some(Section::Grades)
                    && self.grades_have(SECOND, 900)
                    && controls.second_subject
                    && !controls.first_subject
                    && self.activate(controls.subject_button)
                {
                    self.advance(ctx, Stage::SubjectSheet, "second child's subject sheet");
                }
            }
            Stage::SubjectSheet => {
                if controls.subject_sheet_open && self.desktop.subject_details.is_some() {
                    self.advance(ctx, Stage::SignedInScreenshot, "signed-in screenshot");
                    Self::screenshot(ctx);
                }
            }
            Stage::SignedInScreenshot => {
                if let Some(painted) = Self::received_screenshot(ctx) {
                    if painted {
                        self.failure.set(None);
                    }
                    close();
                }
            }
        }
    }
}

struct FixturePortal;

impl DesktopPortal for FixturePortal {
    fn connect() -> Result<Self, LoginError> {
        Ok(Self)
    }

    fn resume(_: &Path) -> Result<SignedIn<Self>, LoginError> {
        Err(LoginError::Unavailable)
    }

    fn save(_: &Path, _: &SignedIn<Self>) -> bool {
        false
    }
}

fn label(child: &str) -> &'static str {
    if child == FIRST {
        "Learner A"
    } else {
        "Learner B"
    }
}

fn subject(child: &str) -> &'static str {
    if child == FIRST {
        "Synthetic Algebra"
    } else {
        "Synthetic Geometry"
    }
}

impl PortalTransport for FixturePortal {
    type Page = String;

    fn dashboard(&mut self, student: &str) -> Result<Dashboard<String>, SessionError> {
        if !matches!(student, FIRST | SECOND) {
            return Err(SessionError::UnauthorizedStudent);
        }
        Ok(Dashboard {
            student: Some(student.into()),
            page: student.into(),
        })
    }
}

impl LoginTransport for FixturePortal {
    type Dialog = ();
    type Form = ();
    type Redirect = ();

    fn public_entry(&mut self, _: Role) -> Result<(), LoginError> {
        Ok(())
    }

    fn login_form(&mut self, _: ()) -> Result<(), LoginError> {
        Ok(())
    }

    fn submit(&mut self, _: (), role: Role, user: &str, password: &str) -> Result<(), LoginError> {
        if matches!(role, Role::Parent) && user == LOGIN && password == PASSWORD {
            Ok(())
        } else {
            Err(LoginError::Rejected)
        }
    }

    fn landing(&mut self, _: ()) -> Result<Landing, LoginError> {
        let student = |id: &str| Student {
            id: id.into(),
            name: Some(label(id).into()),
        };
        Ok(Landing {
            student: Some(student(FIRST)),
            parent_links: vec![student(SECOND)],
        })
    }
}

impl AgendaTransport for FixturePortal {
    type Query = PortalQuery;
    type Data = PortalData;

    fn load(&mut self, child: &String, query: PortalQuery) -> Result<PortalData, SessionError> {
        let mark = RecordedMark {
            id: "synthetic-mark".into(),
            value: Grade::Numeric(if child == FIRST { 800 } else { 900 }),
            label: if child == FIRST { "8" } else { "9" }.into(),
            period: Period::First,
            date: Some(today()),
            thesis: false,
            assessment: None,
        };
        match query {
            PortalQuery::Overview => {
                let empty = ReportedTotals {
                    total: 0,
                    excused: Some(0),
                    unexcused: Some(0),
                };
                Ok(PortalData::Overview(Box::new(Overview {
                    profile: Profile {
                        name: Some(label(child).into()),
                        class_name: None,
                        school_name: None,
                        class_master: None,
                        study_year: None,
                        birth_date: None,
                        enrollment_status: None,
                    },
                    current_period: Period::First,
                    inline_grades: [None, None],
                    recent_grades: Some(vec![RecentGrade {
                        subject: subject(child).into(),
                        mark,
                    }]),
                    homework: Some(vec![]),
                    attendance: AttendanceReport {
                        first: Some(empty),
                        second: Some(empty),
                        rows: Some(vec![]),
                    },
                    has_cached_sections: false,
                })))
            }
            PortalQuery::Grades => Ok(PortalData::Grades(Gradebook::new(
                Ok(vec![Subject {
                    label: subject(child).into(),
                    teacher: None,
                    scale: Scale::Numeric,
                    reported_average: None,
                    marks: vec![mark],
                }]),
                Ok(vec![]),
            ))),
            PortalQuery::Timetable(range) | PortalQuery::TeacherCalendar(range) => {
                let (first, last) = range.bounds();
                let lessons = std::iter::successors(Some(first), |day| day.shift_days(1))
                    .take_while(|day| *day <= last)
                    .map(|day| {
                        Some(Lesson {
                            day,
                            start_minute: 480,
                            end_minute: 525,
                            subject: subject(child).into(),
                            teacher: None,
                            room: None,
                            topic: None,
                        })
                    });
                Timetable::verify(range, lessons)
                    .map(PortalData::Timetable)
                    .map_err(|_| SessionError::IncompleteDashboard)
            }
        }
    }
}
