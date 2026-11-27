//! Provisional academic estimates from verified mark records.

use std::collections::HashSet;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Period {
    First,
    Second,
    Unknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Qualifier {
    Insufficient = 1,
    Sufficient = 2,
    Good = 3,
    VeryGood = 4,
}

#[derive(Clone, Copy)]
pub enum Grade {
    /// Exact score in hundredths, avoiding binary rounding in averages.
    Numeric(u16),
    Qualitative(Qualifier),
    Other,
}

#[derive(Clone, Copy)]
pub struct Mark<'a> {
    pub id: &'a str,
    pub subject: &'a str,
    pub grade: Grade,
    pub period: Period,
    pub thesis: bool,
}

pub enum Scale {
    Numeric,
    Qualitative,
}

#[derive(Debug, Eq, PartialEq)]
pub enum Estimate {
    Numeric { hundredths: u16, eligible: usize },
    Qualitative(Qualifier),
}

/// Uses known current-semester regular marks. The result is always provisional.
pub fn estimate(
    subject: &str,
    scale: Scale,
    period: Period,
    marks: &[Mark<'_>],
) -> Option<Estimate> {
    if period == Period::Unknown || subject.trim().is_empty() {
        return None;
    }
    let mut ids = HashSet::with_capacity(marks.len());
    let mut total = 0;
    let mut eligible = 0;
    for mark in marks {
        if mark.period == Period::Unknown || mark.subject != subject || !ids.insert(mark.id) {
            return None;
        }
        if mark.period != period || mark.thesis {
            continue;
        }
        let score = match (&scale, mark.grade) {
            (Scale::Numeric, Grade::Numeric(score @ 100..=1000)) => usize::from(score),
            (Scale::Numeric, _) => continue,
            (Scale::Qualitative, Grade::Qualitative(qualifier)) => qualifier as usize,
            (Scale::Qualitative, _) => return None,
        };
        total += score;
        eligible += 1;
    }
    if eligible == 0 {
        return None;
    }
    match scale {
        Scale::Numeric => Some(Estimate::Numeric {
            hundredths: (total / eligible) as u16,
            eligible,
        }),
        Scale::Qualitative => {
            let rank = (total + eligible / 2) / eligible;
            let qualifier = [
                Qualifier::Insufficient,
                Qualifier::Sufficient,
                Qualifier::Good,
                Qualifier::VeryGood,
            ][rank - 1];
            Some(Estimate::Qualitative(qualifier))
        }
    }
}
