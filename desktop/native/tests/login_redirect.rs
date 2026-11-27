use std::time::Duration;

use open_sime_native::portal::login::{LoginError, parse_redirect};

const SUCCESS: &str = include_str!(
    "../../../android/app/src/test/resources/fixtures/portal/login_response_success.json"
);
const REJECTED: &str = include_str!(
    "../../../android/app/src/test/resources/fixtures/portal/login_response_rejected.json"
);
const THROTTLED: &str = include_str!(
    "../../../android/app/src/test/resources/fixtures/portal/login_response_throttled.json"
);
const UNTRUSTED: &str = include_str!(
    "../../../android/app/src/test/resources/fixtures/portal/login_response_untrusted_redirect.json"
);

fn fixture_value(fixture: &str) -> String {
    // These fixture objects have one string field. Production JSON parsing is
    // the HTTP adapter's responsibility.
    let (_, value) = fixture.split_once(r#""redirectURL":"#).unwrap();
    value
        .trim()
        .trim_end_matches('}')
        .trim()
        .trim_matches('"')
        .replace(r#"\""#, "\"")
}

#[test]
fn fixture_redirect_resolves_to_the_portal_without_running_javascript() {
    let target = parse_redirect(&fixture_value(SUCCESS)).unwrap();
    assert_eq!(
        target.endpoint().as_str(),
        "https://agenda.sime.md/ords/r/agenda/main/main-page?session=999999"
    );
    assert_eq!(target.session(), "999999");
}

#[test]
fn fixture_rejection_and_throttling_have_distinct_results() {
    assert!(matches!(
        parse_redirect(&fixture_value(REJECTED)),
        Err(LoginError::Rejected)
    ));
    assert!(
        matches!(parse_redirect(&fixture_value(THROTTLED)), Err(LoginError::RateLimited { retry_after }) if retry_after == Duration::from_secs(120))
    );
}

#[test]
fn untrusted_destination_and_malformed_encoded_values_fail_closed() {
    for value in [
        fixture_value(UNTRUSTED),
        r#"atob("====")"#.into(),
        r#"atob("Lw==")"#.into(),
        r#"atob("L29yZHMv")"#.into(),
        r#"atob("Lw==") atob("Lw==")"#.into(),
    ] {
        assert!(matches!(
            parse_redirect(&value),
            Err(LoginError::UnexpectedResponse)
        ));
    }
}
