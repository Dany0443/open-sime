//! Academic estimates from student-scoped mark records.

use std::collections::HashSet;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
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

pub struct GradeToken<'a> {
    pub value: Grade,
    pub label: &'a str,
}

/// Parses one extracted grade token. The caller supplies its date, semester,
/// and assessment classification independently of the displayed value.
pub fn parse_token(raw: &str) -> Option<GradeToken<'_>> {
    let label = raw.trim();
    if matches!(label, "" | "-" | "–" | "—") {
        return None;
    }
    let value = if let Some(score) = parse_hundredths(label) {
        Grade::Numeric(score)
    } else {
        let key = label
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_ascii_lowercase();
        match key.as_str() {
            "fb" | "f.b" | "f.b." | "foarte bine" => Grade::Qualitative(Qualifier::VeryGood),
            "b" | "bine" => Grade::Qualitative(Qualifier::Good),
            "s" | "suficient" => Grade::Qualitative(Qualifier::Sufficient),
            "i" | "insuficient" => Grade::Qualitative(Qualifier::Insufficient),
            _ => Grade::Other,
        }
    };
    Some(GradeToken { value, label })
}

fn parse_hundredths(label: &str) -> Option<u16> {
    let (whole, fraction) = match label.split_once(['.', ',']) {
        Some((whole, fraction)) if !fraction.is_empty() => (whole, fraction),
        Some(_) => return None,
        None => (label, ""),
    };
    if !whole.bytes().all(|digit| digit.is_ascii_digit())
        || !fraction.bytes().all(|digit| digit.is_ascii_digit())
    {
        return None;
    }
    let whole: u16 = whole.parse().ok()?;
    if !(1..=10).contains(&whole) {
        return None;
    }
    let mut digits = fraction.bytes();
    let tenths = u16::from(digits.next().unwrap_or(b'0') - b'0');
    let hundredths = u16::from(digits.next().unwrap_or(b'0') - b'0');
    if digits.any(|digit| digit != b'0') {
        return None;
    }
    let score = whole * 100 + tenths * 10 + hundredths;
    (score <= 1000).then_some(score)
}

#[derive(Clone, Copy)]
pub struct Mark<'a> {
    pub id: &'a str,
    pub subject: &'a str,
    pub grade: Grade,
    pub period: Period,
    pub thesis: bool,
}

#[derive(Clone, Copy)]
pub enum Scale {
    Numeric,
    Qualitative,
    Descriptor,
}

pub(crate) fn descriptor_subject(label: &str) -> bool {
    let normalized = label.trim().trim_end_matches(':').to_lowercase();
    let mut words = normalized.split_whitespace();
    matches!(
        words.next(),
        Some("educație" | "educaţie" | "educatie" | "educația" | "educaţia" | "educatia")
    ) && words.next() == Some("pentru")
        && words.next() == Some("societate")
        && words.next().is_none()
}

#[derive(Debug, Eq, PartialEq)]
pub enum Estimate {
    Numeric { hundredths: u16, eligible: usize },
    Qualitative(Qualifier),
}

/// A single numeric thesis has the same weight as the current semester’s regular mean.
pub fn estimate(
    subject: &str,
    scale: Scale,
    period: Period,
    marks: &[Mark<'_>],
) -> Option<Estimate> {
    estimate_checked(subject, scale, period, marks.iter().copied())
        .ok()
        .flatten()
}

pub(crate) struct UnverifiedMarks;

/// Distinguishes an empty eligible set from marks that cannot safely be used.
pub(crate) fn estimate_checked<'a>(
    subject: &str,
    scale: Scale,
    period: Period,
    marks: impl ExactSizeIterator<Item = Mark<'a>>,
) -> Result<Option<Estimate>, UnverifiedMarks> {
    if descriptor_subject(subject) || matches!(scale, Scale::Descriptor) {
        return Ok(None);
    }
    if period == Period::Unknown || subject.trim().is_empty() {
        return Err(UnverifiedMarks);
    }
    let mut ids = HashSet::with_capacity(marks.len());
    let mut total = 0;
    let mut eligible = 0;
    let mut thesis = None;
    for mark in marks {
        if mark.period == Period::Unknown || mark.subject != subject || !ids.insert(mark.id) {
            return Err(UnverifiedMarks);
        }
        if mark.period != period {
            continue;
        }
        if mark.thesis {
            if matches!(scale, Scale::Numeric) {
                let Grade::Numeric(score @ 100..=1000) = mark.grade else {
                    return Ok(None);
                };
                if thesis.replace(score).is_some() {
                    return Ok(None);
                }
            }
            continue;
        }
        let score = match (&scale, mark.grade) {
            (Scale::Numeric, Grade::Numeric(score @ 100..=1000)) => usize::from(score),
            (Scale::Numeric, _) => continue,
            (Scale::Qualitative, Grade::Qualitative(qualifier)) => qualifier as usize,
            _ => return Err(UnverifiedMarks),
        };
        total += score;
        eligible += 1;
    }
    if eligible == 0 {
        return Ok(None);
    }
    Ok(match scale {
        Scale::Numeric => {
            let regular = (total / eligible) as u16;
            Some(Estimate::Numeric {
                hundredths: thesis.map_or(regular, |score| (regular + score) / 2),
                eligible: eligible + usize::from(thesis.is_some()),
            })
        }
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
        Scale::Descriptor => None,
    })
}

/// Set only when the subject's semester coverage, marking scale, assessment
/// classifications and applicable grading rules were all verified.
#[derive(Clone, Copy)]
pub enum VerifiedRules {
    Regular,
    LyceumThesis,
}

/// A local estimate in hundredths. An absent or ambiguous report cannot
/// supply the evidence needed for this calculation.
pub fn semester_average(
    subject: &str,
    period: Period,
    marks: &[Mark<'_>],
    rules: Option<VerifiedRules>,
) -> Option<u16> {
    let rules = rules?;
    if period == Period::Unknown || subject.trim().is_empty() {
        return None;
    }
    let mut ids = HashSet::new();
    let mut regular_sum = 0;
    let mut regular_count = 0;
    let mut thesis = None;
    for mark in marks {
        if mark.period == Period::Unknown || mark.subject != subject {
            return None;
        }
        if mark.period != period {
            continue;
        }
        let Grade::Numeric(score @ 100..=1000) = mark.grade else {
            return None;
        };
        if mark.id.trim().is_empty() || !ids.insert(mark.id) {
            return None;
        }
        if mark.thesis {
            if thesis.replace(score).is_some() {
                return None;
            }
        } else {
            regular_sum += usize::from(score);
            regular_count += 1;
        }
    }
    if regular_count < 2 {
        return None;
    }
    let regular = (regular_sum / regular_count) as u16;
    match (rules, thesis) {
        (VerifiedRules::Regular, None) => Some(regular),
        (VerifiedRules::LyceumThesis, Some(thesis)) if regular >= 500 && thesis >= 500 => {
            Some((regular + thesis) / 2)
        }
        _ => None,
    }
}

/// Requires verified estimates for both semesters.
pub fn annual_average(
    subject: &str,
    marks: &[Mark<'_>],
    first: Option<VerifiedRules>,
    second: Option<VerifiedRules>,
) -> Option<u16> {
    let first = semester_average(subject, Period::First, marks, first)?;
    let second = semester_average(subject, Period::Second, marks, second)?;
    Some((first + second) / 2)
}
