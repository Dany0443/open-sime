use open_sime_desktop::attendance::{Absence, Attendance, Coverage, ReportedTotals, Status};
use open_sime_desktop::grades::Period;

fn row(id: &str, subject: &str, period: Period, status: Status) -> Absence {
    Absence {
        id: id.into(),
        subject: subject.into(),
        date: "2026-11-24".parse().unwrap(),
        lesson_number: None,
        lesson_time: None,
        period,
        status,
    }
}

#[test]
fn a_missing_report_does_not_confirm_empty_attendance() {
    let missing = Attendance::reconcile(Period::First, None, None);
    assert_eq!(missing.coverage(), Coverage::Unavailable);
    assert_eq!(missing.reported(), None);

    let empty = ReportedTotals {
        total: 0,
        excused: Some(0),
        unexcused: Some(0),
    };
    let verified = Attendance::reconcile(Period::First, Some(empty), Some(&[]));
    assert_eq!(verified.coverage(), Coverage::Complete);
}

#[test]
fn reported_totals_and_partial_records_remain_separate() {
    let rows = [
        row("a", "Matematica", Period::First, Status::Unknown),
        row("b", "Matematica", Period::Second, Status::Excused),
    ];
    let reported = ReportedTotals {
        total: 5,
        excused: Some(1),
        unexcused: Some(3),
    };
    let result = Attendance::reconcile(Period::First, Some(reported), Some(&rows));
    assert_eq!(result.coverage(), Coverage::Partial);
    assert_eq!(result.reported(), Some(reported));
    let subject = result.subject_records("Matematica").collect::<Vec<_>>();
    assert_eq!(subject.len(), 1);
    assert_eq!(subject[0].status, Status::Unknown);
    assert_eq!(result.subject_records("matematica").count(), 0);
}

#[test]
fn contradictory_status_totals_or_duplicate_records_prevent_confirmation() {
    let excused = row("a", "Matematica", Period::First, Status::Excused);
    let wrong = ReportedTotals {
        total: 1,
        excused: Some(0),
        unexcused: Some(1),
    };
    let result = Attendance::reconcile(
        Period::First,
        Some(wrong),
        Some(std::slice::from_ref(&excused)),
    );
    assert_eq!(result.coverage(), Coverage::Conflicting);

    let rows = [excused.clone(), excused];
    let matching = ReportedTotals {
        total: 2,
        excused: Some(2),
        unexcused: Some(0),
    };
    let result = Attendance::reconcile(Period::First, Some(matching), Some(&rows));
    assert_eq!(result.coverage(), Coverage::Conflicting);
}

#[test]
fn known_records_without_a_portal_total_are_partial() {
    let rows = [row("a", "Istorie", Period::Unknown, Status::Unexcused)];
    let result = Attendance::reconcile(Period::Unknown, None, Some(&rows));
    assert_eq!(result.coverage(), Coverage::Partial);
    assert_eq!(result.subject_records("Istorie").count(), 1);
}

#[test]
fn chronological_rows_use_the_portal_lesson_order_within_a_day() {
    let rows = [
        Absence {
            lesson_number: Some(6),
            ..row("sixth", "Istorie", Period::First, Status::Excused)
        },
        Absence {
            lesson_number: Some(2),
            ..row("second", "Fizică", Period::First, Status::Unknown)
        },
        Absence {
            lesson_time: Some((600, 645)),
            ..row("later", "Chimie", Period::First, Status::Excused)
        },
        Absence {
            lesson_time: Some((540, 585)),
            ..row("earlier", "Matematică", Period::First, Status::Excused)
        },
        row("unknown", "Biologie", Period::First, Status::Unexcused),
    ];
    let report = Attendance::reconcile(Period::First, None, Some(&rows));
    let ids: Vec<_> = report
        .records()
        .iter()
        .map(|record| record.id.as_str())
        .collect();
    assert_eq!(ids, ["second", "sixth", "earlier", "later", "unknown"]);
}
