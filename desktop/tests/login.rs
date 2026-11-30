use std::{cell::RefCell, rc::Rc};

use open_sime_desktop::portal::{
    Dashboard, PortalTransport, Role, SessionError,
    login::{Landing, LoginError, LoginTransport, Student, sign_in},
};

struct SyntheticTransport {
    calls: Rc<RefCell<Vec<&'static str>>>,
    fail: Option<&'static str>,
    owner: Option<&'static str>,
}

impl SyntheticTransport {
    fn step(&self, name: &'static str) -> Result<(), LoginError> {
        self.calls.borrow_mut().push(name);
        if self.fail == Some(name) {
            return Err(LoginError::Rejected);
        }
        Ok(())
    }
}

impl PortalTransport for SyntheticTransport {
    type Page = ();

    fn dashboard(&mut self, student: &str) -> Result<Dashboard<Self::Page>, SessionError> {
        self.calls.borrow_mut().push("student dashboard");
        Ok(Dashboard {
            student: Some(student.to_owned()),
            page: (),
        })
    }
}

impl LoginTransport for SyntheticTransport {
    type Dialog = ();
    type Form = ();
    type Redirect = ();

    fn public_entry(&mut self, _: Role) -> Result<(), LoginError> {
        self.step("public entry")
    }

    fn login_form(&mut self, _: ()) -> Result<(), LoginError> {
        self.step("login form")
    }

    fn submit(&mut self, _: (), _: Role, username: &str, password: &str) -> Result<(), LoginError> {
        assert_eq!(username, "synthetic-user");
        assert_eq!(password, " synthetic-password ");
        self.step("submit")
    }

    fn landing(&mut self, _: ()) -> Result<Landing, LoginError> {
        self.step("landing")?;
        Ok(Landing {
            student: self.owner.map(|id| Student {
                id: id.to_owned(),
                name: None,
            }),
            parent_links: vec![Student {
                id: "student-b".into(),
                name: Some("Synthetic B".into()),
            }],
        })
    }
}

fn transport(
    fail: Option<&'static str>,
    owner: Option<&'static str>,
) -> (SyntheticTransport, Rc<RefCell<Vec<&'static str>>>) {
    let calls = Rc::new(RefCell::new(Vec::new()));
    (
        SyntheticTransport {
            calls: calls.clone(),
            fail,
            owner,
        },
        calls,
    )
}

#[test]
fn verified_parent_login_enables_only_the_returned_students() {
    let (transport, calls) = transport(None, Some("student-a"));
    let mut result = sign_in(
        transport,
        Role::Parent,
        " synthetic-user ",
        " synthetic-password ",
    )
    .unwrap();
    assert_eq!(result.initial_student, "student-a");
    assert_eq!(
        &*calls.borrow(),
        &["public entry", "login form", "submit", "landing"]
    );
    assert!(result.session.read("student-b", |_, _| Ok(())).is_ok());
    assert_eq!(
        result.session.read("student-c", |_, _| Ok(())),
        Err(SessionError::UnauthorizedStudent)
    );
}

#[test]
fn rejected_credentials_do_not_fetch_a_landing_page_or_retry() {
    let (transport, calls) = transport(Some("submit"), None);
    assert!(matches!(
        sign_in(
            transport,
            Role::Parent,
            "synthetic-user",
            " synthetic-password "
        ),
        Err(LoginError::Rejected)
    ));
    assert_eq!(&*calls.borrow(), &["public entry", "login form", "submit"]);
}

#[test]
fn unverified_landing_and_blank_credentials_fail_closed() {
    let (portal, _) = transport(None, None);
    assert!(matches!(
        sign_in(
            portal,
            Role::Parent,
            "synthetic-user",
            " synthetic-password "
        ),
        Err(LoginError::UnverifiedDashboard)
    ));
    let (portal, calls) = transport(None, Some("student-a"));
    assert!(matches!(
        sign_in(portal, Role::Parent, "   ", "password"),
        Err(LoginError::InvalidCredentials)
    ));
    assert!(calls.borrow().is_empty());
}

#[test]
fn student_login_does_not_expose_parent_navigation_entries() {
    let (portal, _) = transport(None, Some("student-a"));
    let mut signed = sign_in(
        portal,
        Role::Student,
        "synthetic-user",
        " synthetic-password ",
    )
    .unwrap();
    assert_eq!(signed.students.len(), 1);
    assert_eq!(signed.students[0].id, "student-a");
    assert_eq!(
        signed.session.read("student-b", |_, _| Ok(())),
        Err(SessionError::UnauthorizedStudent)
    );
}

#[test]
fn login_request_uses_verified_form_fields_and_preserves_password_bytes() {
    use open_sime_desktop::portal::login::LoginFields;
    // Values from the existing sanitized login dialog fixture.
    let fields = LoginFields {
        flow: "104",
        step: "101",
        instance: "999999",
        submission: "111111",
        salt: "222222",
        protected: "PROT_CHECKSUM_SANITIZED",
        reload: Some("S"),
        role_checksum: Some("ITEM_CHECKSUM_SANITIZED"),
        role_name_checksum: Some("ITEM_CHECKSUM_SANITIZED"),
    };
    let form = fields
        .form(Role::Parent, "synthetic-user", " a\"b\\ț ")
        .unwrap();
    let field = |name| {
        form.fields()
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| value.as_str())
            .unwrap()
    };
    assert_eq!(field("p_flow_id"), "104");
    assert_eq!(field("p_flow_step_id"), "101");
    assert_eq!(field("p_instance"), "999999");
    assert_eq!(field("p_page_submission_id"), "111111");
    assert_eq!(field("p_request"), "LOGIN");
    assert_eq!(field("p_reload_on_submit"), "S");
    let payload = field("p_json");
    assert!(payload.contains(r#"{"n":"P101_USER_TYPE","v":"1","ck":"ITEM_CHECKSUM_SANITIZED"}"#));
    assert!(payload.contains(
        r#"{"n":"P101_USER_TYPE_NAME","v":"Autentificare părinte","ck":"ITEM_CHECKSUM_SANITIZED"}"#
    ));
    assert!(payload.contains(r#"{"n":"P101_PASSWORD","v":" a\"b\\ț "}"#));

    let student = LoginFields {
        reload: None,
        role_checksum: None,
        ..fields
    };
    let form = student
        .form(Role::Student, "synthetic-user", "synthetic-password")
        .unwrap();
    assert!(
        form.fields()
            .iter()
            .any(|(name, value)| *name == "p_reload_on_submit" && value == "S")
    );
    assert!(form.fields().iter().any(|(name, value)| *name == "p_json"
        && value.contains(r#"{"n":"P101_USER_TYPE","v":"2","ck":null}"#)));
    assert!(matches!(
        LoginFields {
            salt: "",
            ..student
        }
        .form(Role::Parent, "synthetic-user", "test"),
        Err(LoginError::UnexpectedResponse)
    ));
}
