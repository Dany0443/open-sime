use open_sime_desktop::portal::{
    SessionError,
    apex::{AjaxKind, DashboardFields},
};
use open_sime_desktop::timetable::CalendarRange;

fn dashboard<'a>(owner: &'a str, raw_id: &'a str, checksum: &'a str) -> DashboardFields<'a> {
    DashboardFields {
        owner,
        raw_id,
        checksum,
        salt: "synthetic-salt",
        protected: "synthetic-protected",
        flow: "104",
        step: "1",
    }
}

#[test]
fn request_uses_raw_dashboard_id_and_its_own_checksum() {
    for (owner, raw, checksum) in [
        ("student-a", "ID_A", "synthetic-cs-a"),
        ("student-b", "ID_B", "synthetic-cs-b"),
    ] {
        let request = dashboard(owner, raw, checksum)
            .ajax(owner, "999999", "SYNTHETIC_REPORT", AjaxKind::Report)
            .unwrap();
        assert_eq!(
            request.endpoint().as_str(),
            "https://agenda.sime.md/ords/wwv_flow.ajax?p_context=main/main-page/999999"
        );
        assert_eq!(request.field("p_flow_id"), Some("104"));
        assert_eq!(request.field("p_flow_step_id"), Some("1"));
        assert_eq!(request.field("p_instance"), Some("999999"));
        assert_eq!(request.field("p_request"), Some("PLUGIN=SYNTHETIC_REPORT"));
        assert_eq!(request.field("p_json"), Some(format!(
            r#"{{"salt":"synthetic-salt","pageItems":{{"itemsToSubmit":[{{"n":"P1_ELEVE_ID","v":"{raw}","ck":"{checksum}"}}],"protected":"synthetic-protected","rowVersion":"","formRegionChecksums":[]}}}}"#
        ).as_str()));
        assert_eq!(request.field("x01"), None);
    }
}

#[test]
fn calendar_requests_use_the_exact_inclusive_local_date_range() {
    let range =
        CalendarRange::new("2026-12-28".parse().unwrap(), "2027-01-03".parse().unwrap()).unwrap();
    let request = dashboard("a", "ID_A", "cs")
        .ajax(
            "a",
            "999999",
            "SYNTHETIC_CALENDAR",
            AjaxKind::Calendar(range),
        )
        .unwrap();
    assert_eq!(request.field("x01"), Some("GET"));
    assert_eq!(request.field("x02"), Some("20261228000000"));
    assert_eq!(request.field("x03"), Some("20270103235959"));
}

#[test]
fn invalid_or_mismatched_dashboard_fields_cannot_build_a_request() {
    assert!(matches!(
        dashboard("a", "ID_A", "cs").ajax("b", "999999", "plugin", AjaxKind::Report),
        Err(SessionError::StudentMismatch)
    ));
    for (session, plugin, checksum) in [
        ("999999", "plugin", ""),
        ("999999", "", "cs"),
        ("1&other=2", "plugin", "cs"),
    ] {
        assert!(matches!(
            dashboard("a", "ID_A", checksum).ajax("a", session, plugin, AjaxKind::Report),
            Err(SessionError::IncompleteDashboard)
        ));
    }
}

#[test]
fn json_string_escaping_keeps_dashboard_values_inside_their_fields() {
    let request = dashboard("a", "ID_A", "a\"b\\c\n\u{0001}ț")
        .ajax("a", "999999", "plugin", AjaxKind::Report)
        .unwrap();
    assert!(
        request
            .field("p_json")
            .unwrap()
            .contains(r#""ck":"a\"b\\c\u000a\u0001ț""#)
    );
}
