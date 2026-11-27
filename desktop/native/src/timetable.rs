//! Coverage and validation for timetable data in the portal's local timezone.

use std::collections::BTreeMap;
use std::str::FromStr;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CalendarError {
    InvalidDate,
    InvalidRange,
    Incomplete,
}

/// A calendar date after normalization to Europe/Chisinau at the transport boundary.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct LocalDate {
    year: u16,
    month: u8,
    day: u8,
}

impl LocalDate {
    pub(crate) fn compact(self) -> String {
        format!("{:04}{:02}{:02}", self.year, self.month, self.day)
    }
}

impl FromStr for LocalDate {
    type Err = CalendarError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let bytes = value.as_bytes();
        if bytes.len() != 10
            || bytes[4] != b'-'
            || bytes[7] != b'-'
            || !bytes[..4]
                .iter()
                .chain(&bytes[5..7])
                .chain(&bytes[8..])
                .all(u8::is_ascii_digit)
        {
            return Err(CalendarError::InvalidDate);
        }

        let year: u16 = value[..4].parse().map_err(|_| CalendarError::InvalidDate)?;
        let month: u8 = value[5..7]
            .parse()
            .map_err(|_| CalendarError::InvalidDate)?;
        let day: u8 = value[8..].parse().map_err(|_| CalendarError::InvalidDate)?;
        let leap =
            year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
        let last = match month {
            2 if leap => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            _ => return Err(CalendarError::InvalidDate),
        };
        if year == 0 || !(1..=last).contains(&day) {
            return Err(CalendarError::InvalidDate);
        }
        Ok(Self { year, month, day })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CalendarRange {
    first: LocalDate,
    last: LocalDate,
}

impl CalendarRange {
    /// Both ends are inclusive.
    pub fn new(first: LocalDate, last: LocalDate) -> Result<Self, CalendarError> {
        if last < first {
            return Err(CalendarError::InvalidRange);
        }
        Ok(Self { first, last })
    }

    pub(crate) fn bounds(self) -> (LocalDate, LocalDate) {
        (self.first, self.last)
    }

    fn contains(self, date: LocalDate) -> bool {
        (self.first..=self.last).contains(&date)
    }
}

pub struct Lesson {
    pub day: LocalDate,
    pub start_minute: u16,
    pub end_minute: u16,
    pub subject: String,
    pub teacher: Option<String>,
    pub room: Option<String>,
}

pub struct Timetable {
    coverage: CalendarRange,
    days: BTreeMap<LocalDate, Vec<Lesson>>,
}

impl Timetable {
    /// Requires the recognized array from a successful response of the verified
    /// student. A row that could not be parsed stays present as `None`.
    pub fn verify(
        coverage: CalendarRange,
        rows: impl IntoIterator<Item = Option<Lesson>>,
    ) -> Result<Self, CalendarError> {
        let mut days = BTreeMap::<_, Vec<Lesson>>::new();
        for row in rows {
            let lesson = row.ok_or(CalendarError::Incomplete)?;
            if !coverage.contains(lesson.day)
                || lesson.start_minute >= lesson.end_minute
                || lesson.end_minute > 24 * 60
                || lesson.subject.trim().is_empty()
            {
                return Err(CalendarError::Incomplete);
            }
            days.entry(lesson.day).or_default().push(lesson);
        }
        for day in days.values_mut() {
            day.sort_by_key(|lesson| (lesson.start_minute, lesson.end_minute));
        }
        Ok(Self { coverage, days })
    }

    /// `None` means no verified coverage, while an empty slice confirms no lessons.
    pub fn day(&self, date: LocalDate) -> Option<&[Lesson]> {
        if !self.coverage.contains(date) {
            return None;
        }
        Some(self.days.get(&date).map_or(&[], Vec::as_slice))
    }
}
