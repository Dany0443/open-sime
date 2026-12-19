use open_sime_desktop::grades::{Estimate, Grade, Mark, Period, Qualifier, Scale, estimate};

fn mark(id: &str, grade: Grade, period: Period, thesis: bool) -> Mark<'_> {
    Mark {
        id,
        subject: "Synthetic mathematics",
        grade,
        period,
        thesis,
    }
}

#[test]
fn provisional_numeric_estimate_uses_current_semester_and_truncates() {
    let marks = [
        mark("a", Grade::Numeric(701), Period::First, false),
        mark("b", Grade::Numeric(802), Period::First, false),
        mark("c", Grade::Numeric(1000), Period::First, false),
        mark("d", Grade::Numeric(1000), Period::First, true),
        mark("e", Grade::Numeric(1000), Period::Second, false),
        mark("f", Grade::Numeric(99), Period::First, false),
    ];
    assert_eq!(
        estimate(
            "Synthetic mathematics",
            Scale::Numeric,
            Period::First,
            &marks
        ),
        Some(Estimate::Numeric {
            hundredths: 917,
            eligible: 4
        })
    );
}

#[test]
fn provisional_thesis_can_lower_the_mean_and_needs_one_unambiguous_grade() {
    let regular = mark("a", Grade::Numeric(900), Period::First, false);
    let thesis = mark("t", Grade::Numeric(400), Period::First, true);
    let other = mark("u", Grade::Numeric(1000), Period::Second, true);
    let first =
        |marks: &[Mark<'_>]| estimate(regular.subject, Scale::Numeric, Period::First, marks);
    assert_eq!(
        first(&[regular, thesis, other]),
        Some(Estimate::Numeric {
            hundredths: 650,
            eligible: 2
        })
    );
    assert_eq!(first(&[thesis]), None);
    assert_eq!(first(&[regular, thesis, Mark { id: "t2", ..thesis }]), None);
}

#[test]
fn unidentified_periods_duplicate_ids_and_wrong_subjects_suppress_estimates() {
    let good = mark("a", Grade::Numeric(900), Period::First, false);
    for ambiguous in [
        mark("b", Grade::Numeric(700), Period::Unknown, false),
        good,
        Mark {
            subject: "Unrelated subject",
            ..mark("b", Grade::Numeric(700), Period::First, false)
        },
    ] {
        assert_eq!(
            estimate(
                "Synthetic mathematics",
                Scale::Numeric,
                Period::First,
                &[good, ambiguous]
            ),
            None
        );
    }
}

#[test]
fn qualifier_estimates_round_midpoints_up_and_reject_mixed_scales() {
    let good = mark(
        "a",
        Grade::Qualitative(Qualifier::Good),
        Period::First,
        false,
    );
    let very_good = mark(
        "b",
        Grade::Qualitative(Qualifier::VeryGood),
        Period::First,
        false,
    );
    assert_eq!(
        estimate(
            "Synthetic mathematics",
            Scale::Qualitative,
            Period::First,
            &[good, very_good]
        ),
        Some(Estimate::Qualitative(Qualifier::VeryGood))
    );
    assert_eq!(
        estimate(
            "Synthetic mathematics",
            Scale::Qualitative,
            Period::First,
            &[good, mark("b", Grade::Numeric(900), Period::First, false)]
        ),
        None
    );
}

#[test]
fn descriptors_cannot_produce_a_provisional_average() {
    let marks = [mark("a", Grade::Numeric(700), Period::First, false)];
    assert_eq!(
        estimate(
            "Synthetic mathematics",
            Scale::Descriptor,
            Period::First,
            &marks
        ),
        None
    );
}

#[test]
fn semester_average_requires_verified_rules_and_complete_numeric_marks() {
    use open_sime_desktop::grades::{VerifiedRules, semester_average};
    let subject = "Synthetic mathematics";
    let marks = [
        mark("a", Grade::Numeric(701), Period::First, false),
        mark("b", Grade::Numeric(800), Period::First, false),
    ];
    assert_eq!(semester_average(subject, Period::First, &marks, None), None);
    let rules = Some(VerifiedRules::Regular);
    assert_eq!(
        semester_average(subject, Period::First, &marks, rules),
        Some(750)
    );
    assert_eq!(
        semester_average(subject, Period::First, &marks[..1], rules),
        None
    );
    let duplicate = [marks[0], marks[0]];
    assert_eq!(
        semester_average(subject, Period::First, &duplicate, rules),
        None
    );
}

#[test]
fn lyceum_thesis_is_weighted_only_when_passing_and_present_exactly_once() {
    use open_sime_desktop::grades::{VerifiedRules, semester_average};
    let rules = Some(VerifiedRules::LyceumThesis);
    let subject = "Synthetic mathematics";
    let regular = [
        mark("a", Grade::Numeric(701), Period::First, false),
        mark("b", Grade::Numeric(800), Period::First, false),
    ];
    let thesis = mark("c", Grade::Numeric(900), Period::First, true);
    assert_eq!(
        semester_average(subject, Period::First, &regular, rules),
        None
    );
    assert_eq!(
        semester_average(
            subject,
            Period::First,
            &[regular[0], regular[1], thesis],
            rules
        ),
        Some(825)
    );
    for extra in [
        Mark { id: "d", ..thesis },
        mark("d", Grade::Numeric(800), Period::Unknown, false),
    ] {
        assert_eq!(
            semester_average(
                subject,
                Period::First,
                &[regular[0], regular[1], thesis, extra],
                rules
            ),
            None
        );
    }
    assert_eq!(
        semester_average(
            subject,
            Period::First,
            &[
                regular[0],
                regular[1],
                Mark {
                    grade: Grade::Numeric(499),
                    ..thesis
                }
            ],
            rules
        ),
        None
    );
}

#[test]
fn annual_average_requires_two_verified_semesters() {
    use open_sime_desktop::grades::{VerifiedRules, annual_average};
    let subject = "Synthetic mathematics";
    let marks = [
        mark("a", Grade::Numeric(701), Period::First, false),
        mark("b", Grade::Numeric(800), Period::First, false),
        mark("c", Grade::Numeric(900), Period::Second, false),
        mark("d", Grade::Numeric(901), Period::Second, false),
    ];
    let rules = Some(VerifiedRules::Regular);
    assert_eq!(annual_average(subject, &marks, rules, None), None);
    assert_eq!(annual_average(subject, &marks, rules, rules), Some(825));
}
