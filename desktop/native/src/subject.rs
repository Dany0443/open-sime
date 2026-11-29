//! Combines the selected student's data for Subject Details.

use std::{cmp::Reverse, collections::HashSet};

use crate::{
    attendance::{Absence, Attendance, Coverage, Status},
    grades::{Estimate, Grade, Mark, Period, Scale, descriptor_subject, estimate_checked},
    timetable::{Lesson, LocalDate, Timetable},
};

#[derive(Clone)]
pub struct RecordedMark {
    pub id: String,
    pub value: Grade,
    pub label: String,
    pub date: Option<LocalDate>,
    pub period: Period,
    pub thesis: bool,
    pub assessment: Option<String>,
}

#[derive(Clone)]
pub struct Subject {
    pub label: String,
    pub teacher: Option<String>,
    pub scale: Scale,
    /// The semester average reported by the portal, in hundredths.
    pub reported_average: Option<u16>,
    pub marks: Vec<RecordedMark>,
}

impl Subject {
    pub fn uses_descriptors(&self) -> bool {
        matches!(self.scale, Scale::Descriptor) || descriptor_subject(&self.label)
    }

    fn academic_marks(&self) -> impl ExactSizeIterator<Item = Mark<'_>> {
        self.marks.iter().map(|mark| Mark {
            id: &mark.id,
            subject: &self.label,
            grade: mark.value,
            period: mark.period,
            thesis: mark.thesis,
        })
    }
}

#[derive(Debug, Eq, PartialEq)]
pub struct GeneralEstimate {
    pub hundredths: u16,
    pub included_subjects: usize,
}

/// Current-semester progress from available verified reports, giving each
/// eligible subject equal weight. A portal-reported mean alone provides no
/// evidence about the ordinary grades that go into this estimate.
pub fn provisional_general_average(
    period: Period,
    reports: [Option<&[Subject]>; 3],
) -> Option<GeneralEstimate> {
    let current = match period {
        Period::First => 0,
        Period::Second => 1,
        Period::Unknown => return None,
    };
    reports[current]?;
    let mut total = 0;
    let mut included_subjects = 0;
    for (report_period, report) in [Period::First, Period::Second, Period::Unknown]
        .into_iter()
        .zip(reports)
    {
        let subjects = report.unwrap_or_default();
        let mut labels = HashSet::with_capacity(subjects.len());
        for subject in subjects {
            if !labels.insert(subject.label.as_str()) {
                return None;
            }
            if subject.uses_descriptors() || !matches!(subject.scale, Scale::Numeric) {
                continue;
            }
            if subject
                .marks
                .iter()
                .any(|mark| mark.period != report_period)
            {
                return None;
            }
            let estimate = estimate_checked(
                &subject.label,
                subject.scale,
                period,
                subject.academic_marks(),
            )
            .ok()?;
            if let Some(Estimate::Numeric { hundredths, .. }) = estimate {
                total += usize::from(hundredths);
                included_subjects += 1;
            }
        }
    }
    Some(GeneralEstimate {
        hundredths: total.checked_div(included_subjects)? as u16,
        included_subjects,
    })
}

#[derive(Clone)]
pub struct Homework {
    pub subject: String,
    pub description: String,
    pub due: Option<LocalDate>,
}

/// All inputs must come from the same verified student. An absent optional
/// report stays unavailable even when the subject is present in the gradebook.
pub struct SubjectSources<'a> {
    pub student: &'a str,
    pub current_period: Period,
    pub subjects: &'a [Subject],
    pub homework: Option<&'a [Homework]>,
    pub timetable: Option<&'a Timetable>,
    pub attendance: Option<[&'a Attendance<'a>; 3]>,
}

pub struct AbsenceCounts {
    pub excused: usize,
    pub unexcused: usize,
}

pub struct SubjectDetails<'a> {
    pub subject: &'a Subject,
    pub provisional: Option<Estimate>,
    pub absence_counts: Option<AbsenceCounts>,
    pub absences: Option<Vec<&'a Absence>>,
    pub homework: Option<Vec<&'a Homework>>,
    pub lessons: Option<Vec<&'a Lesson>>,
}

impl<'a> SubjectDetails<'a> {
    pub fn marks(&self, period: Period) -> impl Iterator<Item = &'a RecordedMark> {
        self.subject
            .marks
            .iter()
            .filter(move |mark| mark.period == period)
    }
}

impl<'a> SubjectSources<'a> {
    pub fn details(&self, student: &str, label: &str) -> Option<SubjectDetails<'a>> {
        if self.student != student || student.trim().is_empty() || label.trim().is_empty() {
            return None;
        }
        let mut matches = self
            .subjects
            .iter()
            .filter(|subject| subject.label == label);
        let subject = matches.next()?;
        if matches.next().is_some() {
            return None;
        }
        let mut absences = None;
        let mut absence_counts = None;
        if let Some([first, second, unknown]) = self.attendance
            && first.period() == Period::First
            && second.period() == Period::Second
            && unknown.period() == Period::Unknown
            && [first, second, unknown]
                .iter()
                .any(|report| report.coverage() != Coverage::Unavailable)
        {
            let mut records: Vec<_> = first
                .subject_records(label)
                .chain(second.subject_records(label))
                .chain(unknown.subject_records(label))
                .collect();
            records.sort_by_key(|row| (Reverse(row.date), row.lesson_number.unwrap_or(u32::MAX)));
            if [first, second].iter().all(|report| {
                report.coverage() == Coverage::Complete && !report.has_unassigned_records()
            }) && records.iter().all(|row| row.status != Status::Unknown)
            {
                let excused = records
                    .iter()
                    .filter(|row| row.status == Status::Excused)
                    .count();
                absence_counts = Some(AbsenceCounts {
                    excused,
                    unexcused: records.len() - excused,
                });
            }
            absences = Some(records);
        }

        Some(SubjectDetails {
            subject,
            provisional: estimate_checked(
                label,
                subject.scale,
                self.current_period,
                subject.academic_marks(),
            )
            .ok()
            .flatten(),
            absence_counts,
            absences,
            homework: self
                .homework
                .map(|rows| rows.iter().filter(|row| row.subject == label).collect()),
            lessons: self.timetable.map(|week| {
                week.lessons()
                    .filter(|lesson| lesson.subject == label)
                    .collect()
            }),
        })
    }
}
