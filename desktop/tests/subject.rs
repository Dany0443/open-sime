use open_sime_desktop::{
    attendance::{Absence, Attendance, ReportedTotals, Status},
    grades::{Estimate, Grade, Period, Scale},
    subject::{Homework, RecordedMark, Subject, SubjectSources},
    timetable::{CalendarRange, Lesson, Timetable},
};

fn subject(label: &str) -> Subject {
    Subject {
        label: label.into(),
        teacher: None,
        scale: Scale::Numeric,
        reported_average: None,
        marks: vec![RecordedMark {
            id: "synthetic-1".into(),
            value: Grade::Numeric(800),
            label: "8".into(),
            date: None,
            period: Period::First,
            thesis: false,
            assessment: None,
        }],
    }
}

#[test]
fn subject_details_require_the_current_student_and_an_exact_unique_label() {
    let subjects = [
        subject("Matematica"),
        subject("Istorie"),
        subject("Istorie"),
    ];
    let sources = SubjectSources {
        student: "a",
        current_period: Period::First,
        subjects: &subjects,
        homework: None,
        timetable: None,
        attendance: None,
    };
    assert!(sources.details("b", "Matematica").is_none());
    assert!(sources.details("a", "matematica").is_none());
    assert!(sources.details("a", "Istorie").is_none());
    let details = sources.details("a", "Matematica").unwrap();
    assert_eq!(
        details.provisional,
        Some(Estimate::Numeric {
            hundredths: 800,
            eligible: 1
        })
    );
    assert_eq!(details.marks(Period::First).count(), 1);
    assert_eq!(details.marks(Period::Unknown).count(), 0);
    assert!(details.homework.is_none());
    assert!(details.lessons.is_none());
    assert!(details.absence_counts.is_none());
}

#[test]
fn verified_sources_keep_known_rows_separate_from_complete_counts() {
    let subjects = [subject("Matematica")];
    let date = "2026-11-24".parse().unwrap();
    let week = CalendarRange::school_week(date).unwrap();
    let calendar = Timetable::verify(
        week,
        [Some(Lesson {
            day: date,
            subject: "Matematica".into(),
            start_minute: 480,
            end_minute: 525,
            teacher: None,
            room: Some("Synthetic room".into()),
            topic: None,
        })],
    )
    .unwrap();
    let tasks = [Homework {
        subject: "matematica".into(),
        description: "Other subject".into(),
        due: Some(date),
    }];
    let absences = [Absence {
        id: "synthetic-absence".into(),
        subject: "Matematica".into(),
        date,
        lesson_number: None,
        lesson_time: None,
        period: Period::First,
        status: Status::Unknown,
    }];
    let first = Attendance::reconcile(
        Period::First,
        Some(ReportedTotals {
            total: 2,
            excused: None,
            unexcused: None,
        }),
        Some(&absences),
    );
    let second = Attendance::reconcile(
        Period::Second,
        Some(ReportedTotals {
            total: 0,
            excused: Some(0),
            unexcused: Some(0),
        }),
        Some(&[]),
    );
    let unknown = Attendance::reconcile(Period::Unknown, None, Some(&absences));
    let sources = SubjectSources {
        student: "a",
        current_period: Period::First,
        subjects: &subjects,
        homework: Some(&tasks),
        timetable: Some(&calendar),
        attendance: Some([&first, &second, &unknown]),
    };
    let details = sources.details("a", "Matematica").unwrap();
    assert!(details.homework.unwrap().is_empty());
    assert_eq!(
        details.lessons.unwrap()[0].room.as_deref(),
        Some("Synthetic room")
    );
    assert_eq!(details.absences.unwrap()[0].status, Status::Unknown);
    assert!(details.absence_counts.is_none());
}

#[test]
fn subject_absence_totals_require_both_semesters_and_identified_periods() {
    let subjects = [subject("Matematica")];
    let totals = Some(ReportedTotals {
        total: 0,
        excused: Some(0),
        unexcused: Some(0),
    });
    let unknown = [Absence {
        id: "synthetic-unassigned".into(),
        subject: "Matematica".into(),
        date: "2026-11-24".parse().unwrap(),
        lesson_number: None,
        lesson_time: None,
        period: Period::Unknown,
        status: Status::Excused,
    }];
    for (rows, confirmed) in [(&[][..], true), (&unknown[..], false)] {
        let first = Attendance::reconcile(Period::First, totals, Some(rows));
        let second = Attendance::reconcile(Period::Second, totals, Some(rows));
        let unassigned = Attendance::reconcile(Period::Unknown, None, Some(rows));
        let sources = SubjectSources {
            student: "a",
            current_period: Period::First,
            subjects: &subjects,
            homework: None,
            timetable: None,
            attendance: Some([&first, &second, &unassigned]),
        };
        let details = sources.details("a", "Matematica").unwrap();
        assert_eq!(details.absence_counts.is_some(), confirmed);
        assert_eq!(details.absences.unwrap().len(), rows.len());
        if let Some(counts) = details.absence_counts {
            assert_eq!((counts.excused, counts.unexcused), (0, 0));
        }
    }
}
