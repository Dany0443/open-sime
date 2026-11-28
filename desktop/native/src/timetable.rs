//! Coverage and validation for timetable data in the portal's local timezone.

use std::{collections::BTreeMap, fmt, str::FromStr};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CalendarError {
    InvalidDate,
    InvalidRange,
    Incomplete,
}

/// A calendar date after normalization to Europe/Chisinau at the transport boundary.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct LocalDate {
    year: u16,
    month: u8,
    day: u8,
}

impl LocalDate {
    /// Shifts a local calendar date without applying any UTC offset.
    pub fn shift_days(mut self, days: i8) -> Option<Self> {
        for _ in 0..days.unsigned_abs() {
            if days < 0 {
                if self.day > 1 {
                    self.day -= 1;
                    continue;
                }
                if self.month == 1 {
                    self.year = self.year.checked_sub(1).filter(|year| *year > 0)?;
                    self.month = 12;
                } else {
                    self.month -= 1;
                }
                self.day = month_length(self.year, self.month);
            } else if self.day < month_length(self.year, self.month) {
                self.day += 1;
            } else {
                self.day = 1;
                if self.month == 12 {
                    self.year += 1;
                    if self.year > 9999 {
                        return None;
                    }
                    self.month = 1;
                } else {
                    self.month += 1;
                }
            }
        }
        Some(self)
    }

    pub fn days_since_monday(self) -> i8 {
        // 0001-01-01 was a Monday in the proleptic Gregorian calendar.
        (self.ordinal() % 7) as i8
    }

    pub fn days_since(self, earlier: Self) -> i32 {
        self.ordinal() - earlier.ordinal()
    }

    fn ordinal(self) -> i32 {
        let years = i32::from(self.year) - 1;
        let before_year = years * 365 + years / 4 - years / 100 + years / 400;
        let before_month: i32 = (1..self.month)
            .map(|month| i32::from(month_length(self.year, month)))
            .sum();
        before_year + before_month + i32::from(self.day) - 1
    }

    pub fn year(self) -> u16 {
        self.year
    }

    pub fn month_and_day(self) -> (u8, u8) {
        (self.month, self.day)
    }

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
        if year == 0 || !(1..=month_length(year, month)).contains(&day) {
            return Err(CalendarError::InvalidDate);
        }
        Ok(Self { year, month, day })
    }
}

impl fmt::Display for LocalDate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

fn month_length(year: u16, month: u8) -> u8 {
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        _ => 0,
    }
}

/// Returns the school date and minute for UTC instants under modern
/// Europe/Chisinau rules. The clock changes at 01:00 UTC on the last Sundays
/// of March and October.
pub fn school_time_at_utc(day: LocalDate, minute: u16) -> Option<(LocalDate, u16)> {
    if minute >= 24 * 60 {
        return None;
    }
    let summer = match day.month {
        4..=9 => true,
        3 | 10 => {
            let last = LocalDate { day: 31, ..day };
            let last_sunday = 31 - (last.days_since_monday() as u8 + 1) % 7;
            let after_switch = day.day > last_sunday || (day.day == last_sunday && minute >= 60);
            if day.month == 3 {
                after_switch
            } else {
                !after_switch
            }
        }
        _ => false,
    };
    let offset = if summer { 180 } else { 120 };
    shift_minutes(day, i32::from(minute) + offset)
}

pub(crate) fn shift_minutes(day: LocalDate, minute: i32) -> Option<(LocalDate, u16)> {
    const DAY: i32 = 24 * 60;
    let shifted = day.shift_days(i8::try_from(minute.div_euclid(DAY)).ok()?)?;
    Some((shifted, minute.rem_euclid(DAY) as u16))
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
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

    /// Returns the portal's complete Monday-to-Sunday window for this date.
    pub fn school_week(date: LocalDate) -> Result<Self, CalendarError> {
        let first = date
            .shift_days(-date.days_since_monday())
            .ok_or(CalendarError::InvalidRange)?;
        let last = first.shift_days(6).ok_or(CalendarError::InvalidRange)?;
        Self::new(first, last)
    }

    pub fn bounds(self) -> (LocalDate, LocalDate) {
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

    pub fn lessons(&self) -> impl Iterator<Item = &Lesson> {
        self.days.values().flatten()
    }

    pub fn coverage(&self) -> CalendarRange {
        self.coverage
    }

    /// `None` means no verified coverage, while an empty slice confirms no lessons.
    pub fn day(&self, date: LocalDate) -> Option<&[Lesson]> {
        if !self.coverage.contains(date) {
            return None;
        }
        Some(self.days.get(&date).map_or(&[], Vec::as_slice))
    }
}
