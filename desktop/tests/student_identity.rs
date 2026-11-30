use open_sime_desktop::portal::{SessionError, identity::StudentIdentity};

#[test]
fn verified_landing_and_switches_bind_distinct_navigation_and_page_ids() {
    // The two sanitized dashboard fixtures use these distinct page and nav IDs.
    let mut identity =
        StudentIdentity::from_landing("ID_101", Some("ID_501"), ["ID_501", "ID_601"]).unwrap();
    assert_eq!(identity.canonical(" id_501 "), Some("id_101"));
    assert_eq!(identity.canonical("ID_601"), Some("id_601"));
    assert_eq!(identity.canonical("ID_201"), None);
    assert_eq!(
        identity.verify("id_601", "ID_201", Some("ID_601")),
        Ok("id_601".to_owned())
    );
    assert_eq!(identity.canonical("ID_201"), Some("id_601"));
    assert_eq!(
        identity.verify("id_601", "ID_201", None),
        Ok("id_601".to_owned())
    );
}

#[test]
fn mismatched_page_does_not_rebind_known_or_unknown_students() {
    let mut identity =
        StudentIdentity::from_landing("ID_101", Some("ID_501"), ["ID_501", "ID_601"]).unwrap();
    assert_eq!(
        identity.verify("id_601", "ID_101", Some("ID_601")),
        Err(SessionError::StudentMismatch)
    );
    assert_eq!(
        identity.verify("id_601", "ID_201", Some("ID_501")),
        Err(SessionError::StudentMismatch)
    );
    assert_eq!(
        identity.verify("id_601", "ID_201", None),
        Err(SessionError::StudentMismatch)
    );
    assert_eq!(identity.canonical("ID_201"), None);
    assert_eq!(identity.canonical("ID_101"), Some("id_101"));
}

#[test]
fn missing_landing_owner_or_unregistered_switches_fail_closed() {
    assert!(matches!(
        StudentIdentity::from_landing("", Some("ID_501"), ["ID_501"]),
        Err(SessionError::IncompleteDashboard)
    ));
    let mut identity = StudentIdentity::from_landing("ID_101", None, []).unwrap();
    assert_eq!(
        identity.verify("id_601", "ID_601", Some("ID_601")),
        Err(SessionError::UnauthorizedStudent)
    );
    assert_eq!(
        identity.verify("id_101", "", None),
        Err(SessionError::IncompleteDashboard)
    );
}

#[test]
fn a_current_marker_cannot_override_a_previously_verified_dashboard_id() {
    let mut identity =
        StudentIdentity::from_landing("ID_101", Some("ID_501"), ["ID_501", "ID_601"]).unwrap();
    assert!(identity.verify("id_601", "ID_201", Some("ID_601")).is_ok());
    assert_eq!(
        identity.verify("id_601", "ID_301", Some("ID_601")),
        Err(SessionError::StudentMismatch)
    );
    assert_eq!(identity.canonical("ID_301"), None);
}
