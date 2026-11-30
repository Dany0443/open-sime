use open_sime_desktop::portal::{Dashboard, PortalSession, PortalTransport, Role, SessionError};

#[derive(Default)]
struct FakePortal {
    events: Vec<&'static str>,
    owner: Option<&'static str>,
}

impl PortalTransport for FakePortal {
    type Page = &'static str;

    fn dashboard(&mut self, student: &str) -> Result<Dashboard<Self::Page>, SessionError> {
        self.events.push("dashboard");
        Ok(Dashboard {
            student: self
                .owner
                .map(str::to_owned)
                .or_else(|| Some(student.to_owned())),
            page: "synthetic dashboard evidence",
        })
    }
}

#[test]
fn portal_verifies_dashboard_before_dependent_report() {
    let mut session = PortalSession::new(FakePortal::default(), Role::Parent, "a", ["b"]);
    for student in ["a", "b"] {
        session
            .read(student, |transport, page| {
                assert_eq!(*page, "synthetic dashboard evidence");
                assert_eq!(transport.events.last(), Some(&"dashboard"));
                transport.events.push("report");
                Ok(())
            })
            .unwrap();
    }
    assert_eq!(
        session.into_transport().events,
        ["dashboard", "report", "dashboard", "report"]
    );
}

#[test]
fn mismatched_dashboard_prevents_report() {
    let portal = FakePortal {
        owner: Some("a"),
        ..FakePortal::default()
    };
    let mut session = PortalSession::new(portal, Role::Parent, "a", ["b"]);
    assert_eq!(
        session.read("b", |_, _| panic!("unverified report")),
        Err::<(), _>(SessionError::StudentMismatch)
    );
    assert_eq!(session.into_transport().events, ["dashboard"]);
}

#[test]
fn unknown_or_blank_student_is_rejected_without_contacting_portal() {
    let mut session = PortalSession::new(FakePortal::default(), Role::Parent, "a", ["b"]);
    for student in ["", "unknown"] {
        assert_eq!(
            session.read(student, |_, _| panic!("unauthorized report")),
            Err::<(), _>(SessionError::UnauthorizedStudent)
        );
    }
    assert!(session.into_transport().events.is_empty());
}

#[test]
fn student_account_cannot_use_sibling_links() {
    let mut session = PortalSession::new(FakePortal::default(), Role::Student, "a", ["b"]);
    assert_eq!(
        session.read("b", |_, _| panic!("unauthorized report")),
        Err::<(), _>(SessionError::UnauthorizedStudent)
    );
    assert!(session.into_transport().events.is_empty());
}

#[test]
fn unverified_landing_student_cannot_authorize_parent_links() {
    let mut session = PortalSession::new(FakePortal::default(), Role::Parent, "", ["b"]);
    assert_eq!(
        session.read("b", |_, _| panic!("unauthorized report")),
        Err::<(), _>(SessionError::UnauthorizedStudent)
    );
    assert!(session.into_transport().events.is_empty());
}

#[test]
fn missing_dashboard_owner_prevents_dependent_requests() {
    let portal = FakePortal {
        owner: Some(""),
        ..FakePortal::default()
    };
    let mut session = PortalSession::new(portal, Role::Parent, "a", ["b"]);
    assert_eq!(
        session.read("b", |_, _| panic!("unverified report")),
        Err::<(), _>(SessionError::IncompleteDashboard)
    );
    assert_eq!(session.into_transport().events, ["dashboard"]);
}

#[test]
fn expired_sessions_reject_followup_requests_without_retrying() {
    let mut session = PortalSession::new(FakePortal::default(), Role::Parent, "a", ["b"]);
    assert_eq!(
        session.read("a", |_, _| Err(SessionError::Expired)),
        Err::<(), _>(SessionError::Expired)
    );
    assert_eq!(
        session.read("b", |_, _| panic!("expired report")),
        Err::<(), _>(SessionError::Expired)
    );
    assert_eq!(session.into_transport().events, ["dashboard"]);
}
