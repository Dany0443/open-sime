use open_sime_desktop::timetable::{CalendarError, CalendarRange, Lesson, LocalDate, Timetable};
use open_sime_desktop::{LoadError, StudentData, View};

fn date(value: &str) -> LocalDate {
    value.parse().unwrap()
}

fn range() -> CalendarRange {
    CalendarRange::new(date("2026-11-23"), date("2026-11-29")).unwrap()
}

fn lesson(day: &str, start: u16, end: u16) -> Lesson {
    Lesson {
        day: date(day),
        start_minute: start,
        end_minute: end,
        subject: "Synthetic mathematics".into(),
        teacher: None,
        room: None,
        topic: None,
    }
}

#[test]
fn a_successful_empty_response_confirms_only_dates_inside_the_range() {
    let timetable = Timetable::verify(range(), []).unwrap();
    assert!(matches!(timetable.day(date("2026-11-24")), Some([])));
    assert!(timetable.day(date("2026-11-30")).is_none());
}

#[test]
fn one_unrecognized_row_or_invalid_entry_prevents_a_verified_timetable() {
    for row in [
        None,
        Some(lesson("2026-11-30", 480, 530)),
        Some(lesson("2026-11-24", 530, 480)),
        Some(lesson("2026-11-24", 1439, 1441)),
        Some(Lesson {
            subject: " ".into(),
            ..lesson("2026-11-24", 480, 530)
        }),
    ] {
        assert!(matches!(
            Timetable::verify(range(), [Some(lesson("2026-11-24", 530, 560)), row]),
            Err(CalendarError::Incomplete)
        ));
    }
}

#[test]
fn refresh_failure_preserves_verified_lessons_for_the_same_student() {
    let mut state = StudentData::default();
    state.select("student-a");
    let request = state.begin().unwrap();
    let first = Timetable::verify(
        range(),
        [
            Some(lesson("2026-11-24", 530, 560)),
            Some(lesson("2026-11-24", 480, 520)),
        ],
    )
    .unwrap();
    assert!(state.finish(request, "student-a", Ok(first)));
    let refresh = state.begin().unwrap();
    assert!(state.finish(refresh, "student-a", Err(LoadError::Incomplete)));
    let View::Unavailable {
        previous: Some(cached),
        ..
    } = state.view()
    else {
        panic!("verified timetable must survive a partial response");
    };
    let lessons = cached.day(date("2026-11-24")).unwrap();
    assert_eq!(
        lessons
            .iter()
            .map(|lesson| lesson.start_minute)
            .collect::<Vec<_>>(),
        [480, 530]
    );
    assert!(cached.day(date("2026-11-30")).is_none());
}

#[test]
fn local_dates_respect_leap_years_and_rollover() {
    for invalid in [
        "1900-02-29",
        "2026-11-31",
        "2026-1-01",
        "0000-01-01",
        "2026-01-01T12:00",
    ] {
        assert_eq!(
            invalid.parse::<LocalDate>(),
            Err(CalendarError::InvalidDate)
        );
    }
    assert!(date("2000-02-29") < date("2000-03-01"));
    assert!(date("2026-12-31") < date("2027-01-01"));
    assert_eq!(
        CalendarRange::new(date("2027-01-01"), date("2026-12-31")),
        Err(CalendarError::InvalidRange)
    );
}

#[test]
fn school_week_contains_monday_through_sunday_across_the_new_year() {
    let monday = date("2026-12-28");
    let sunday = date("2027-01-03");
    for selected in [monday, date("2026-12-31"), date("2027-01-01"), sunday] {
        let week = CalendarRange::school_week(selected).unwrap();
        assert_eq!(week.bounds(), (monday, sunday));
    }
    assert_eq!(
        CalendarRange::school_week(sunday.shift_days(1).unwrap())
            .unwrap()
            .bounds(),
        (date("2027-01-04"), date("2027-01-10"))
    );
}

#[test]
fn shifting_dates_uses_gregorian_boundaries_and_never_wraps_the_year() {
    assert_eq!(date("2024-02-28").shift_days(2), Some(date("2024-03-01")));
    assert_eq!(date("2024-03-01").shift_days(-1), Some(date("2024-02-29")));
    assert_eq!(date("2100-03-01").shift_days(-1), Some(date("2100-02-28")));
    assert_eq!(date("0001-01-01").shift_days(-1), None);
    assert_eq!(date("9999-12-31").shift_days(1), None);
    assert_eq!(date("2027-01-03").to_string(), "2027-01-03");
}

#[test]
fn changing_the_calendar_week_keeps_ranges_distinct() {
    use std::collections::HashMap;
    let one = CalendarRange::school_week(date("2026-11-29")).unwrap();
    let two = CalendarRange::school_week(date("2026-11-30")).unwrap();
    let first_week = Timetable::verify(one, []).unwrap();
    let verified = HashMap::from([(one, first_week)]);
    assert!(verified.contains_key(&one));
    assert!(!verified.contains_key(&two));
}
