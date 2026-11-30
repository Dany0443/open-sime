//! Reconciles verified student attendance summaries with their available rows.

use std::{cmp::Reverse, collections::HashSet};

use crate::{grades::Period, timetable::LocalDate};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Status {
    Excused,
    Unexcused,
    Unknown,
}

#[derive(Clone)]
pub struct Absence {
    pub id: String,
    pub subject: String,
    pub date: LocalDate,
    pub lesson_number: Option<u32>,
    pub lesson_time: Option<(u16, u16)>,
    pub period: Period,
    pub status: Status,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ReportedTotals {
    pub total: usize,
    pub excused: Option<usize>,
    pub unexcused: Option<usize>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Coverage {
    Unavailable,
    Partial,
    Conflicting,
    Complete,
}

pub struct Attendance<'a> {
    period: Period,
    unassigned: bool,
    reported: Option<ReportedTotals>,
    records: Vec<&'a Absence>,
    coverage: Coverage,
}

impl<'a> Attendance<'a> {
    /// Supply summary and detail data from the same verified student. The
    /// caller uses `None` for a failed or unrecognized details response.
    pub fn reconcile(
        period: Period,
        reported: Option<ReportedTotals>,
        rows: Option<&'a [Absence]>,
    ) -> Self {
        let reported = (period != Period::Unknown).then_some(reported).flatten();
        let mut ids = HashSet::new();
        let mut invalid_rows = false;
        let mut records = Vec::new();
        let mut excused = 0;
        let mut unexcused = 0;
        for row in rows
            .unwrap_or_default()
            .iter()
            .filter(|row| row.period == period)
        {
            if row.id.trim().is_empty() || !ids.insert(&row.id) {
                invalid_rows = true;
                continue;
            }
            match row.status {
                Status::Excused => excused += 1,
                Status::Unexcused => unexcused += 1,
                Status::Unknown => {}
            }
            records.push(row);
        }
        records.sort_by_key(|row| {
            (
                Reverse(row.date),
                row.lesson_number.unwrap_or(u32::MAX),
                row.lesson_time.map_or(u16::MAX, |(start, _)| start),
            )
        });

        let coverage = if invalid_rows {
            Coverage::Conflicting
        } else if let Some(summary) = reported {
            let declared_excused = summary.excused.unwrap_or(excused);
            let declared_unexcused = summary.unexcused.unwrap_or(unexcused);
            let contradictory = declared_excused < excused
                || declared_unexcused < unexcused
                || declared_excused.saturating_add(declared_unexcused) > summary.total
                || records.len() > summary.total;
            if contradictory {
                Coverage::Conflicting
            } else if rows.is_some()
                && records.len() == summary.total
                && declared_excused == excused
                && declared_unexcused == unexcused
            {
                Coverage::Complete
            } else {
                Coverage::Partial
            }
        } else if rows.is_some() {
            Coverage::Partial
        } else {
            Coverage::Unavailable
        };

        Self {
            period,
            unassigned: rows
                .is_some_and(|rows| rows.iter().any(|row| row.period == Period::Unknown)),
            reported,
            records,
            coverage,
        }
    }

    pub fn period(&self) -> Period {
        self.period
    }

    pub fn has_unassigned_records(&self) -> bool {
        self.unassigned
    }

    pub fn reported(&self) -> Option<ReportedTotals> {
        self.reported
    }

    pub fn coverage(&self) -> Coverage {
        self.coverage
    }

    pub fn records(&self) -> &[&'a Absence] {
        &self.records
    }

    pub fn subject_records<'s>(
        &'s self,
        subject: &'s str,
    ) -> impl Iterator<Item = &'a Absence> + 's {
        self.records
            .iter()
            .copied()
            .filter(move |row| !subject.trim().is_empty() && row.subject == subject)
    }
}
