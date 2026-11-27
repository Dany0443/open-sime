use open_sime_native::grades::{Estimate, Grade, Mark, Period, Qualifier, Scale, estimate};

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
            hundredths: 834,
            eligible: 3
        })
    );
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
