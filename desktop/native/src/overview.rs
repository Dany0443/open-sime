//! Student-scoped data available from the portal dashboard.

use std::collections::{HashMap, HashSet};

use crate::{
    attendance::{Absence, Attendance, Coverage, ReportedTotals, Status},
    grades::{Period, descriptor_subject},
    subject::{Homework, RecordedMark, Subject},
    timetable::LocalDate,
};

#[derive(Clone)]
pub struct Profile {
    pub name: Option<String>,
    pub class_name: Option<String>,
    pub school_name: Option<String>,
    pub class_master: Option<String>,
    pub study_year: Option<String>,
    pub birth_date: Option<LocalDate>,
    pub enrollment_status: Option<String>,
}

#[derive(Clone)]
pub struct RecentGrade {
    pub subject: String,
    pub mark: RecordedMark,
}

impl RecentGrade {
    pub fn is_descriptor(&self) -> bool {
        descriptor_subject(&self.subject)
    }
}

#[derive(Clone)]
pub struct AttendanceReport {
    pub first: Option<ReportedTotals>,
    pub second: Option<ReportedTotals>,
    pub rows: Option<Vec<Absence>>,
}

impl AttendanceReport {
    fn has_complete_details(&self) -> bool {
        self.rows
            .as_deref()
            .is_some_and(|rows| self.details_match_totals(rows))
    }

    pub(crate) fn needs_calendar_details(&self) -> bool {
        !self.has_complete_details()
            && matches!((self.first, self.second),
                (Some(first), Some(second)) if first.total > 0 || second.total > 0)
    }

    pub(crate) fn accept_calendar_details(&mut self, rows: Vec<Absence>) {
        // Calendar markers are usable only if they reconcile with the
        // dashboard. A partial set must not displace earlier verified rows.
        if self.details_match_totals(&rows) {
            self.rows = Some(rows);
            self.assign_unambiguous_period();
        }
    }

    fn details_match_totals(&self, rows: &[Absence]) -> bool {
        let (Some(first), Some(second)) = (self.first, self.second) else {
            return false;
        };
        if first.total.checked_add(second.total) != Some(rows.len()) {
            return false;
        }
        let mut ids = HashSet::with_capacity(rows.len());
        if rows
            .iter()
            .any(|row| row.id.trim().is_empty() || !ids.insert(&row.id))
        {
            return false;
        }
        let excused = rows
            .iter()
            .filter(|row| row.status == Status::Excused)
            .count();
        let unexcused = rows
            .iter()
            .filter(|row| row.status == Status::Unexcused)
            .count();
        !matches!((first.excused, second.excused), (Some(a), Some(b)) if a.checked_add(b) != Some(excused))
            && !matches!((first.unexcused, second.unexcused), (Some(a), Some(b)) if a.checked_add(b) != Some(unexcused))
    }

    fn matches_complete_snapshot(&self, old: &Self) -> bool {
        let (Some(fresh), Some(previous)) = (&self.rows, &old.rows) else {
            return false;
        };
        if fresh.len() >= previous.len()
            || self.first != old.first
            || self.second != old.second
            || !old.details_match_totals(previous)
        {
            return false;
        }
        let by_id: HashMap<_, _> = previous.iter().map(|row| (row.id.as_str(), row)).collect();
        fresh.iter().all(|row| {
            by_id.get(row.id.as_str()).is_some_and(|cached| {
                row.date == cached.date
                    && row.subject == cached.subject
                    && row.status == cached.status
                    && row.lesson_number == cached.lesson_number
                    && row.lesson_time == cached.lesson_time
                    && (row.period == Period::Unknown || row.period == cached.period)
            })
        })
    }

    pub fn for_period(&self, period: Period) -> Attendance<'_> {
        let totals = match period {
            Period::First => self.first,
            Period::Second => self.second,
            Period::Unknown => None,
        };
        Attendance::reconcile(period, totals, self.rows.as_deref())
    }

    /// The dashboard's details omit the semester. Assign it only when the
    /// same response establishes that every record belongs to one semester.
    pub(crate) fn assign_unambiguous_period(&mut self) {
        let (Some(first), Some(second), Some(rows)) = (self.first, self.second, &mut self.rows)
        else {
            return;
        };
        if rows.is_empty() {
            return;
        }
        let (period, other) = match (first.total, second.total) {
            (first, 0) if first == rows.len() => (Period::First, second),
            (0, second) if second == rows.len() => (Period::Second, first),
            _ => return,
        };
        if other.excused.unwrap_or(0) != 0 || other.unexcused.unwrap_or(0) != 0 {
            return;
        }
        for row in rows {
            row.period = period;
        }
        if self.for_period(period).coverage() != Coverage::Complete {
            for row in self.rows.iter_mut().flatten() {
                row.period = Period::Unknown;
            }
        }
    }
}

#[derive(Clone)]
pub struct Overview {
    pub profile: Profile,
    pub current_period: Period,
    pub inline_grades: [Option<Vec<Subject>>; 2],
    pub recent_grades: Option<Vec<RecentGrade>>,
    pub homework: Option<Vec<Homework>>,
    pub attendance: AttendanceReport,
    pub has_cached_sections: bool,
}

impl Overview {
    pub(crate) fn fully_refreshed(&self) -> bool {
        !self.has_cached_sections
            && self.recent_grades.is_some()
            && self.homework.is_some()
            && self.attendance.has_complete_details()
    }

    pub(crate) fn preserve_verified(&mut self, previous: Overview) {
        let old = previous.attendance;
        let keep_details = self.attendance.matches_complete_snapshot(&old)
            || (self.attendance.rows.is_none() && old.rows.is_some());
        self.has_cached_sections =
            restore_if_missing(&mut self.recent_grades, previous.recent_grades)
                | restore_if_missing(&mut self.homework, previous.homework)
                | restore_if_missing(&mut self.attendance.first, old.first)
                | restore_if_missing(&mut self.attendance.second, old.second);
        if keep_details {
            self.attendance.rows = old.rows;
            self.has_cached_sections = true;
            // The inferred semester was supported by the earlier totals.
            if self.attendance.first != old.first || self.attendance.second != old.second {
                for row in self.attendance.rows.iter_mut().flatten() {
                    row.period = Period::Unknown;
                }
            }
        }
    }
}

fn restore_if_missing<T>(current: &mut Option<T>, previous: Option<T>) -> bool {
    if current.is_none() && previous.is_some() {
        *current = previous;
        return true;
    }
    false
}

#[cfg(test)]
#[test]
fn duplicate_attendance_ids_do_not_establish_complete_details() {
    let row = Absence {
        id: "synthetic-duplicate".into(),
        subject: "Istorie".into(),
        date: "2026-10-24".parse().unwrap(),
        lesson_number: Some(1),
        lesson_time: None,
        period: Period::Unknown,
        status: Status::Unexcused,
    };
    let report = AttendanceReport {
        first: Some(ReportedTotals {
            total: 2,
            excused: Some(0),
            unexcused: Some(2),
        }),
        second: Some(ReportedTotals {
            total: 0,
            excused: Some(0),
            unexcused: Some(0),
        }),
        rows: Some(vec![row.clone(), row]),
    };
    assert!(!report.has_complete_details());
}

#[cfg(test)]
#[test]
fn partial_attendance_can_recover_through_the_calendar() {
    let date = "2026-10-24".parse().unwrap();
    let absence = |id: &str, subject: &str| Absence {
        id: id.into(),
        subject: subject.into(),
        date,
        lesson_number: None,
        lesson_time: None,
        period: Period::Unknown,
        status: Status::Excused,
    };
    let first = absence("synthetic-1", "Fizică");
    let mut report = AttendanceReport {
        first: Some(ReportedTotals {
            total: 2,
            excused: Some(2),
            unexcused: Some(0),
        }),
        second: Some(ReportedTotals {
            total: 0,
            excused: Some(0),
            unexcused: Some(0),
        }),
        rows: Some(vec![first.clone()]),
    };
    assert!(report.needs_calendar_details());
    report.accept_calendar_details(vec![absence("synthetic-other", "Chimie")]);
    assert_eq!(report.rows.as_ref().unwrap()[0].id, first.id);
    assert!(report.needs_calendar_details());

    report.accept_calendar_details(vec![first, absence("synthetic-2", "Biologie")]);
    assert!(!report.needs_calendar_details());
    assert_eq!(
        report.for_period(Period::First).coverage(),
        Coverage::Complete
    );
}
