use open_sime_desktop::grades::{Grade, Qualifier, parse_token};

#[test]
fn decimal_comma_and_decimal_point_produce_exact_hundredths() {
    for (token, expected) in [(" 9,5 ", 950), ("8.25", 825), ("10", 1000), ("7,010", 701)] {
        let grade = parse_token(token).unwrap();
        assert!(matches!(grade.value, Grade::Numeric(score) if score == expected));
        assert_eq!(grade.label, token.trim());
    }
}

#[test]
fn full_word_qualifiers_are_single_records_with_their_original_label() {
    for (token, expected) in [
        ("FOARTE  BINE", Qualifier::VeryGood),
        ("F.B.", Qualifier::VeryGood),
        ("Bine", Qualifier::Good),
        ("Suficient", Qualifier::Sufficient),
        ("Insuficient", Qualifier::Insufficient),
    ] {
        let grade = parse_token(token).unwrap();
        assert!(matches!(grade.value, Grade::Qualitative(value) if value == expected));
        assert_eq!(grade.label, token);
    }
}

#[test]
fn placeholders_are_absent_and_unrecognized_marks_remain_visible() {
    for placeholder in ["", " ", "-", "–", "—"] {
        assert!(parse_token(placeholder).is_none());
    }
    for label in [
        "Competență înaltă",
        "25",
        "0",
        "9,125",
        "9.",
        "1e1",
        "9.2.1",
    ] {
        let grade = parse_token(label).unwrap();
        assert!(matches!(grade.value, Grade::Other));
        assert_eq!(grade.label, label);
    }
}
