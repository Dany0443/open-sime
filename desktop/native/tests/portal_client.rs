use std::{cell::RefCell, collections::VecDeque, rc::Rc};

use open_sime_native::portal::{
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
            "a" => ("ID_101", "ID_501"),
            "b" => ("ID_201", "ID_601"),
            _ => return Err(SessionError::IncompleteDashboard),
        };
        Ok(ParsedDashboard {
            student: Student {
                id: raw.into(),
                name: None,
            },
            current_navigation: Some(current.into()),
            navigation: [("ID_501", SWITCH_A), ("ID_601", SWITCH_B)]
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
fn direct_client_reuses_landing_then_switches_and_verifies_each_student() {
    let expected = Rc::new(RefCell::new(VecDeque::from([
        ("GET", PUBLIC, "public"),
        ("GET", DIALOG, "form"),
        ("POST", ACCEPT, "login accepted"),
        ("GET", LANDING, "a"),
        ("GET", SWITCH_B, "a"),
        ("GET", SWITCH_B, "b"),
        ("GET", LANDING, "b"),
        ("GET", SWITCH_A, "a"),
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
