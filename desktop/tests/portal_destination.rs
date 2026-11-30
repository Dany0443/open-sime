use open_sime_desktop::portal::destination::PortalUrl;

#[test]
fn verified_apex_form_action_resolves_in_the_ords_directory() {
    let url = PortalUrl::form_action("wwv_flow.accept").unwrap();
    assert_eq!(url.as_str(), "https://agenda.sime.md/ords/wwv_flow.accept");
}

#[test]
fn dashboard_and_navigation_urls_require_the_fixed_https_origin() {
    let path = "/ords/r/agenda/main/main-page?session=999999";
    let safe = PortalUrl::parse(path).unwrap();
    assert_eq!(safe.as_str(), format!("https://agenda.sime.md{path}"));
    assert_eq!(
        PortalUrl::parse(&format!("https://AGENDA.SIME.MD:443{path}"))
            .unwrap()
            .as_str(),
        safe.as_str()
    );

    for untrusted in [
        "//evil.example/ords/x",
        "http://agenda.sime.md/ords/x",
        "https://agenda.sime.md.evil.example/ords/x",
        "https://agenda.sime.md@evil.example/ords/x",
        "https://evil.example@agenda.sime.md/ords/x",
        "https://agenda.sime.md:444/ords/x",
        "https://agenda.sime.md\\@evil.example/ords/x",
        "/ords/x\r\nheader",
        "/ords/x#fragment",
        "/ords/../x",
    ] {
        assert!(PortalUrl::parse(untrusted).is_err(), "{untrusted:?}");
        assert!(PortalUrl::form_action(untrusted).is_err(), "{untrusted:?}");
    }
}
