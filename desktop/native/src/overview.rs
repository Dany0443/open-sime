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
}
