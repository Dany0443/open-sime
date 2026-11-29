//! Attendance summaries and lesson records from the selected student's dashboard.

use eframe::egui::{self, Color32, RichText};
use open_sime_native::{
    attendance::{Absence, Attendance, Coverage, Status},
    grades::Period,
    overview::AttendanceReport,
    subject::Subject,
};

use crate::{
    appearance::{self, Palette},
    grade_view,
    locale::{Locale, Message},
    motion,
    schedule_view::{chip, hour},
};

type Selection = (String, egui::Id);

pub fn semester_picker(
    ui: &mut egui::Ui,
    current_period: Period,
    chosen: &mut Option<Period>,
) -> Period {
    let locale = Locale::current(ui.ctx());
    let second_selected = chosen.unwrap_or(current_period) == Period::Second;
    let activated = appearance::segmented_pair(
        ui,
        ui.available_width().min(288.0),
        second_selected,
        [
            locale.text(Message::Semester1),
            locale.text(Message::Semester2),
        ],
    );
    let period = if activated.unwrap_or(second_selected) {
        Period::Second
    } else {
        Period::First
    };
    if activated.is_some() {
        *chosen = Some(period);
    }
    period
}

pub fn show(
    ui: &mut egui::Ui,
    data: &AttendanceReport,
    period: Period,
    subjects: [Option<&[Subject]>; 3],
    details_loading: bool,
) -> Option<Selection> {
    let locale = Locale::current(ui.ctx());
    let p = Palette::current(ui.ctx());
    let report = data.for_period(period);
    let unassigned = data.for_period(Period::Unknown);
    let records = report.records();
    let summary = report.reported();
    let n = if period == Period::First { 1 } else { 2 };
    let value_size = (ui.ctx().content_rect().width() * 0.07).clamp(28.0, 44.0);

    ui.spacing_mut().item_spacing.y = 8.0;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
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
            for (index, (ui, (label, count, fill, text))) in cols.iter_mut().zip(stats).enumerate()
            {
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
                    ui.spacing_mut().item_spacing.y = 4.0;
                    let label = locale.text(label);
                    ui.add(
                        egui::Label::new(appearance::display(label, 13.0).color(text)).truncate(),
                    )
                    .on_hover_text(label);
                    let value = count.map_or_else(|| "—".to_owned(), |n| n.to_string());
                    ui.label(appearance::display(value, value_size).color(text));
                });
            }
        });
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
        selection = subject_groups(ui, records, subjects, p);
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
                subject_groups(ui, unassigned.records(), subjects, p)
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
    reports: [Option<&[Subject]>; 3],
    p: Palette,
) -> Option<Selection> {
    let locale = Locale::current(ui.ctx());
    let reduced = appearance::options(ui.ctx()).reduce_motion;
    let mut grouped = std::collections::BTreeMap::<&str, Vec<&Absence>>::new();
    for &record in records {
        grouped.entry(&record.subject).or_default().push(record);
    }
    let mut groups: Vec<_> = grouped.into_iter().collect();
    groups.sort_by_key(|(_, rows)| std::cmp::Reverse(rows.len()));

    let mut selection = None;
    for (subject, rows) in groups {
        let id = ui.make_persistent_id(("absence-subject", subject));
        panel(ui, p.container, 24, 0, p, |ui| {
            let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(
                ui.ctx(),
                id,
                false,
            );
            let counts = rows.iter().fold([0; 3], |mut counts, row| {
                counts[match row.status {
                    Status::Excused => 0,
                    Status::Unexcused => 1,
                    Status::Unknown => 2,
                }] += 1;
                counts
            });
            let badges = |ui: &mut egui::Ui, reversed: bool| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let total = |ui: &mut egui::Ui| {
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
                };
                let statuses = [
                    (counts[1], Status::Unexcused),
                    (counts[0], Status::Excused),
                    (counts[2], Status::Unknown),
                ];
                if reversed {
                    for (count, status) in
                        statuses.into_iter().rev().filter(|(count, _)| *count > 0)
                    {
                        status_chip(ui, status, Some(count), p);
                    }
                    total(ui);
                } else {
                    total(ui);
                    for (count, status) in statuses.into_iter().filter(|(count, _)| *count > 0) {
                        status_chip(ui, status, Some(count), p);
                    }
                }
            };
            let mut title = |ui: &mut egui::Ui| {
                if grade_view::has_subject(reports, subject) {
                    let result =
                        grade_view::subject_button(ui, id.with("details"), subject, 16.0, p);
                    if result.clicked() {
                        selection = Some((subject.to_owned(), result.id));
                    }
                } else {
                    ui.label(appearance::display(subject, 16.0));
                }
            };
            let header = ui
                .scope_builder(
                    egui::UiBuilder::new()
                        .id(id.with("summary"))
                        .sense(egui::Sense::click()),
                    |ui| {
                        let width = ui.available_width();
                        ui.set_min_size(egui::vec2(width, 48.0));
                        egui::Frame::new()
                            .inner_margin(egui::Margin {
                                left: 16,
                                right: 42,
                                top: 12,
                                bottom: 12,
                            })
                            .show(ui, |ui| {
                                if ui.available_width() < 380.0 {
                                    title(ui);
                                    ui.horizontal_wrapped(|ui| badges(ui, false));
                                } else {
                                    ui.allocate_ui_with_layout(
                                        egui::vec2(ui.available_width(), 24.0),
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            badges(ui, true);
                                            ui.add_space(6.0);
                                            ui.allocate_ui_with_layout(
                                                egui::vec2(ui.available_width(), 24.0),
                                                egui::Layout::left_to_right(egui::Align::Center),
                                                title,
                                            );
                                        },
                                    );
                                }
                            });
                    },
                )
                .response
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if header.clicked() {
                header.request_focus();
                state.toggle(ui);
                state.store(ui.ctx());
            }
            let open = state.is_open();
            header
                .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, subject));
            ui.ctx()
                .accesskit_node_builder(header.id, |node| node.set_expanded(open));
            if header.gained_focus() && !ui.clip_rect().contains_rect(header.rect) {
                header.scroll_to_me(None);
            }
            let openness = motion::selection(
                ui.ctx(),
                id.with("openness"),
                open,
                motion::SPATIAL,
                reduced,
            )
            .clamp(0.0, 1.0);
            if ui.is_rect_visible(header.rect) {
                if header.has_focus() {
                    ui.painter().rect_stroke(
                        header.rect.shrink(3.0),
                        20,
                        egui::Stroke::new(2.0_f32, p.primary),
                        egui::StrokeKind::Inside,
                    );
                }
                let center = egui::pos2(header.rect.right() - 23.0, header.rect.center().y);
                let rotation = egui::emath::Rot2::from_angle(-std::f32::consts::PI * openness);
                ui.painter().add(egui::Shape::line(
                    [(-6.0, -3.0), (0.0, 3.0), (6.0, -3.0)]
                        .map(|(x, y)| center + rotation * egui::vec2(x, y))
                        .to_vec(),
                    egui::Stroke::new(2.0_f32, p.muted),
                ));
            }
            if open || openness > 0.0 {
                absence_group_body(ui, id, openness, &rows, p);
            }
        });
    }
    selection
}

fn absence_group_body(
    ui: &mut egui::Ui,
    id: egui::Id,
    openness: f32,
    records: &[&Absence],
    p: Palette,
) {
    // Measure the rows at full size and reserve only the portion the spring has revealed.
    let height_key = id.with("body-height");
    let mut body = ui.new_child(egui::UiBuilder::new().id_salt(id.with("body")));
    let max_height = if openness < 1.0 {
        let measured = ui.ctx().data(|data| data.get_temp::<f32>(height_key));
        let height = (measured.unwrap_or_default() * openness).round();
        let mut clip = body.clip_rect();
        clip.max.y = clip.max.y.min(body.next_widget_position().y + height);
        body.set_clip_rect(clip);
        height
    } else {
        f32::INFINITY
    };
    egui::Frame::new()
        .inner_margin(egui::Margin {
            left: 12,
            right: 12,
            top: 0,
            bottom: 12,
        })
        .show(&mut body, |ui| {
            for record in records {
                row(ui, record, p);
            }
        });
    let mut bounds = body.min_rect();
    ui.ctx()
        .data_mut(|data| data.insert_temp(height_key, bounds.height()));
    if max_height > 0.0 {
        bounds.max.y = bounds.max.y.min(bounds.min.y + max_height);
        ui.advance_cursor_after_rect(bounds);
    }
}

pub fn row(ui: &mut egui::Ui, record: &Absence, p: Palette) {
    let locale = Locale::current(ui.ctx());
    let lesson = record
        .lesson_number
        .map(|number| locale.format(Message::LessonPeriod, &[("period", number.to_string())]));
    let time = record
        .lesson_time
        .map(|(start, end)| format!("{} - {}", hour(start), hour(end)));
    let details = [lesson, time]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(", ");
    let hovered = ui.rect_contains_pointer(egui::Rect::from_min_size(
        ui.next_widget_position(),
        egui::vec2(ui.available_width(), 80.0),
    ));
    let compact = ui.ctx().content_rect().width() < 480.0 || ui.available_width() < 300.0;
    panel(
        ui,
        if hovered { p.high } else { p.container },
        24,
        12,
        p,
        |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                let (rect, date) =
                    ui.allocate_exact_size(egui::Vec2::splat(56.0), egui::Sense::hover());
                date.on_hover_text(locale.long_date(record.date));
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
                let body = |ui: &mut egui::Ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.label(appearance::display(&record.subject, 16.0));
                    if !details.is_empty() {
                        ui.label(RichText::new(&details).color(p.muted).size(14.0));
                    }
                };
                if compact {
                    ui.vertical(|ui| {
                        body(ui);
                        status_chip(ui, record.status, None, p);
                    });
                } else {
                    let (status, fill, text) = status_style(record.status, p);
                    let label = locale.text(status);
                    let galley = egui::WidgetText::from(appearance::display(label, 12.0))
                        .into_galley(
                            ui,
                            Some(egui::TextWrapMode::Extend),
                            f32::INFINITY,
                            egui::TextStyle::Body,
                        );
                    let badge_width = galley.size().x.ceil() + 18.0;
                    ui.allocate_ui_with_layout(
                        egui::vec2(ui.available_width(), 56.0),
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            ui.allocate_ui_with_layout(
                                egui::vec2(badge_width, 24.0),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| chip(ui, label, fill, text),
                            );
                            ui.allocate_ui_with_layout(
                                egui::vec2(
                                    ui.available_width(),
                                    if details.is_empty() { 20.0 } else { 40.0 },
                                ),
                                egui::Layout::top_down(egui::Align::Min),
                                body,
                            );
                        },
                    );
                }
            });
        },
    );
}

fn status_chip(ui: &mut egui::Ui, status: Status, count: Option<usize>, p: Palette) {
    let locale = Locale::current(ui.ctx());
    let (label, fill, text) = status_style(status, p);
    let label = locale.text(label);
    let text_label = count.map_or_else(|| label.to_owned(), |count| format!("{label} · {count}"));
    chip(ui, text_label, fill, text);
}

fn status_style(status: Status, p: Palette) -> (Message, Color32, Color32) {
    match status {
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
    }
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
    fn semester_tracks_current_report_until_an_explicit_selection() {
        use egui::accesskit::{Action, ActionRequest, Role, Toggled};

        let totals = ReportedTotals {
            total: 1,
            excused: Some(1),
            unexcused: Some(0),
        };
        let lesson = |subject: &str, period, date: &str| Absence {
            id: subject.to_owned(),
            subject: subject.to_owned(),
            date: date.parse().unwrap(),
            lesson_number: Some(1),
            lesson_time: None,
            period,
            status: Status::Excused,
        };
        let report = AttendanceReport {
            first: Some(totals),
            second: Some(totals),
            rows: Some(vec![
                lesson("Synthetic Biology", Period::First, "2026-10-01"),
                lesson("Synthetic Chemistry", Period::Second, "2027-03-01"),
            ]),
        };
        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        ctx.enable_accesskit();
        let mut chosen = None;
        let mut frame = |current, events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(380.0, 720.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let period = semester_picker(ui, current, &mut chosen);
                        show(ui, &report, period, [None; 3], false);
                    });
                },
            )
        };
        let assert_subject = |output: &egui::FullOutput, visible, hidden| {
            let contains_subject = |subject| {
                output.shapes.iter().any(|item| {
                    matches!(
                        &item.shape, egui::Shape::Text(text) if text.galley.job.text == subject
                    )
                })
            };
            assert!(contains_subject(visible), "expected to render {visible}");
            assert!(!contains_subject(hidden), "expected to hide {hidden}");
        };
        let radio = |output: &egui::FullOutput, message| {
            let (id, node) = output
                .platform_output
                .accesskit_update
                .as_ref()
                .unwrap()
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.role() == Role::RadioButton
                        && node.label() == Some(Locale::Ro.text(message))
                })
                .unwrap();
            (*id, node.toggled())
        };

        let first = "Synthetic Biology";
        let second = "Synthetic Chemistry";
        assert_subject(&frame(Period::Unknown, vec![]), first, second);
        let portal_update = frame(Period::Second, vec![]);
        assert_subject(&portal_update, second, first);
        let (first_radio, first_selected) = radio(&portal_update, Message::Semester1);
        assert_eq!(first_selected, Some(Toggled::False));
        let (second_radio, second_selected) = radio(&portal_update, Message::Semester2);
        assert_eq!(second_selected, Some(Toggled::True));

        let selection = frame(
            Period::Second,
            vec![egui::Event::AccessKitActionRequest(ActionRequest {
                action: Action::Click,
                target: first_radio,
                data: None,
            })],
        );
        assert_subject(&selection, first, second);
        assert_eq!(radio(&selection, Message::Semester1).1, Some(Toggled::True));
        assert_eq!(
            radio(&selection, Message::Semester2).1,
            Some(Toggled::False)
        );
        assert_subject(&frame(Period::Second, vec![]), first, second);

        let arrow = frame(
            Period::Second,
            vec![egui::Event::Key {
                key: egui::Key::ArrowRight,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        assert_subject(&arrow, second, first);
        assert_eq!(
            arrow.platform_output.accesskit_update.unwrap().focus,
            second_radio
        );
        assert_subject(&frame(Period::First, vec![]), second, first);
    }

    #[test]
    fn chronological_badges_fit_the_row_at_wide_and_compact_widths() {
        let record = Absence {
            id: "synthetic".into(),
            subject: "Synthetic course".into(),
            date: "2026-10-01".parse().unwrap(),
            lesson_number: None,
            lesson_time: Some((540, 585)),
            period: Period::First,
            status: Status::Unexcused,
        };
        for (width, compact) in [(400.0, true), (820.0, false)] {
            let ctx = egui::Context::default();
            appearance::apply(&ctx);
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width, 600.0),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        row(ui, &record, Palette::current(ctx));
                    });
                },
            );
            let text = |label| {
                output
                    .shapes
                    .iter()
                    .find_map(|item| match &item.shape {
                        egui::Shape::Text(text) if text.galley.job.text == label => Some(text),
                        _ => None,
                    })
                    .unwrap()
            };
            let subject = text(record.subject.as_str());
            let time = text("09:00 - 09:45");
            assert!(time.pos.y > subject.pos.y);
            let badge = text(Locale::Ro.text(Message::AbsStatusUnexcused));
            assert!(badge.pos.x + badge.galley.size().x < width - 20.0);
            if compact {
                assert!(badge.pos.y > subject.pos.y);
            } else {
                assert!(badge.pos.x > width / 2.0);
            }
        }
    }

    #[test]
    fn subject_summary_toggles_from_the_row_background_and_keyboard() {
        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        let record = Absence {
            id: "synthetic".into(),
            subject: "Synthetic course".into(),
            date: "2026-10-01".parse().unwrap(),
            lesson_number: Some(2),
            lesson_time: None,
            period: Period::First,
            status: Status::Excused,
        };
        let draw = |time, events| {
            let mut open = false;
            let _ = ctx.run(
                egui::RawInput {
                    time: Some(time),
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(820.0, 600.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        subject_groups(ui, &[&record], [None; 3], Palette::current(ctx));
                        let id =
                            ui.make_persistent_id(("absence-subject", record.subject.as_str()));
                        open = egui::collapsing_header::CollapsingState::load(ctx, id)
                            .is_some_and(|state| state.is_open());
                    });
                },
            );
            open
        };
        let pos = egui::pos2(420.0, 32.0);
        let click = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            modifiers: egui::Modifiers::NONE,
            pressed,
        };
        assert!(!draw(0.0, vec![egui::Event::PointerMoved(pos)]));
        assert!(!draw(0.1, vec![click(true)]));
        assert!(draw(0.2, vec![click(false)]));
        assert!(!draw(
            0.4,
            vec![egui::Event::Key {
                key: egui::Key::Space,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }]
        ));
    }

    #[test]
    fn absence_group_reveals_height_gradually_and_reports_expansion() {
        use egui::accesskit::{Action, ActionRequest, Role};

        for reduce_motion in [false, true] {
            let ctx = egui::Context::default();
            appearance::apply(&ctx);
            appearance::configure(
                &ctx,
                appearance::AppearanceOptions {
                    reduce_motion,
                    ..Default::default()
                },
            );
            ctx.enable_accesskit();
            let record = Absence {
                id: "synthetic".into(),
                subject: "Synthetic course".into(),
                date: "2026-10-01".parse().unwrap(),
                lesson_number: Some(2),
                lesson_time: None,
                period: Period::First,
                status: Status::Excused,
            };
            let frame = |time, events| {
                let mut height = 0.0;
                let output = ctx.run(
                    egui::RawInput {
                        time: Some(time),
                        events,
                        ..Default::default()
                    },
                    |ctx| {
                        height = egui::CentralPanel::default()
                            .show(ctx, |ui| {
                                let top = ui.cursor().top();
                                subject_groups(ui, &[&record], [None; 3], Palette::current(ctx));
                                ui.cursor().top() - top
                            })
                            .inner;
                    },
                );
                let tree = output.platform_output.accesskit_update.unwrap();
                let (id, node) = tree
                    .nodes
                    .iter()
                    .find(|(_, node)| {
                        node.role() == Role::Button && node.label() == Some(&record.subject)
                    })
                    .unwrap();
                (height, *id, node.is_expanded())
            };
            let (closed, header, initial_state) = frame(0.0, vec![]);
            let toggle = || {
                vec![egui::Event::AccessKitActionRequest(ActionRequest {
                    action: Action::Click,
                    target: header,
                    data: None,
                })]
            };
            let (opening, _, open_state) = frame(0.1, toggle());
            let (expanding, _, _) = frame(0.16, vec![]);
            let (open, _, _) = frame(0.6, vec![]);
            let (closing, _, close_state) = frame(0.7, toggle());
            let (collapsing, _, _) = frame(0.76, vec![]);
            let (settled, _, _) = frame(1.2, vec![]);
            assert!(open > closed);
            assert_eq!(settled, closed);
            if reduce_motion {
                assert_eq!(opening, open);
                assert_eq!(closing, closed);
            } else {
                assert_eq!(opening, closed);
                assert!(closed < expanding && expanding < open);
                assert_eq!(closing, open);
                assert!(closed < collapsing && collapsing < open);
            }
            assert_eq!(initial_state, Some(false));
            assert_eq!(open_state, Some(true));
            assert_eq!(close_state, Some(false));
        }
    }

    #[test]
    fn attendance_opens_subject_details_from_a_verified_dashboard_report() {
        use open_sime_native::portal::{client::OverviewDocuments, documents::Documents};
        let mut overview = Documents
            .overview(include_str!(
                "../../../android/app/src/test/resources/fixtures/portal/dashboard_student_a_sanitized.html"
            ))
            .unwrap()
            .data;
        overview.attendance.rows.as_mut().unwrap()[0].subject = "Matematica".into();
        let subjects = grade_view::available_reports(Some(&overview), None);
        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        let frame = |events| {
            let mut selected = None;
            let output = ctx.run(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ctx| {
                    selected = egui::CentralPanel::default()
                        .show(ctx, |ui| {
                            show(ui, &overview.attendance, Period::First, subjects, false)
                        })
                        .inner;
                },
            );
            (output, selected)
        };
        let (output, _) = frame(Vec::new());
        let pos = output
            .shapes
            .iter()
            .find_map(|item| match &item.shape {
                egui::Shape::Text(text) if text.galley.job.text == "Matematica" => {
                    Some(text.pos + text.galley.size() * 0.5)
                }
                _ => None,
            })
            .unwrap();
        let click = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(vec![egui::Event::PointerMoved(pos), click(true)]);
        let (_, selected) = frame(vec![click(false)]);
        let (label, _) = selected.expect("expected a subject details link");
        assert_eq!(label, "Matematica");
        assert!(grade_view::subject_with_dashboard(&overview, None, &label).is_some());
    }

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
            lesson_time: None,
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
                show(ui, &data, Period::First, [None; 3], false);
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
