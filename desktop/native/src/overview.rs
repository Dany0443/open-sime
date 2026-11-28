//! Student-scoped data available from the portal dashboard.

use crate::{
    attendance::{Absence, Attendance, Coverage, ReportedTotals},
    grades::Period,
    subject::{Homework, RecordedMark, Subject},
    timetable::LocalDate,
};

pub struct Profile {
    pub name: Option<String>,
    pub class_name: Option<String>,
    pub school_name: Option<String>,
    pub class_master: Option<String>,
    pub study_year: Option<String>,
    pub birth_date: Option<LocalDate>,
    pub enrollment_status: Option<String>,
}

pub struct RecentGrade {
    pub subject: String,
    pub mark: RecordedMark,
}

pub struct AttendanceReport {
    pub first: Option<ReportedTotals>,
    pub second: Option<ReportedTotals>,
    pub rows: Option<Vec<Absence>>,
}

impl AttendanceReport {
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
            && self.attendance.first.is_some()
            && self.attendance.second.is_some()
            && self.attendance.rows.is_some()
    }

    pub(crate) fn preserve_verified(&mut self, previous: Overview) {
        let old = previous.attendance;
        self.has_cached_sections =
            restore_if_missing(&mut self.recent_grades, previous.recent_grades)
                | restore_if_missing(&mut self.homework, previous.homework)
                | restore_if_missing(&mut self.attendance.first, old.first)
                | restore_if_missing(&mut self.attendance.second, old.second);
        if restore_if_missing(&mut self.attendance.rows, old.rows) {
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
