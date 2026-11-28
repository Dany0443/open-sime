//! Student-scoped data available from the portal dashboard.

use crate::{
    attendance::{Absence, Attendance, ReportedTotals},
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
        self.has_cached_sections =
            restore_if_missing(&mut self.recent_grades, previous.recent_grades)
                | restore_if_missing(&mut self.homework, previous.homework)
                | restore_if_missing(&mut self.attendance.first, previous.attendance.first)
                | restore_if_missing(&mut self.attendance.second, previous.attendance.second)
                | restore_if_missing(&mut self.attendance.rows, previous.attendance.rows);
    }
}

fn restore_if_missing<T>(current: &mut Option<T>, previous: Option<T>) -> bool {
    if current.is_none() && previous.is_some() {
        *current = previous;
        return true;
    }
    false
}
