use open_sime_desktop::{
    portal::{
        apex::AjaxRequest,
        client::{AjaxFields, CalendarDocuments},
    },
    timetable::{CalendarRange, Lesson},
};
use std::{cell::RefCell, collections::VecDeque, rc::Rc};

use open_sime_desktop::portal::{
    Role, SessionError,
    client::{
        HttpError, NavigationLink, ParsedDashboard, PortalClient, PortalDocuments, PortalHttp,
        Response,
    },
    destination::PortalUrl,
    login::{LoginError, LoginFields, LoginForm, Student, sign_in},
};

const PUBLIC: &str = "/ords/r/agenda/main/public";
const DIALOG: &str = "/ords/r/agenda/main/login_desktop?p101_user_type=1&cs=CHECKSUM_SANITIZED_P1";
const ACCEPT: &str = "/ords/wwv_flow.accept";
const LANDING: &str = "/ords/r/agenda/main/main-page?session=999999";
const SWITCH_A: &str = "/ords/f?p=AGENDA:1:999999::NO::P1_ELEVE_ID:ID_501&cs=CHECKSUM_SANITIZED";
const SWITCH_B: &str = "/ords/f?p=AGENDA:1:999999::NO::P1_ELEVE_ID:ID_601&cs=CHECKSUM_SANITIZED";
const SWITCH_A_FRESH: &str =
    "/ords/f?p=AGENDA:1:999999::NO::P1_ELEVE_ID:ID_501&cs=CHECKSUM_REFRESHED";
const SWITCH_B_FRESH: &str =
    "/ords/f?p=AGENDA:1:999999::NO::P1_ELEVE_ID:ID_601&cs=CHECKSUM_REFRESHED";

type ExpectedRequest = (&'static str, &'static str, &'static str);

struct Script {
    expected: Rc<RefCell<VecDeque<ExpectedRequest>>>,
}

impl Script {
    fn respond(&self, method: &str, url: &PortalUrl) -> Result<Response, HttpError> {
        let (expected_method, path, body) = self
            .expected
            .borrow_mut()
            .pop_front()
            .expect("unexpected request");
        assert_eq!(expected_method, method);
        assert_eq!(url.as_str(), format!("https://agenda.sime.md{path}"));
        Ok(Response {
            destination: PortalUrl::parse(url.as_str()).unwrap(),
            body: body.into(),
        })
    }
}

impl PortalHttp for Script {
    fn get(&mut self, url: &PortalUrl) -> Result<Response, HttpError> {
        self.respond("GET", url)
    }

    fn post_login(
        &mut self,
        url: &PortalUrl,
        referer: &PortalUrl,
        form: &LoginForm,
    ) -> Result<Response, HttpError> {
        assert!(referer.as_str().ends_with(DIALOG));
        assert!(
            form.fields()
                .iter()
                .any(|(key, value)| *key == "p_json" && value.contains("synthetic-user"))
        );
        self.respond("POST", url)
    }
    fn post_ajax(
        &mut self,
        request: &AjaxRequest,
        referer: &PortalUrl,
    ) -> Result<Response, HttpError> {
        let payload = request.field("p_json").unwrap();
        if request.field("x01").is_none() {
            assert!(referer.as_str().ends_with(LANDING));
            assert_eq!(
                request.field("p_request"),
                Some("PLUGIN=SYNTHETIC_REPORT_2")
            );
            assert!(payload.contains(r#""v":"ID_101","ck":"synthetic-checksum-a""#));
            return self.respond("POST", request.endpoint());
        }
        assert_eq!(request.field("x01"), Some("GET"));
        assert_eq!(request.field("x02"), Some("20261123000000"));
        assert_eq!(request.field("x03"), Some("20261129235959"));
        if referer.as_str().ends_with(LANDING) {
            assert_eq!(
                request.field("p_request"),
                Some("PLUGIN=SYNTHETIC_CALENDAR_A")
            );
            assert!(payload.contains(r#""v":"ID_101","ck":"synthetic-checksum-a""#));
        } else {
            assert!(referer.as_str().ends_with(SWITCH_B));
            assert_eq!(
                request.field("p_request"),
                Some("PLUGIN=SYNTHETIC_CALENDAR_B")
            );
            assert!(payload.contains(r#""v":"ID_201","ck":"synthetic-checksum-b""#));
        }
        self.respond("POST", request.endpoint())
    }
}

struct Documents {
    action: &'static str,
}

impl PortalDocuments for Documents {
    fn dialog_link(&self, body: &str, _: Role) -> Result<String, LoginError> {
        assert_eq!(body, "public");
        Ok(DIALOG.into())
    }

    fn login_form(
        &self,
        body: &str,
        role: Role,
        username: &str,
        password: &str,
    ) -> Result<(String, LoginForm), LoginError> {
        assert_eq!(body, "form");
        let fields = LoginFields {
            flow: "104",
            step: "101",
            instance: "999999",
            submission: "111111",
            salt: "222222",
            protected: "PROT_CHECKSUM_SANITIZED",
            reload: None,
            role_checksum: None,
            role_name_checksum: None,
        };
        Ok((self.action.into(), fields.form(role, username, password)?))
    }

    fn redirect_field(&self, body: &str) -> Result<String, LoginError> {
        assert_eq!(body, "login accepted");
        Ok(r#"javascript:apex.navigation.redirect(atob("L29yZHMvci9hZ2VuZGEvbWFpbi9tYWluLXBhZ2U/c2Vzc2lvbj05OTk5OTk="));"#.into())
    }

    fn dashboard(&self, body: &str) -> Result<ParsedDashboard, SessionError> {
        let (raw, current) = match body {
            "a" | "a with inline semester two" | "a with replaced links" => ("ID_101", "ID_501"),
            "b" | "b with replaced links" => ("ID_201", "ID_601"),
            "only student" => {
                return Ok(ParsedDashboard {
                    student: Student {
                        id: "ID_101".into(),
                        name: None,
                    },
                    current_navigation: None,
                    navigation: vec![],
                });
            }
            _ => return Err(SessionError::IncompleteDashboard),
        };
        let (link_a, link_b) = if body.ends_with("with replaced links") {
            (SWITCH_A_FRESH, SWITCH_B_FRESH)
        } else {
            (SWITCH_A, SWITCH_B)
        };
        Ok(ParsedDashboard {
            student: Student {
                id: raw.into(),
                name: None,
            },
            current_navigation: Some(current.into()),
            navigation: [("ID_501", link_a), ("ID_601", link_b)]
                .into_iter()
                .map(|(id, href)| NavigationLink {
                    student: Student {
                        id: id.into(),
                        name: None,
                    },
                    href: href.into(),
                })
                .collect(),
        })
    }
}

#[test]
fn direct_client_reuses_landing_then_refreshes_verified_student_links() {
    let expected = Rc::new(RefCell::new(VecDeque::from([
        ("GET", PUBLIC, "public"),
        ("GET", DIALOG, "form"),
        ("POST", ACCEPT, "login accepted"),
        ("GET", LANDING, "a"),
        ("GET", SWITCH_B, "a with replaced links"),
        ("GET", SWITCH_B, "b with replaced links"),
        ("GET", SWITCH_B_FRESH, "b with replaced links"),
        ("GET", SWITCH_A_FRESH, "a"),
    ])));
    let portal = PortalClient::new(
        Script {
            expected: expected.clone(),
        },
        Documents {
            action: "wwv_flow.accept",
        },
    );
    let mut signed = sign_in(portal, Role::Parent, "synthetic-user", "test-password").unwrap();
    assert_eq!(signed.initial_student, "id_101");
    assert_eq!(signed.students[1].id, "id_601");

    let mut read = |student: &str| {
        signed
            .session
            .read(student, |_, page| Ok(page.raw_student.clone()))
    };
    assert_eq!(read("id_101"), Ok("ID_101".into()));
    assert_eq!(read("id_601"), Err(SessionError::StudentMismatch));
    assert_eq!(read("id_601"), Ok("ID_201".into()));
    assert_eq!(read("id_601"), Ok("ID_201".into()));
    assert_eq!(read("id_101"), Ok("ID_101".into()));
    assert!(expected.borrow().is_empty());
}

#[test]
fn a_single_student_without_a_link_can_recover_through_the_landing_page() {
    let expected = Rc::new(RefCell::new(VecDeque::from([
        ("GET", PUBLIC, "public"),
        ("GET", DIALOG, "form"),
        ("POST", ACCEPT, "login accepted"),
        ("GET", LANDING, "only student"),
        ("GET", LANDING, "not a dashboard"),
        ("GET", LANDING, "only student"),
    ])));
    let portal = PortalClient::new(
        Script {
            expected: expected.clone(),
        },
        Documents {
            action: "wwv_flow.accept",
        },
    );
    let mut signed = sign_in(portal, Role::Parent, "synthetic-user", "test-password").unwrap();
    assert_eq!(signed.students.len(), 1);
    let mut read = |student| {
        signed
            .session
            .read(student, |_, page| Ok(page.raw_student.clone()))
    };
    assert_eq!(read("id_101"), Ok("ID_101".into()));
    assert_eq!(read("id_101"), Err(SessionError::IncompleteDashboard));
    assert_eq!(
        read("unlisted-student"),
        Err(SessionError::UnauthorizedStudent)
    );
    assert_eq!(read("id_101"), Ok("ID_101".into()));
    assert!(expected.borrow().is_empty());
}

#[test]
fn untrusted_form_action_cannot_receive_a_credential_submission() {
    let expected = Rc::new(RefCell::new(VecDeque::from([
        ("GET", PUBLIC, "public"),
        ("GET", DIALOG, "form"),
    ])));
    let portal = PortalClient::new(
        Script {
            expected: expected.clone(),
        },
        Documents {
            action: "https://evil.example/ords/x",
        },
    );
    assert!(matches!(
        sign_in(portal, Role::Parent, "synthetic-user", "test-password"),
        Err(LoginError::UnexpectedResponse)
    ));
    assert!(expected.borrow().is_empty());
}

impl CalendarDocuments for Documents {
    fn calendar_fields(&self, dashboard: &str) -> Result<AjaxFields, SessionError> {
        let (student, key, plugin) = match dashboard {
            "a" => ("ID_101", "synthetic-checksum-a", "SYNTHETIC_CALENDAR_A"),
            "b" => ("ID_201", "synthetic-checksum-b", "SYNTHETIC_CALENDAR_B"),
            _ => return Err(SessionError::IncompleteDashboard),
        };
        Ok(AjaxFields {
            raw_student: student.into(),
            checksum: key.into(),
            salt: "synthetic-salt".into(),
            protected: "synthetic-protected".into(),
            flow: "104".into(),
            step: "1".into(),
            plugin: plugin.into(),
        })
    }

    fn calendar_rows(&self, body: &str) -> Result<Vec<Option<Lesson>>, SessionError> {
        match body {
            "complete calendar" => Ok(vec![Some(Lesson {
                day: "2026-11-24".parse().unwrap(),
                start_minute: 480,
                end_minute: 525,
                subject: "Synthetic mathematics".into(),
                teacher: None,
                room: None,
                topic: None,
            })]),
            "partial calendar" => Ok(vec![None]),
            "[]" => Ok(vec![]),
            _ => Err(SessionError::IncompleteDashboard),
        }
    }

    fn calendar_absences(
        &self,
        _: &str,
    ) -> Result<Vec<open_sime_desktop::attendance::Absence>, SessionError> {
        Err(SessionError::IncompleteDashboard)
    }
}

#[test]
fn calendar_reads_use_verified_dashboard_fields_and_reject_partial_results() {
    const AJAX: &str = "/ords/wwv_flow.ajax?p_context=main/main-page/999999";
    let expected = Rc::new(RefCell::new(VecDeque::from([
        ("GET", PUBLIC, "public"),
        ("GET", DIALOG, "form"),
        ("POST", ACCEPT, "login accepted"),
        ("GET", LANDING, "a"),
        ("POST", AJAX, "complete calendar"),
        ("GET", SWITCH_B, "b"),
        ("POST", AJAX, "partial calendar"),
    ])));
    let portal = PortalClient::new(
        Script {
            expected: expected.clone(),
        },
        Documents {
            action: "wwv_flow.accept",
        },
    );
    let mut signed = sign_in(portal, Role::Parent, "synthetic-user", "test-password").unwrap();
    let date = "2026-11-24".parse().unwrap();
    let week = CalendarRange::school_week(date).unwrap();
    let first = signed
        .session
        .read("id_101", |portal, page| portal.timetable(page, week))
        .unwrap();
    assert_eq!(first.day(date).unwrap()[0].subject, "Synthetic mathematics");
    assert!(matches!(
        signed
            .session
            .read("id_601", |portal, page| portal.timetable(page, week)),
        Err(SessionError::IncompleteDashboard)
    ));
    assert!(expected.borrow().is_empty());
}

impl open_sime_desktop::portal::client::GradeDocuments for Documents {
    fn semester_sources(
        &self,
        dashboard: &str,
    ) -> [Result<open_sime_desktop::portal::client::ReportSource, SessionError>; 2] {
        use open_sime_desktop::{
            grades::{Period, Scale},
            portal::client::ReportSource,
            subject::Subject,
        };
        [Period::First, Period::Second].map(|period| match (dashboard, period) {
            ("a", Period::First) | ("a with inline semester two", Period::Second) => {
                Ok(ReportSource::Inline(vec![Subject {
                    label: "Synthetic mathematics".into(),
                    teacher: None,
                    scale: Scale::Numeric,
                    reported_average: None,
                    marks: vec![],
                }]))
            }
            ("a", Period::Second) | ("a with inline semester two", Period::First) => {
                let mut fields = self.calendar_fields("a")?;
                fields.plugin = "SYNTHETIC_REPORT_2".into();
                Ok(ReportSource::Ajax(fields))
            }
            _ => Ok(ReportSource::Unavailable),
        })
    }

    fn unassigned_report(&self, _: &str) -> Option<Vec<open_sime_desktop::subject::Subject>> {
        None
    }

    fn report_rows(
        &self,
        body: &str,
        _: open_sime_desktop::grades::Period,
    ) -> Result<Vec<open_sime_desktop::subject::Subject>, SessionError> {
        assert_eq!(body, "unexpected report");
        Err(SessionError::IncompleteDashboard)
    }
}

#[test]
fn an_inline_semester_is_visible_before_and_survives_a_failed_secondary_report() {
    for (dashboard, inline_second) in [("a", false), ("a with inline semester two", true)] {
        check_inline_preview(dashboard, inline_second);
    }
}

fn check_inline_preview(dashboard: &'static str, inline_second: bool) {
    use open_sime_desktop::{
        portal::client::{PortalData, PortalQuery},
        worker::AgendaTransport,
    };
    const AJAX: &str = "/ords/wwv_flow.ajax?p_context=main/main-page/999999";
    let expected = Rc::new(RefCell::new(VecDeque::from([
        ("GET", PUBLIC, "public"),
        ("GET", DIALOG, "form"),
        ("POST", ACCEPT, "login accepted"),
        ("GET", LANDING, dashboard),
        ("POST", AJAX, "unexpected report"),
        ("GET", SWITCH_B, "b"),
    ])));
    let portal = PortalClient::new(
        Script {
            expected: expected.clone(),
        },
        Documents {
            action: "wwv_flow.accept",
        },
    );
    let mut signed = sign_in(portal, Role::Parent, "synthetic-user", "test-password").unwrap();
    let PortalData::Grades(grades) = signed
        .session
        .read("id_101", |portal, page| {
            portal.load_with_preview(page, PortalQuery::Grades, |preview| {
                assert_eq!(expected.borrow().front().unwrap().1, AJAX);
                let PortalData::Grades(preview) = preview else {
                    panic!("expected a gradebook preview");
                };
                check_inline_gradebook(preview, inline_second);
            })
        })
        .unwrap()
    else {
        panic!("expected a gradebook");
    };
    check_inline_gradebook(grades, inline_second);
    assert!(matches!(
        signed.session.read("id_601", |portal, page| portal
            .load(page, PortalQuery::Grades)),
        Err(SessionError::IncompleteDashboard)
    ));
    assert!(expected.borrow().is_empty());
}

fn check_inline_gradebook(book: open_sime_desktop::portal::client::Gradebook, inline_second: bool) {
    let (inline, unavailable) = if inline_second {
        (book.second, book.first)
    } else {
        (book.first, book.second)
    };
    assert_eq!(inline.unwrap()[0].label, "Synthetic mathematics");
    assert!(matches!(
        unavailable,
        Err(SessionError::IncompleteDashboard)
    ));
}

impl open_sime_desktop::portal::client::OverviewDocuments for Documents {
    fn overview(
        &self,
        dashboard: &str,
    ) -> Result<open_sime_desktop::portal::client::ParsedOverview, SessionError> {
        use open_sime_desktop::{
            grades::Period,
            overview::{AttendanceReport, Overview, Profile},
            portal::client::ParsedOverview,
            subject::Homework,
        };
        let (id, class, homework) = match dashboard {
            "a" => (
                "ID_101",
                "10A",
                Some(vec![Homework {
                    subject: "Matematica".into(),
                    description: "Synthetic exercise".into(),
                    due: None,
                }]),
            ),
            "b" => ("ID_201", "7B", None),
            _ => return Err(SessionError::IncompleteDashboard),
        };
        Ok(ParsedOverview {
            raw_student: id.into(),
            data: Overview {
                profile: Profile {
                    name: None,
                    class_name: Some(class.into()),
                    school_name: None,
                    class_master: None,
                    study_year: None,
                    birth_date: None,
                    enrollment_status: None,
                },
                current_period: Period::Unknown,
                inline_grades: [None, None],
                recent_grades: None,
                homework,
                attendance: AttendanceReport {
                    first: None,
                    second: None,
                    rows: None,
                },
                has_cached_sections: false,
            },
        })
    }
}

#[test]
fn overview_reads_the_selected_students_data_without_extra_requests() {
    use open_sime_desktop::{
        attendance::Coverage,
        grades::Period,
        portal::client::{PortalData, PortalQuery},
        worker::AgendaTransport,
    };
    let expected = Rc::new(RefCell::new(VecDeque::from([
        ("GET", PUBLIC, "public"),
        ("GET", DIALOG, "form"),
        ("POST", ACCEPT, "login accepted"),
        ("GET", LANDING, "a"),
        ("GET", SWITCH_B, "b"),
    ])));
    let portal = PortalClient::new(
        Script {
            expected: expected.clone(),
        },
        Documents {
            action: "wwv_flow.accept",
        },
    );
    let mut signed = sign_in(portal, Role::Parent, "synthetic-user", "test-password").unwrap();
    let mut overview = |student: &str| {
        let PortalData::Overview(data) = signed
            .session
            .read(student, |portal, page| {
                portal.load(page, PortalQuery::Overview)
            })
            .unwrap()
        else {
            panic!("expected overview");
        };
        data
    };
    let first = overview("id_101");
    assert_eq!(first.profile.class_name.as_deref(), Some("10A"));
    assert_eq!(first.homework.unwrap()[0].description, "Synthetic exercise");
    let second = overview("id_601");
    assert_eq!(second.profile.class_name.as_deref(), Some("7B"));
    assert!(second.homework.is_none());
    assert_eq!(
        second.attendance.for_period(Period::First).coverage(),
        Coverage::Unavailable
    );
    assert!(expected.borrow().is_empty());
}
