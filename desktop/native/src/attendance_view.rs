//! Attendance summaries and lesson records from the selected student's dashboard.

use eframe::egui::{self, Color32, RichText};
use open_sime_native::{
    attendance::{Absence, Attendance, Coverage, Status},
    grades::Period,
    overview::AttendanceReport,
    portal::client::Gradebook,
};

use crate::{
    appearance::{self, Palette},
    grade_view,
    locale::{Locale, Message},
    schedule_view::chip,
};

type Selection = (String, egui::Id);

pub fn show(
    ui: &mut egui::Ui,
    data: &AttendanceReport,
    period: Period,
    grades: Option<&Gradebook>,
    details_loading: bool,
) -> Option<Selection> {
    let locale = Locale::current(ui.ctx());
    let p = Palette::current(ui.ctx());
    let report = data.for_period(period);
    let unassigned = data.for_period(Period::Unknown);
    let records = report.records();
    let summary = report.reported();
    let n = if period == Period::First { 1 } else { 2 };

    ui.spacing_mut().item_spacing.y = 8.0;
    ui.columns(3, |cols| {
        let stats = [
            (
                Message::AbsTotal,
                summary.map(|s| s.total),
                p.primary_container,
                p.on_primary_container,
            ),
            (
                Message::AbsExcused,
                summary.and_then(|s| s.excused),
                p.success_container,
                p.on_success_container,
            ),
            (
                Message::AbsUnexcused,
                summary.and_then(|s| s.unexcused),
                p.error_container,
                p.on_error_container,
            ),
        ];
        for (index, (ui, (label, count, fill, text))) in cols.iter_mut().zip(stats).enumerate() {
            let radius = match index {
                0 => egui::CornerRadius {
                    nw: 32,
                    ne: 12,
                    sw: 32,
                    se: 12,
                },
                1 => egui::CornerRadius::same(12),
                _ => egui::CornerRadius {
                    nw: 12,
                    ne: 32,
                    sw: 12,
                    se: 32,
                },
            };
            panel(ui, fill, radius, 16, p, |ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(ui.available_width(), 28.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.label(appearance::display(locale.text(label), 13.0).color(text));
                    },
                );
                let value = count.map_or_else(|| "—".to_owned(), |n| n.to_string());
                ui.label(appearance::display(value, 38.0).color(text));
            });
        }
    });
    ui.add_space(8.0);

    let coverage = report.coverage();
    if details_loading {
        ui.label(RichText::new(locale.text(Message::AttendanceLoading)).color(p.muted));
    } else if confirmed_empty(&report, &unassigned) {
        empty(
            ui,
            locale.text(Message::NoAbsencesTitle),
            &locale.format(Message::NoAbsencesSub, &[("sem", n.to_string())]),
            p,
        );
    } else if let Some(summary) = summary.filter(|s| {
        coverage != Coverage::Conflicting
            && s.total > 0
            && records.is_empty()
            && unassigned.records().is_empty()
    }) {
        let total = summary.total;
        empty(
            ui,
            locale.text(Message::AbsencesNoDetailsTitle),
            &locale.format(
                Message::AbsencesNoDetailsSub,
                &[("total", total.to_string())],
            ),
            p,
        );
    } else if coverage != Coverage::Complete {
        panel(ui, p.high, 24, 16, p, |ui| {
            let message = match (coverage, summary) {
                (Coverage::Partial, Some(summary))
                    if !records.is_empty() || !unassigned.records().is_empty() =>
                {
                    locale.format(
                        Message::AttendanceKnownDetails,
                        &[
                            ("details", records.len().to_string()),
                            ("total", summary.total.to_string()),
                        ],
                    )
                }
                _ => locale.text(Message::AttendanceIncomplete).to_owned(),
            };
            ui.label(RichText::new(message).color(p.muted));
        });
    }

    let mut selection = None;
    if !records.is_empty() {
        ui.label(appearance::display(
            locale.text(Message::AbsBySubject),
            21.0,
        ));
        selection = subject_groups(ui, records, grades, p);
        ui.add_space(12.0);
        ui.label(appearance::display(
            locale.text(Message::AbsChronological),
            21.0,
        ));
        for &record in records {
            row(ui, record, p);
        }
    }
    if !unassigned.records().is_empty() {
        ui.add_space(12.0);
        ui.label(appearance::display(
            locale.text(Message::SubjectUnknownPeriod),
            21.0,
        ));
        ui.label(RichText::new(locale.text(Message::AttendanceUnassigned)).color(p.muted));
        if unassigned.coverage() == Coverage::Conflicting {
            ui.label(RichText::new(locale.text(Message::AttendanceIncomplete)).color(p.muted));
        }
        let pending_selection = ui
            .push_id("unassigned", |ui| {
                subject_groups(ui, unassigned.records(), grades, p)
            })
            .inner;
        selection = selection.or(pending_selection);
        ui.add_space(12.0);
        ui.label(appearance::display(
            locale.text(Message::AbsChronological),
            21.0,
        ));
        for &record in unassigned.records() {
            row(ui, record, p);
        }
    }
    selection
}

fn confirmed_empty(report: &Attendance<'_>, unassigned: &Attendance<'_>) -> bool {
    report.coverage() == Coverage::Complete
        && report.reported().is_some_and(|summary| summary.total == 0)
        && !unassigned.has_unassigned_records()
}

fn subject_groups(
    ui: &mut egui::Ui,
    records: &[&Absence],
    grades: Option<&Gradebook>,
    p: Palette,
) -> Option<Selection> {
    let locale = Locale::current(ui.ctx());
    let mut grouped = std::collections::BTreeMap::<&str, Vec<&Absence>>::new();
    for &record in records {
        grouped.entry(&record.subject).or_default().push(record);
    }
    let mut groups: Vec<_> = grouped.into_iter().collect();
    groups.sort_by_key(|(_, rows)| std::cmp::Reverse(rows.len()));

    let mut selection = None;
    for (subject, rows) in groups {
        let id = ui.make_persistent_id(("absence-subject", subject));
        panel(ui, p.container, 24, 12, p, |ui| {
            let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(
                ui.ctx(),
                id,
                false,
            );
            let open = state.is_open();
            let counts = rows.iter().fold([0; 3], |mut counts, row| {
                counts[match row.status {
                    Status::Excused => 0,
                    Status::Unexcused => 1,
                    Status::Unknown => 2,
                }] += 1;
                counts
            });
            ui.horizontal_wrapped(|ui| {
                let toggle = ui.add_sized([48.0, 48.0], egui::Button::new("").frame(false));
                let at = toggle.rect.center();
                let points = if open {
                    [
                        egui::vec2(-4.0, -2.0),
                        egui::vec2(0.0, 2.0),
                        egui::vec2(4.0, -2.0),
                    ]
                } else {
                    [
                        egui::vec2(-2.0, -4.0),
                        egui::vec2(2.0, 0.0),
                        egui::vec2(-2.0, 4.0),
                    ]
                };
                let stroke = egui::Stroke::new(2.0_f32, p.muted);
                ui.painter()
                    .line_segment([at + points[0], at + points[1]], stroke);
                ui.painter()
                    .line_segment([at + points[1], at + points[2]], stroke);
                toggle.widget_info(|| {
                    egui::WidgetInfo::selected(egui::WidgetType::Button, true, open, subject)
                });
                if toggle.clicked() {
                    state.toggle(ui);
                }
                if grades.is_some_and(|book| grade_view::has_subject(book, subject)) {
                    let result = ui.add(
                        egui::Button::new(appearance::display(subject, 16.0).color(p.primary))
                            .frame(false)
                            .wrap()
                            .min_size(egui::vec2(0.0, 48.0)),
                    );
                    if result.clicked() {
                        selection = Some((subject.to_owned(), result.id));
                    }
                } else if ui
                    .add(
                        egui::Button::new(appearance::display(subject, 16.0))
                            .frame(false)
                            .wrap()
                            .min_size(egui::vec2(0.0, 48.0)),
                    )
                    .clicked()
                {
                    state.toggle(ui);
                }
                chip(
                    ui,
                    locale.plural(
                        rows.len(),
                        [
                            Message::AbsCountOne,
                            Message::AbsCountFew,
                            Message::AbsCountMany,
                        ],
                    ),
                    p.highest,
                    p.muted,
                );
                for (count, status) in
                    counts
                        .into_iter()
                        .zip([Status::Excused, Status::Unexcused, Status::Unknown])
                {
                    if count > 0 {
                        status_chip(ui, status, Some(count), p);
                    }
                }
            });
            state.show_body_unindented(ui, |ui| {
                for record in rows {
                    row(ui, record, p);
                }
            });
        });
    }
    selection
}

pub fn row(ui: &mut egui::Ui, record: &Absence, p: Palette) {
    let locale = Locale::current(ui.ctx());
    panel(ui, p.high, 24, 12, p, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(56.0), egui::Sense::hover());
            ui.painter().rect_filled(rect, 18, p.highest);
            ui.painter().text(
                rect.center() - egui::vec2(0.0, 9.0),
                egui::Align2::CENTER_CENTER,
                record.date.month_and_day().1,
                egui::FontId::proportional(20.0),
                p.text,
            );
            ui.painter().text(
                rect.center() + egui::vec2(0.0, 12.0),
                egui::Align2::CENTER_CENTER,
                locale.short_month(record.date),
                egui::FontId::proportional(12.0),
                p.muted,
            );
            ui.vertical(|ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(appearance::display(&record.subject, 16.0));
                    status_chip(ui, record.status, None, p);
                });
                let date = locale.long_date(record.date);
                if let Some(number) = record.lesson_number {
                    let lesson =
                        locale.format(Message::LessonPeriod, &[("period", number.to_string())]);
                    ui.label(
                        RichText::new(format!("{lesson} · {date}"))
                            .color(p.muted)
                            .size(13.0),
                    );
                } else {
                    ui.label(RichText::new(date).color(p.muted).size(13.0));
                }
            });
        });
    });
}

fn status_chip(ui: &mut egui::Ui, status: Status, count: Option<usize>, p: Palette) {
    let locale = Locale::current(ui.ctx());
    let (label, fill, text) = match status {
        Status::Excused => (
            Message::AbsStatusExcused,
            p.success_container,
            p.on_success_container,
        ),
        Status::Unexcused => (
            Message::AbsStatusUnexcused,
            p.error_container,
            p.on_error_container,
        ),
        Status::Unknown => (Message::AbsStatusUnknown, p.highest, p.muted),
    };
    let label = locale.text(label);
    let text_label = count.map_or_else(|| label.to_owned(), |count| format!("{label} · {count}"));
    chip(ui, text_label, fill, text);
}

fn empty(ui: &mut egui::Ui, title: &str, body: &str, p: Palette) {
    panel(ui, p.low, 32, 28, p, |ui| {
        ui.vertical_centered(|ui| {
            ui.label(appearance::display(title, 17.0));
            ui.label(RichText::new(body).color(p.muted));
        });
    });
}

fn panel<R>(
    ui: &mut egui::Ui,
    fill: Color32,
    radius: impl Into<egui::CornerRadius>,
    padding: i8,
    p: Palette,
    content: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    egui::Frame::new()
        .fill(fill)
        .corner_radius(radius)
        .inner_margin(padding)
        .stroke(p.control_border())
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().interact_size.y = 0.0;
            content(ui)
        })
        .inner
}

#[cfg(test)]
mod tests {
    use super::*;
    use open_sime_native::attendance::ReportedTotals;

    #[test]
    fn unassigned_lessons_are_shown_but_do_not_confirm_an_empty_semester() {
        let totals = ReportedTotals {
            total: 0,
            excused: Some(0),
            unexcused: Some(0),
        };
        let mut data = AttendanceReport {
            first: Some(totals),
            second: None,
            rows: None,
        };
        assert!(!confirmed_empty(
            &data.for_period(Period::First),
            &data.for_period(Period::Unknown)
        ));
        data.rows = Some(vec![]);
        assert!(confirmed_empty(
            &data.for_period(Period::First),
            &data.for_period(Period::Unknown)
        ));

        let date = "2026-11-27".parse().unwrap();
        data.rows = Some(vec![Absence {
            id: "test-lesson".into(),
            subject: "Synthetic course".into(),
            date,
            lesson_number: Some(4),
            period: Period::Unknown,
            status: Status::Unknown,
        }]);
        let first = data.for_period(Period::First);
        assert_eq!(first.reported(), Some(totals));
        assert!(first.records().is_empty());
        assert!(!confirmed_empty(&first, &data.for_period(Period::Unknown)));

        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        Locale::En.apply(&ctx);
        let output = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                show(ui, &data, Period::First, None, false);
            });
        });
        let text = output
            .shapes
            .into_iter()
            .filter_map(|item| match item.shape {
                egui::Shape::Text(shape) => Some(shape.galley.job.text.clone()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join(" ");
        assert!(text.contains("Unidentified period"));
        assert!(text.contains("Synthetic course"));
        assert!(text.contains("Period 4"));
        assert!(!text.contains("No absences"));
    }
}
