use open_sime_native::timetable::{CalendarError, CalendarRange, Lesson, LocalDate, Timetable};
use open_sime_native::{LoadError, StudentData, View};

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
