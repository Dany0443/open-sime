//! Native Grades view and Subject Details sheet, matching the web layout.

use std::collections::BTreeMap;

use crate::locale::{Locale, Message};
use eframe::egui::{self, Color32, RichText, Stroke};
use open_sime_native::{
    grades::{Estimate, Grade, Period, Qualifier, Scale},
    overview::Overview,
    portal::client::Gradebook,
    subject::{RecordedMark, Subject, SubjectSources},
    timetable::Timetable,
};

use crate::appearance::{self, Palette};

struct SubjectRow<'a> {
    label: &'a str,
    reports: [Option<&'a Subject>; 2],
    ambiguous: bool,
}

fn subject_rows(book: &Gradebook) -> Vec<SubjectRow<'_>> {
    let mut result = Vec::<SubjectRow<'_>>::new();
    let mut indices = BTreeMap::new();
    for (index, report) in [&book.first, &book.second].into_iter().enumerate() {
        if let Ok(subjects) = report {
            for subject in subjects {
                let row = *indices.entry(subject.label.as_str()).or_insert_with(|| {
                    result.push(SubjectRow {
                        label: &subject.label,
                        reports: [None; 2],
                        ambiguous: false,
                    });
                    result.len() - 1
                });
                let row = &mut result[row];
                if row.reports[index].is_some() {
                    row.ambiguous = true;
                } else {
                    row.reports[index] = Some(subject);
                }
            }
        }
    }
    result
}

impl SubjectRow<'_> {
    fn teacher(&self) -> Option<&str> {
        let mut names = self
            .reports
            .iter()
            .flatten()
            .filter_map(|s| s.teacher.as_deref());
        let name = names.next()?;
        names.all(|other| other == name).then_some(name)
    }

    fn marks(&self, period: Period) -> impl Iterator<Item = &RecordedMark> {
        self.reports
            .iter()
            .flatten()
            .flat_map(|subject| &subject.marks)
            .filter(move |mark| !self.ambiguous && mark.period == period)
    }

    fn combined(&self) -> Subject {
        let mut marks = Vec::new();
        for (index, report) in self.reports.iter().enumerate() {
            if let Some(report) = report {
                marks.extend(report.marks.iter().cloned().map(|mut mark| {
                    mark.id = format!("{index}:{}", mark.id);
                    mark
                }));
            }
        }
        let scale = if marks
            .iter()
            .any(|mark| matches!(mark.value, Grade::Qualitative(_)))
            && marks
                .iter()
                .all(|mark| matches!(mark.value, Grade::Qualitative(_)))
        {
            Scale::Qualitative
        } else {
            Scale::Numeric
        };
        Subject {
            label: self.label.into(),
            teacher: self.teacher().map(str::to_owned),
            scale,
            reported_average: None,
            marks,
        }
    }
}

const PERIODS: [(Period, Message); 3] = [
    (Period::First, Message::Semester1),
    (Period::Second, Message::Semester2),
    (Period::Unknown, Message::SubjectUnknownPeriod),
];

pub fn has_subject(book: &Gradebook, label: &str) -> bool {
    let mut found = false;
    for report in [&book.first, &book.second]
        .into_iter()
        .filter_map(|report| report.as_ref().ok())
    {
        let mut subjects = report.iter().filter(|subject| subject.label == label);
        found |= subjects.next().is_some();
        if subjects.next().is_some() {
            return false;
        }
    }
    found
}

pub fn grades(ui: &mut egui::Ui, book: &Gradebook) -> Option<(String, egui::Id)> {
    let locale = Locale::current(ui.ctx());
    let p = Palette::current(ui.ctx());
    if book.first.is_err() {
        ui.label(locale.text(Message::ReportFirstUnavailable));
    }
    if book.second.is_err() {
        ui.label(locale.text(Message::ReportSecondUnavailable));
    }
    let rows = subject_rows(book);
    if rows.is_empty() {
        ui.label(locale.text(Message::NoDisciplinesTitle));
        return None;
    }
    let wide = ui.ctx().content_rect().width() >= 840.0;
    let mut selected = None;
    if wide {
        egui::Frame::new()
            .fill(p.low)
            .corner_radius(24)
            .stroke(Stroke::new(1.0_f32, p.divider))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                egui::Frame::new()
                    .fill(p.high)
                    .corner_radius(egui::CornerRadius {
                        nw: 23,
                        ne: 23,
                        sw: 0,
                        se: 0,
                    })
                    .inner_margin(egui::Margin::symmetric(16, 12))
                    .show(ui, |ui| {
                        ui.columns(4, |cols| {
                            cols[0].label(
                                appearance::display(locale.text(Message::Discipline), 12.0)
                                    .color(p.muted),
                            );
                            for (col, title) in cols[1..].iter_mut().zip([
                                locale.text(Message::Semester1Marks),
                                locale.text(Message::Semester2Marks),
                                locale.text(Message::SubjectUnknownPeriod),
                            ]) {
                                col.label(appearance::display(title, 12.0).color(p.muted));
                            }
                        });
                    });
                for (i, row) in rows.iter().enumerate() {
                    ui.add(egui::Separator::default().spacing(1.0));
                    let background = if i % 2 == 0 { p.low } else { p.container };
                    egui::Frame::new()
                        .fill(background)
                        .corner_radius(if i + 1 == rows.len() {
                            egui::CornerRadius {
                                nw: 0,
                                ne: 0,
                                sw: 23,
                                se: 23,
                            }
                        } else {
                            0.into()
                        })
                        .inner_margin(egui::Margin::symmetric(16, 12))
                        .show(ui, |ui| {
                            ui.columns(4, |cols| {
                                if let Some(id) = subject_link(&mut cols[0], row, p) {
                                    selected = Some((row.label.to_owned(), id));
                                }
                                for (col, (period, _)) in cols[1..].iter_mut().zip(PERIODS) {
                                    grade_pills(col, row, period, p);
                                }
                            });
                        });
                }
            });
    } else {
        for row in &rows {
            egui::Frame::new()
                .fill(p.low)
                .corner_radius(24)
                .stroke(Stroke::new(1.0_f32, p.divider))
                .inner_margin(16)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if let Some(id) = subject_link(ui, row, p) {
                        selected = Some((row.label.to_owned(), id));
                    }
                    for (period, title) in PERIODS {
                        if row.marks(period).next().is_some() {
                            ui.label(appearance::display(locale.text(title), 13.0).color(p.muted));
                            grade_pills(ui, row, period, p);
                        }
                    }
                });
        }
    }
    selected
}

fn subject_link(ui: &mut egui::Ui, row: &SubjectRow<'_>, p: Palette) -> Option<egui::Id> {
    let locale = Locale::current(ui.ctx());
    let mut opened = None;
    if row.ambiguous {
        ui.label(appearance::display(row.label, 16.0));
        ui.label(RichText::new(locale.text(Message::UnverifiedData)).color(p.muted));
    } else {
        let response = ui.add(
            egui::Button::new(appearance::display(row.label, 16.0).color(p.primary))
                .frame(false)
                .wrap()
                .min_size(egui::vec2(0.0, 48.0)),
        );
        if response.clicked() {
            opened = Some(response.id);
        }
    }
    if !row.ambiguous
        && let Some(teacher) = row.teacher()
    {
        ui.label(RichText::new(teacher).color(p.muted).size(14.0));
    }
    opened
}

fn grade_pills(ui: &mut egui::Ui, row: &SubjectRow<'_>, period: Period, p: Palette) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
        let mut marks = row.marks(period).peekable();
        if marks.peek().is_none() {
            ui.label(RichText::new("—").color(p.muted));
        }
        for mark in marks {
            badge(ui, mark, p);
        }
    });
}

pub fn badge(ui: &mut egui::Ui, mark: &RecordedMark, p: Palette) {
    if appearance::options(ui.ctx()).simple {
        grade_badge(ui, mark, p, [32.0, 40.0], 20.0);
    } else {
        grade_badge(ui, mark, p, [24.0, 32.0], 15.0);
    }
}

pub fn large_badge(ui: &mut egui::Ui, mark: &RecordedMark, p: Palette) {
    grade_badge(ui, mark, p, [40.0, 42.0], 25.0);
}

fn grade_badge(ui: &mut egui::Ui, mark: &RecordedMark, p: Palette, size: [f32; 2], font_size: f32) {
    let locale = Locale::current(ui.ctx());
    let dark = ui.ctx().theme() == egui::Theme::Dark;
    let color = |light: u32, night: u32| {
        let hex = if dark { night } else { light };
        Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
    };
    let (background, foreground, radius) = match mark.value {
        Grade::Numeric(900..) | Grade::Qualitative(Qualifier::VeryGood) => {
            (color(0x1b6b3a, 0x8fd9a5), color(0xffffff, 0x00391a), 24)
        }
        Grade::Numeric(700..) | Grade::Qualitative(Qualifier::Good) => {
            (color(0xb4f1c3, 0x00522a), color(0x002110, 0xaef2c0), 16)
        }
        Grade::Numeric(500..) | Grade::Qualitative(Qualifier::Sufficient) => {
            (color(0xffddb5, 0x693c00), color(0x2c1600, 0xffddb5), 12)
        }
        Grade::Numeric(_) | Grade::Qualitative(Qualifier::Insufficient) => {
            (color(0xba1a1a, 0xffb4ab), color(0xffffff, 0x690005), 7)
        }
        Grade::Other => (p.highest, p.muted, 12),
    };
    let outline = if p.control_border() != Stroke::NONE {
        p.control_border()
    } else if mark.thesis {
        Stroke::new(2.0_f32, color(0x9a4521, 0xffb596))
    } else {
        Stroke::NONE
    };
    let rendered = if mark.thesis {
        locale.format(Message::ThesisBadge, &[("mark", mark.label.clone())])
    } else {
        mark.label.clone()
    };
    let response = egui::Frame::new()
        .fill(background)
        .corner_radius(radius)
        .stroke(outline)
        .inner_margin(egui::Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.add_sized(
                size,
                egui::Label::new(appearance::display(rendered, font_size).color(foreground))
                    .extend(),
            );
        })
        .response;
    if let Some(date) = mark.date {
        response.on_hover_text(locale.long_date(date));
    }
}

/// Returns true when the sheet should close, including when its subject
/// disappears during a refresh.
pub fn details(
    ctx: &egui::Context,
    student: &str,
    label: &str,
    book: &Gradebook,
    overview: Option<&Overview>,
    timetable: Option<&Timetable>,
) -> bool {
    let locale = Locale::current(ctx);
    let rows = subject_rows(book);
    let Some(row) = rows.iter().find(|row| row.label == label && !row.ambiguous) else {
        return true;
    };
    let subject = [row.combined()];
    let attendance = overview.map(|data| {
        [
            data.attendance.for_period(Period::First),
            data.attendance.for_period(Period::Second),
            data.attendance.for_period(Period::Unknown),
        ]
    });
    let sources = SubjectSources {
        student,
        current_period: overview.map_or(Period::Unknown, |data| data.current_period),
        subjects: &subject,
        homework: overview.and_then(|data| data.homework.as_deref()),
        timetable,
        attendance: attendance
            .as_ref()
            .map(|[first, second, unknown]| [first, second, unknown]),
    };
    let Some(details) = sources.details(student, label) else {
        return true;
    };
    let bounds = ctx.content_rect();
    let width = bounds.width().min(560.0);
    let padding = if bounds.width() < 600.0 { 16 } else { 24 };
    let p = Palette::current(ctx);
    let id = egui::Id::new(("subject-details", student, label));
    let opening = ctx.data_mut(|data| data.get_temp::<bool>(id)).is_none();
    let modal = egui::Modal::new(id)
        .area(egui::Modal::default_area(id).anchor(egui::Align2::RIGHT_TOP, egui::Vec2::ZERO))
        .backdrop_color(p.text.gamma_multiply(0.32))
        .frame(egui::Frame::new().fill(p.low).inner_margin(padding))
        .show(ctx, |ui| {
            ui.set_width(width - 2.0 * f32::from(padding));
            ui.set_height(bounds.height() - 2.0 * f32::from(padding));
            let close = ui
                .horizontal_top(|ui| {
                    let available = ui.available_width() - 56.0;
                    ui.vertical(|ui| {
                        ui.set_width(available);
                        ui.label(locale.text(Message::SubjectDetails));
                        ui.label(appearance::display(label, 28.0));
                        if let Some(teacher) = &details.subject.teacher {
                            ui.label(RichText::new(teacher).color(p.muted));
                        }
                    });
                    let close = ui
                        .add_sized(
                            [48.0, 48.0],
                            egui::Button::new(RichText::new("×").size(24.0).color(p.muted))
                                .frame(false),
                        )
                        .on_hover_text(locale.text(Message::SubjectClose));
                    if opening {
                        close.request_focus();
                        ctx.data_mut(|data| data.insert_temp(id, true));
                    }
                    close.clicked()
                })
                .inner;
            let mut scrolling = egui::ScrollArea::vertical();
            if opening {
                scrolling = scrolling.vertical_scroll_offset(0.0);
            }
            scrolling.show(ui, |ui| {
                ui.add_space(12.0);
                ui.label(RichText::new(locale.text(Message::SubjectCoverage)).color(p.muted));
                ui.add_space(20.0);
                section(ui, Message::SubjectProvisional, |ui| {
                    let value = match details.provisional {
                        Some(Estimate::Numeric { hundredths, .. }) => {
                            locale.decimal(format!("{}.{:02}", hundredths / 100, hundredths % 100))
                        }
                        Some(Estimate::Qualitative(qualifier)) => match qualifier {
                            Qualifier::VeryGood => "FB",
                            Qualifier::Good => "B",
                            Qualifier::Sufficient => "S",
                            Qualifier::Insufficient => "I",
                        }
                        .into(),
                        None => "—".into(),
                    };
                    ui.add_space(8.0);
                    ui.label(appearance::display(value, 40.0).color(p.primary));
                    if let Some(Estimate::Numeric { eligible, .. }) = details.provisional {
                        ui.label(
                            locale.format(
                                Message::SubjectEligible,
                                &[("count", eligible.to_string())],
                            ),
                        );
                    }
                    ui.label(
                        RichText::new(locale.text(Message::SubjectEstimateNote)).color(p.muted),
                    );
                });
                for (period, title) in PERIODS {
                    section(ui, title, |ui| {
                        let mut marks = details.marks(period).peekable();
                        if marks.peek().is_none() {
                            ui.label(locale.text(Message::SubjectUnavailable));
                        }
                        for mark in marks {
                            ui.add_space(8.0);
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = 16.0;
                                badge(ui, mark, p);
                                ui.vertical(|ui| {
                                    ui.label(mark.assessment.as_deref().unwrap_or(&mark.label));
                                    if let Some(date) = mark.date {
                                        ui.label(
                                            RichText::new(locale.long_date(date))
                                                .color(p.muted)
                                                .size(14.0),
                                        );
                                    }
                                });
                            });
                        }
                    });
                }
                section(ui, Message::TabAbsences, |ui| {
                    if let Some(counts) = &details.absence_counts {
                        ui.label(locale.format(
                            Message::AttendanceCounts,
                            &[
                                ("excused", counts.excused.to_string()),
                                ("unexcused", counts.unexcused.to_string()),
                            ],
                        ));
                    }
                    if let Some(absences) = details.absences.filter(|rows| !rows.is_empty()) {
                        for record in absences {
                            crate::attendance_view::row(ui, record, p);
                        }
                    } else if details.absence_counts.is_none() {
                        ui.label(locale.text(Message::SubjectUnavailable));
                    }
                });
                section(ui, Message::TabHomework, |ui| {
                    if let Some(tasks) = details.homework.filter(|rows| !rows.is_empty()) {
                        for task in tasks {
                            ui.label(&task.description);
                            if let Some(due) = task.due {
                                ui.label(locale.long_date(due));
                            }
                        }
                    } else {
                        ui.label(locale.text(Message::SubjectUnavailable));
                    }
                });
                section(ui, Message::TabTimetable, |ui| {
                    if let Some(lessons) = details.lessons.filter(|rows| !rows.is_empty()) {
                        for lesson in lessons {
                            ui.label(format!(
                                "{} · {}",
                                locale.long_date(lesson.day),
                                crate::schedule_view::hour(lesson.start_minute)
                            ));
                            if let Some(room) = &lesson.room {
                                ui.label(
                                    locale.format(Message::RoomPrefix, &[("room", room.clone())]),
                                );
                            }
                        }
                    } else {
                        ui.label(locale.text(Message::SubjectUnavailable));
                    }
                });
            });
            close
        });
    let close = modal.inner || modal.should_close();
    if close {
        ctx.data_mut(|data| {
            data.remove::<bool>(id);
        });
    }
    close
}

fn section(ui: &mut egui::Ui, title: Message, content: impl FnOnce(&mut egui::Ui)) {
    ui.label(appearance::display(
        Locale::current(ui.ctx()).text(title),
        16.0,
    ));
    ui.add_space(8.0);
    content(ui);
    if title != Message::TabTimetable {
        ui.add_space(16.0);
        ui.separator();
        ui.add_space(16.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn subject(label: &str, teacher: &str, period: Period) -> Subject {
        Subject {
            label: label.into(),
            teacher: Some(teacher.into()),
            scale: Scale::Numeric,
            reported_average: None,
            marks: vec![RecordedMark {
                id: "1".into(),
                value: Grade::Numeric(900),
                label: "9".into(),
                date: None,
                period,
                thesis: false,
                assessment: None,
            }],
        }
    }

    #[test]
    fn semester_reports_share_one_subject_row_and_keep_both_marks() {
        let book = Gradebook {
            first: Ok(vec![subject("Matematică", "Profesor A", Period::First)]),
            second: Ok(vec![
                subject("Matematică", "Profesor B", Period::Second),
                subject("Fizică", "Profesor A", Period::Second),
            ]),
        };
        let rows = subject_rows(&book);
        assert_eq!(rows.len(), 2);
        let math = &rows[0];
        assert_eq!(math.label, "Matematică");
        assert_eq!(math.marks(Period::First).count(), 1);
        assert_eq!(math.marks(Period::Second).count(), 1);
        assert_eq!(math.teacher(), None);
        let combined = math.combined();
        assert_ne!(combined.marks[0].id, combined.marks[1].id);
        assert_eq!(rows[1].marks(Period::First).count(), 0);
    }

    #[test]
    fn duplicate_labels_within_a_report_do_not_show_unverified_marks() {
        let book = Gradebook {
            first: Ok(vec![
                subject("Matematică", "Profesor A", Period::First),
                subject("Matematică", "Profesor B", Period::First),
            ]),
            second: Ok(vec![subject("Fizică", "Profesor A", Period::Second)]),
        };
        let rows = subject_rows(&book);
        assert!(rows[0].ambiguous);
        assert_eq!(rows[0].marks(Period::First).count(), 0);
        assert_eq!(rows[1].marks(Period::Second).count(), 1);
        assert!(details(
            &egui::Context::default(),
            "test-student",
            "Matematică",
            &book,
            None,
            None
        ));
    }
}
