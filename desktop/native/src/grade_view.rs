//! Native Grades view and Subject Details sheet, matching the web layout.

use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

use crate::locale::{Locale, Message};
use eframe::egui::{self, Color32, RichText, Stroke};
use open_sime_native::{
    attendance::{Absence, Status},
    grades::{Estimate, Grade, Period, Qualifier, Scale},
    overview::Overview,
    portal::{SessionError, client::Gradebook},
    subject::{RecordedMark, Subject, SubjectDetails, SubjectSources},
    timetable::{LocalDate, Timetable},
};

use crate::{
    appearance::{self, Palette},
    motion::{self, ModalMotion, Spring},
};

struct SubjectRow<'a> {
    label: &'a str,
    reports: [Option<&'a Subject>; 3],
    ambiguous_reports: [bool; 3],
}

fn subject_rows(book: &Gradebook) -> Vec<SubjectRow<'_>> {
    let mut result = Vec::<SubjectRow<'_>>::new();
    let mut indices = BTreeMap::new();
    for (index, report) in book.subjects_by_period().into_iter().enumerate() {
        if let Some(subjects) = report {
            for subject in subjects {
                let row = *indices.entry(subject.label.as_str()).or_insert_with(|| {
                    result.push(SubjectRow {
                        label: &subject.label,
                        reports: [None; 3],
                        ambiguous_reports: [false; 3],
                    });
                    result.len() - 1
                });
                let row = &mut result[row];
                if row.reports[index].is_some() {
                    row.ambiguous_reports[index] = true;
                } else {
                    row.reports[index] = Some(subject);
                }
            }
        }
    }
    result
}

impl SubjectRow<'_> {
    fn ambiguous(&self, period: Period) -> bool {
        match period {
            Period::First => self.ambiguous_reports[0],
            Period::Second => self.ambiguous_reports[1],
            Period::Unknown => self.ambiguous_reports.contains(&true),
        }
    }

    fn uses_qualifiers(&self) -> bool {
        if self.ambiguous(Period::Unknown) {
            return false;
        }
        let reports = self.reports.into_iter().flatten();
        reports
            .clone()
            .any(|report| matches!(report.scale, Scale::Qualitative))
            && reports.into_iter().all(|report| {
                matches!(report.scale, Scale::Qualitative)
                    || (report.marks.is_empty() && report.reported_average.is_none())
            })
    }

    fn uses_descriptors(&self) -> bool {
        !self.ambiguous(Period::Unknown)
            && self
                .reports
                .iter()
                .flatten()
                .any(|report| matches!(report.scale, Scale::Descriptor))
    }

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
            .zip(self.ambiguous_reports)
            .filter_map(|(report, ambiguous)| if ambiguous { None } else { *report })
            .flat_map(|subject| &subject.marks)
            .filter(move |mark| mark.period == period)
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
        let scale = if self.uses_descriptors() {
            Scale::Descriptor
        } else if marks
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

pub fn available_reports<'a>(
    overview: Option<&'a Overview>,
    book: Option<&'a Gradebook>,
) -> [Option<&'a [Subject]>; 3] {
    let [first, second, unassigned] = book.map_or([None; 3], Gradebook::subjects_by_period);
    let [inline_first, inline_second] = overview.map_or([None; 2], |overview| {
        overview.inline_grades.each_ref().map(Option::as_deref)
    });
    [first.or(inline_first), second.or(inline_second), unassigned]
}

pub fn has_subject(reports: [Option<&[Subject]>; 3], label: &str) -> bool {
    let mut found = false;
    for report in reports.into_iter().flatten() {
        let mut subjects = report.iter().filter(|subject| subject.label == label);
        found |= subjects.next().is_some();
        if subjects.next().is_some() {
            return false;
        }
    }
    found
}

fn subject_sort_key(label: &str) -> String {
    label
        .chars()
        .flat_map(char::to_lowercase)
        .map(|letter| match letter {
            'ă' | 'â' => 'a',
            'î' => 'i',
            'ș' | 'ş' => 's',
            'ț' | 'ţ' => 't',
            'ё' => 'е',
            _ => letter,
        })
        .collect()
}

fn column_widths(width: f32, gutter: f32, weights: [f32; 4]) -> [f32; 4] {
    let cell_space = (width - 3.0 * gutter).max(0.0);
    weights.map(|weight| cell_space * weight)
}

fn table_row(ui: &mut egui::Ui, weights: [f32; 4], add_cells: impl FnOnce(&mut [egui::Ui; 4])) {
    let spacing = ui.spacing().item_spacing.x;
    let width = ui.available_width();
    let start = ui.cursor().min;
    let bottom = ui.max_rect().bottom();
    let mut left = start.x;
    let mut cells = column_widths(width, spacing, weights).map(|cell_width| {
        let rect = egui::Rect::from_min_max(
            egui::pos2(left, start.y),
            egui::pos2(left + cell_width, bottom),
        );
        left += cell_width + spacing;
        let mut cell = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        cell.set_width(cell_width);
        cell
    });
    add_cells(&mut cells);
    let height = cells
        .iter()
        .map(|cell| cell.min_size().y)
        .fold(0.0, f32::max);
    ui.advance_cursor_after_rect(egui::Rect::from_min_size(start, egui::vec2(width, height)));
}

struct GradeTableHeader {
    id: egui::Id,
    natural: egui::Rect,
    cells: [(f32, Arc<egui::Galley>); 4],
}

impl GradeTableHeader {
    const PADDING: egui::Vec2 = egui::vec2(16.0, 12.0);

    fn reserve(ui: &mut egui::Ui, weights: [f32; 4], locale: Locale, p: Palette) -> Self {
        let width = ui.available_width();
        let gutter = ui.spacing().item_spacing.x;
        let widths = column_widths(width - 2.0 * Self::PADDING.x, gutter, weights);
        let mut left = Self::PADDING.x;
        let mut height: f32 = 0.0;
        let labels = [
            Message::Discipline,
            Message::Semester1Marks,
            Message::Semester2Marks,
            Message::SubjectUnknownPeriod,
        ]
        .map(|message| locale.text(message));
        let cells = std::array::from_fn(|index| {
            let width = widths[index];
            let label = labels[index];
            let galley = egui::WidgetText::from(appearance::display(label, 12.0).color(p.muted))
                .into_galley(
                    ui,
                    Some(egui::TextWrapMode::Wrap),
                    width,
                    egui::TextStyle::Body,
                );
            let cell = (left, galley);
            left += width + gutter;
            height = height.max(cell.1.size().y);
            cell
        });
        let (natural, response) = ui.allocate_exact_size(
            egui::vec2(width, height + 2.0 * Self::PADDING.y),
            egui::Sense::hover(),
        );
        let header = Self {
            id: response.id,
            natural,
            cells,
        };
        for (index, (x, galley)) in header.cells.iter().enumerate() {
            let position = natural.min + egui::vec2(*x, Self::PADDING.y);
            let label = ui.interact(
                egui::Rect::from_min_size(position, galley.size()),
                header.id.with(index),
                egui::Sense::hover(),
            );
            let name = galley.job.text.as_str();
            label.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, name));
            ui.ctx().accesskit_node_builder(label.id, |node| {
                node.set_role(egui::accesskit::Role::ColumnHeader);
                node.set_label(name);
                node.clear_value();
            });
        }
        header
    }

    fn row_clip(&self, mut viewport: egui::Rect) -> egui::Rect {
        if self.natural.top() < viewport.top() {
            viewport.min.y = (viewport.top() + self.natural.height()).min(viewport.bottom());
        }
        viewport
    }

    fn paint(self, ui: &egui::Ui, table_bottom: f32, p: Palette) {
        let top = self
            .natural
            .top()
            .max(ui.clip_rect().top())
            .min(table_bottom - self.natural.height());
        let rect = self
            .natural
            .translate(egui::vec2(0.0, top - self.natural.top()));
        if !ui.is_rect_visible(rect) {
            return;
        }
        let pinned = top > self.natural.top();
        let rounding = if pinned {
            egui::CornerRadius::ZERO
        } else {
            egui::CornerRadius {
                nw: 23,
                ne: 23,
                sw: 0,
                se: 0,
            }
        };
        let painter = ui.painter();
        painter.rect_filled(rect, rounding, p.high);
        if pinned {
            painter.line_segment(
                [rect.left_bottom(), rect.right_bottom()],
                Stroke::new(1.0_f32, p.divider),
            );
        }
        for (index, (x, galley)) in self.cells.into_iter().enumerate() {
            let pos = rect.min + egui::vec2(x, Self::PADDING.y);
            if pinned {
                let bounds = egui::Rect::from_min_size(pos, galley.size());
                ui.ctx()
                    .accesskit_node_builder(self.id.with(index), |node| {
                        node.set_bounds(egui::accesskit::Rect {
                            x0: bounds.min.x.into(),
                            y0: bounds.min.y.into(),
                            x1: bounds.max.x.into(),
                            y1: bounds.max.y.into(),
                        });
                    });
            }
            painter.galley(pos, galley, p.muted);
        }
    }
}

pub fn grades(
    ui: &mut egui::Ui,
    book: &Gradebook,
    using_preview: bool,
) -> Option<(String, egui::Id)> {
    let locale = Locale::current(ui.ctx());
    let p = Palette::current(ui.ctx());
    if using_preview {
        ui.label(locale.text(Message::SyncSyncing));
    } else if book.first.is_err() {
        ui.label(locale.text(Message::ReportFirstUnavailable));
    } else if book.semester_cached(Period::First) {
        ui.label(locale.text(Message::ReportFirstCached));
    }
    if !using_preview && book.second.is_err() {
        ui.label(locale.text(Message::ReportSecondUnavailable));
    } else if book.semester_cached(Period::Second) {
        ui.label(locale.text(Message::ReportSecondCached));
    }
    let mut rows = subject_rows(book);
    rows.sort_by_cached_key(|row| subject_sort_key(row.label));
    if rows.is_empty() {
        if book.fresh() {
            egui::Frame::new()
                .fill(p.low)
                .corner_radius(32)
                .inner_margin(egui::Margin::symmetric(20, 40))
                .show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.label(appearance::display(
                            locale.text(Message::NoDisciplinesTitle),
                            17.0,
                        ));
                        ui.label(
                            RichText::new(locale.text(Message::NoDisciplinesSub)).color(p.muted),
                        );
                    });
                });
        }
        return None;
    }
    let wide = ui.ctx().content_rect().width() >= 840.0;
    let actions = ui.make_persistent_id("grade-subject-actions");
    let mut selected = None;
    let mut badge_text = BadgeText::new(ui.ctx());
    if wide {
        egui::Frame::new()
            .fill(p.low)
            .corner_radius(24)
            .stroke(Stroke::new(1.0_f32, p.divider))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let [first, second] = [Period::First, Period::Second]
                    .map(|period| rows.iter().any(|row| row.marks(period).next().is_some()));
                let columns = match (first, second) {
                    (true, false) => [0.35, 0.31, 0.16, 0.18],
                    (false, true) => [0.35, 0.16, 0.31, 0.18],
                    _ => [0.34, 0.24, 0.24, 0.18],
                };
                let header = GradeTableHeader::reserve(ui, columns, locale, p);
                let viewport = ui.clip_rect();
                ui.set_clip_rect(header.row_clip(viewport));
                for (i, row) in rows.iter().enumerate() {
                    ui.add(egui::Separator::default().spacing(1.0));
                    let background = if i % 2 == 0 { p.low } else { p.container };
                    let mut surface = egui::Frame::new()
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
                        .begin(ui);
                    table_row(&mut surface.content_ui, columns, |cols| {
                        if let Some(id) = subject_link(&mut cols[0], actions, row, false, p) {
                            selected = Some((row.label.to_owned(), id));
                        }
                        for (col, (period, _)) in cols[1..].iter_mut().zip(PERIODS) {
                            grade_pills(
                                col,
                                row,
                                period,
                                missing_marks(book, period, row, using_preview),
                                false,
                                p,
                                &mut badge_text,
                            );
                        }
                    });
                    let response = surface.allocate_space(ui);
                    if ui.is_rect_visible(response.rect) {
                        let amount = ui.ctx().animate_bool_with_time(
                            response.id,
                            ui.rect_contains_pointer(response.rect),
                            0.16,
                        );
                        surface.frame.fill = egui::lerp(
                            egui::Rgba::from(background)..=egui::Rgba::from(p.high),
                            amount,
                        )
                        .into();
                        surface.paint(ui);
                    }
                }
                ui.set_clip_rect(viewport);
                header.paint(ui, ui.min_rect().bottom(), p);
            });
    } else {
        for row in &rows {
            egui::Frame::new()
                .fill(p.low)
                .corner_radius(32)
                .stroke(p.control_border())
                .inner_margin(20)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if let Some(id) = subject_link(ui, actions, row, true, p) {
                        selected = Some((row.label.to_owned(), id));
                    }
                    let mut has_marks = false;
                    for (period, title) in PERIODS {
                        if row.marks(period).next().is_some() {
                            has_marks = true;
                            ui.label(appearance::display(locale.text(title), 13.0).color(p.muted));
                            grade_pills(
                                ui,
                                row,
                                period,
                                missing_marks(book, period, row, using_preview),
                                true,
                                p,
                                &mut badge_text,
                            );
                        }
                    }
                    if !has_marks && !row.ambiguous(Period::Unknown) {
                        let message = if using_preview {
                            Message::SyncSyncing
                        } else if book.fresh() {
                            empty_mark_text(row)
                        } else {
                            Message::DataUnavailable
                        };
                        ui.label(RichText::new(locale.text(message)).color(p.muted));
                    }
                });
        }
    }
    selected
}

fn dashboard_reports<'a>(
    overview: &'a Overview,
    book: Option<&Gradebook>,
) -> [Option<&'a [Subject]>; 2] {
    let missing = book.map_or([true; 2], |book| {
        [book.first.is_err(), book.second.is_err()]
    });
    std::array::from_fn(|index| {
        overview.inline_grades[index]
            .as_deref()
            .filter(|subjects| missing[index] && !subjects.is_empty())
    })
}

/// Builds a sheet from the verified reports and fills only missing semesters
/// with dashboard data. Each report must identify the subject uniquely.
pub fn subject_with_dashboard(
    overview: &Overview,
    book: Option<&Gradebook>,
    label: &str,
) -> Option<Gradebook> {
    let dashboard = dashboard_reports(overview, book);
    if !dashboard
        .iter()
        .flatten()
        .any(|report| report.iter().any(|row| row.label == label))
    {
        return None;
    }
    let verified = book.map_or([None; 2], |book| {
        [book.first.as_deref().ok(), book.second.as_deref().ok()]
    });
    let [first, second] = [0, 1].map(|index| {
        let Some(report) = verified[index].or(dashboard[index]) else {
            return Some(Err(SessionError::IncompleteDashboard));
        };
        let mut rows = report.iter().filter(|subject| subject.label == label);
        let subject = rows.next();
        if rows.next().is_some() {
            return None;
        }
        Some(Ok(subject.into_iter().cloned().collect()))
    });
    Some(Gradebook::new(first?, second?))
}

/// Supplement unavailable reports with the selected student's dashboard.
pub fn dashboard_grades(
    ui: &mut egui::Ui,
    overview: &Overview,
    book: Option<&Gradebook>,
    cached: bool,
) -> Option<(String, egui::Id)> {
    let locale = Locale::current(ui.ctx());
    let p = Palette::current(ui.ctx());
    let missing = book.map_or([true; 2], |book| {
        [book.first.is_err(), book.second.is_err()]
    });
    let reports = dashboard_reports(overview, book);
    let mut selected = None;
    if reports.iter().any(Option::is_some) {
        let actions = ui.make_persistent_id("dashboard-subject-actions");
        ui.label(locale.text(Message::DashboardGradeReports));
        if cached {
            ui.label(locale.text(Message::SyncCached));
        }
        for (index, (report, (_, heading))) in reports.into_iter().zip(PERIODS).enumerate() {
            if let Some(subjects) = report {
                ui.label(appearance::display(locale.text(heading), 18.0));
                let other_report = book
                    .and_then(|book| {
                        if index == 0 {
                            book.second.as_deref().ok()
                        } else {
                            book.first.as_deref().ok()
                        }
                    })
                    .or(reports[1 - index]);
                let mut counts = BTreeMap::new();
                for subject in subjects {
                    *counts.entry(subject.label.as_str()).or_insert(0) += 1;
                }
                for subject in subjects {
                    let Some(count) = counts.remove(subject.label.as_str()) else {
                        continue;
                    };
                    let unique_across_reports = count == 1
                        && other_report.is_none_or(|rows| {
                            rows.iter()
                                .filter(|row| row.label == subject.label)
                                .nth(1)
                                .is_none()
                        });
                    egui::Frame::new()
                        .fill(p.low)
                        .corner_radius(20)
                        .inner_margin(12)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            if count > 1 {
                                ui.label(appearance::display(&subject.label, 16.0));
                                ui.label(
                                    RichText::new(locale.text(Message::UnverifiedData))
                                        .color(p.muted),
                                );
                            } else {
                                if unique_across_reports {
                                    let key = actions.with((index, &subject.label));
                                    let candidate =
                                        subject_button(ui, key, &subject.label, 16.0, p);
                                    if candidate.clicked() {
                                        selected = Some((subject.label.clone(), candidate.id));
                                    }
                                } else {
                                    ui.label(appearance::display(&subject.label, 16.0));
                                }
                                ui.horizontal_wrapped(|ui| {
                                    for mark in &subject.marks {
                                        regular_badge(ui, mark, p, true);
                                    }
                                });
                            }
                        });
                }
            }
        }
    } else if missing == [true; 2]
        && book.is_none_or(|book| book.unassigned.is_empty())
        && let Some(recent) = overview
            .recent_grades
            .as_ref()
            .filter(|rows| !rows.is_empty())
    {
        ui.label(appearance::display(
            locale.text(Message::RecentGrades),
            18.0,
        ));
        ui.label(locale.text(Message::DashboardRecentGrades));
        if cached || overview.has_cached_sections {
            ui.label(locale.text(Message::SyncCached));
        }
        for grade in recent {
            ui.horizontal_wrapped(|ui| {
                regular_badge(ui, &grade.mark, p, true);
                ui.add(egui::Label::new(appearance::display(&grade.subject, 16.0)).wrap());
            });
        }
    }
    selected
}

pub(crate) fn subject_button(
    ui: &mut egui::Ui,
    key: egui::Id,
    label: &str,
    size: f32,
    p: Palette,
) -> egui::Response {
    let response = ui
        .scope_builder(egui::UiBuilder::new().id(key), |ui| {
            ui.add(
                egui::Button::new(appearance::display(label, size).color(p.primary))
                    .frame(false)
                    .wrap()
                    .min_size(egui::vec2(0.0, 48.0)),
            )
        })
        .inner;
    style_subject_action(ui, &response, label, p);
    response
}

fn style_subject_action(ui: &egui::Ui, response: &egui::Response, label: &str, p: Palette) {
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, response.enabled(), label)
    });
    if response.gained_focus() && !ui.clip_rect().contains_rect(response.rect) {
        response.scroll_to_me(None);
    }
    if response.has_focus() && ui.is_rect_visible(response.rect) {
        ui.painter().rect_stroke(
            response.rect.expand2(egui::vec2(3.0, 0.0)),
            12.0,
            Stroke::new(2.0_f32, p.primary),
            egui::StrokeKind::Inside,
        );
    }
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_has_popup(egui::accesskit::HasPopup::Dialog);
    });
}

fn subject_link(
    ui: &mut egui::Ui,
    actions: egui::Id,
    row: &SubjectRow<'_>,
    compact: bool,
    p: Palette,
) -> Option<egui::Id> {
    let locale = Locale::current(ui.ctx());
    let mut opened = None;
    if row.ambiguous(Period::Unknown) {
        ui.label(appearance::display(row.label, 16.0));
        ui.label(RichText::new(locale.text(Message::UnverifiedData)).color(p.muted));
    } else {
        let key = actions.with(row.label);
        let size = if compact { 20.0 } else { 16.0 };
        let scale_label = if row.uses_descriptors() {
            Some((Message::ScaleDescriptors, Message::ScaleDescriptorsAria))
        } else if row.uses_qualifiers() {
            Some((Message::ScaleQualifiers, Message::ScaleQualifiersAria))
        } else {
            None
        };
        let response = if let Some((name, hint)) = scale_label {
            let action = ui
                .scope_builder(
                    egui::UiBuilder::new().id(key).sense(egui::Sense::click()),
                    |ui| {
                        ui.set_min_height(48.0);
                        ui.spacing_mut().item_spacing.y = 3.0;
                        ui.add(
                            egui::Label::new(appearance::display(row.label, size).color(p.primary))
                                .wrap()
                                .selectable(false),
                        );
                        let text = ui.painter().layout_no_wrap(
                            locale.text(name).to_owned(),
                            egui::FontId::new(11.0, egui::FontFamily::Name("display".into())),
                            p.muted,
                        );
                        let (rect, chip) = ui.allocate_exact_size(
                            text.size() + egui::vec2(16.0, 4.0),
                            egui::Sense::hover(),
                        );
                        ui.painter().rect(
                            rect,
                            12,
                            p.high,
                            Stroke::new(1.0_f32, p.divider),
                            egui::StrokeKind::Inside,
                        );
                        ui.painter()
                            .galley(rect.center() - text.size() * 0.5, text, p.muted);
                        let hint = locale.text(hint);
                        chip.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::WidgetType::Label, true, hint)
                        });
                        chip.on_hover_text(hint);
                    },
                )
                .response;
            style_subject_action(ui, &action, row.label, p);
            action
        } else {
            subject_button(ui, key, row.label, size, p)
        };
        if response.clicked() {
            opened = Some(response.id);
        }
    }
    if !row.ambiguous(Period::Unknown)
        && let Some(teacher) = row.teacher()
    {
        ui.label(RichText::new(teacher).color(p.muted).size(14.0));
    }
    opened
}

fn empty_mark_text(row: &SubjectRow<'_>) -> Message {
    if row.uses_descriptors() {
        Message::NoDescriptorsYet
    } else if row.uses_qualifiers() {
        Message::NoQualifiersYet
    } else {
        Message::NoMarksYet
    }
}

fn missing_marks(
    book: &Gradebook,
    period: Period,
    row: &SubjectRow<'_>,
    using_preview: bool,
) -> Message {
    match period {
        _ if row.ambiguous(period) => Message::UnverifiedData,
        Period::First if using_preview && book.first.is_err() => Message::SyncSyncing,
        Period::Second if using_preview && book.second.is_err() => Message::SyncSyncing,
        Period::Unknown if using_preview => Message::SyncSyncing,
        Period::First if book.first.is_err() => Message::ReportFirstUnavailable,
        Period::Second if book.second.is_err() => Message::ReportSecondUnavailable,
        Period::Unknown if book.first.is_err() || book.second.is_err() => Message::DataUnavailable,
        _ => empty_mark_text(row),
    }
}

fn grade_pills<'a>(
    ui: &mut egui::Ui,
    row: &'a SubjectRow<'_>,
    period: Period,
    missing: Message,
    dates: bool,
    p: Palette,
    badge_text: &mut BadgeText<'a>,
) {
    let locale = Locale::current(ui.ctx());
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), 0.0),
        egui::Layout::left_to_right(egui::Align::Min).with_main_wrap(true),
        |ui| {
            ui.spacing_mut().item_spacing = if dates {
                egui::Vec2::splat(10.0)
            } else {
                egui::Vec2::splat(6.0)
            };
            let mut marks = row.marks(period).peekable();
            if marks.peek().is_none() {
                let message = locale.text(missing);
                let dash = ui
                    .label(RichText::new("—").color(p.muted))
                    .on_hover_text(message);
                dash.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Label, true, message)
                });
            }
            for mark in marks {
                grade_badge(ui, mark, p, REGULAR_BADGE, dates, None, Some(badge_text));
            }
        },
    );
}

pub fn badge(ui: &mut egui::Ui, mark: &RecordedMark, p: Palette) {
    regular_badge(ui, mark, p, false);
}

const REGULAR_BADGE: (egui::Vec2, f32) = (egui::Vec2::splat(40.0), 18.0);
const LARGE_BADGE: (egui::Vec2, f32) = (egui::vec2(64.0, 60.0), 34.0);

/// Shared only within this render of one grade table. Geometry depends on
/// the label, font size and column width, and paint supplies the badge color.
struct BadgeText<'a> {
    locale: Locale,
    dark: bool,
    grades: HashMap<(&'a str, u32, u32), Arc<egui::Galley>>,
    thesis: Option<Arc<egui::Galley>>,
    dates: HashMap<LocalDate, Arc<egui::Galley>>,
}

impl BadgeText<'_> {
    fn new(ctx: &egui::Context) -> Self {
        Self {
            locale: Locale::current(ctx),
            dark: ctx.theme() == egui::Theme::Dark,
            grades: HashMap::new(),
            thesis: None,
            dates: HashMap::new(),
        }
    }
}

fn regular_badge(ui: &mut egui::Ui, mark: &RecordedMark, p: Palette, with_date: bool) {
    grade_badge(ui, mark, p, REGULAR_BADGE, with_date, None, None);
}

pub fn large_badge(ui: &mut egui::Ui, mark: &RecordedMark, p: Palette) {
    grade_badge(ui, mark, p, LARGE_BADGE, false, None, None);
}

fn grade_badge<'a>(
    ui: &mut egui::Ui,
    mark: &'a RecordedMark,
    p: Palette,
    size: (egui::Vec2, f32),
    with_date: bool,
    disclosure: Option<(egui::Id, bool)>,
    mut badge_text: Option<&mut BadgeText<'a>>,
) -> bool {
    let (min_size, font_size) = size;
    let (locale, dark) = badge_text.as_deref().map_or_else(
        || {
            (
                Locale::current(ui.ctx()),
                ui.ctx().theme() == egui::Theme::Dark,
            )
        },
        |cache| (cache.locale, cache.dark),
    );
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
    let qualifier = match mark.value {
        Grade::Qualitative(qualifier) => Some(locale.text(match qualifier {
            Qualifier::VeryGood => Message::QualifierVeryGood,
            Qualifier::Good => Message::QualifierGood,
            Qualifier::Sufficient => Message::QualifierSufficient,
            Qualifier::Insufficient => Message::QualifierInsufficient,
        })),
        _ => None,
    };
    let label = qualifier.unwrap_or(&mark.label);
    let (padding, font_size) = match (qualifier.is_some(), font_size) {
        (true, 34.0) => (16.0, 18.0),
        (true, size) => (12.0, size - 4.0),
        (false, size) => (8.0, size),
    };
    let font = |size| egui::FontId::new(size, egui::FontFamily::Name("display".into()));
    let tag = mark.thesis.then(|| {
        let layout = || {
            ui.painter().layout_no_wrap(
                locale.text(Message::ThesisBadge).to_uppercase(),
                font(10.4),
                Color32::PLACEHOLDER,
            )
        };
        match &mut badge_text {
            Some(cache) => cache.thesis.get_or_insert_with(layout).clone(),
            None => layout(),
        }
    });
    let tag_width = tag.as_ref().map_or(0.0, |tag| tag.size().x + 5.0);
    let control_padding = if disclosure.is_some() { 8.0 } else { 0.0 };
    let wrap = (ui.max_rect().width() - 2.0 * padding - tag_width - control_padding).max(1.0);
    let layout = || {
        ui.painter().layout(
            label.to_owned(),
            font(font_size),
            Color32::PLACEHOLDER,
            wrap,
        )
    };
    let text = match &mut badge_text {
        Some(cache) => cache
            .grades
            .entry((label, font_size.to_bits(), wrap.to_bits()))
            .or_insert_with(layout)
            .clone(),
        None => layout(),
    };
    let content_width = text.size().x + tag_width;
    let badge_size = egui::vec2(content_width + 2.0 * padding, text.size().y + 8.0).max(min_size);
    let date = mark.date.filter(|_| with_date).map(|day| {
        let layout = || {
            ui.painter().layout_no_wrap(
                locale.short_date(day),
                egui::FontId::proportional(11.0),
                Color32::PLACEHOLDER,
            )
        };
        match &mut badge_text {
            Some(cache) => cache.dates.entry(day).or_insert_with(layout).clone(),
            None => layout(),
        }
    });
    let date_size = date.as_ref().map_or(egui::Vec2::ZERO, |date| date.size());
    let mut caption_size = date_size;
    if disclosure.is_some() {
        caption_size = egui::vec2(date_size.x + 14.0, date_size.y.max(14.0));
    }
    let mut item_size = egui::vec2(
        badge_size.x.max(caption_size.x),
        badge_size.y
            + if caption_size.y > 0.0 {
                3.0 + caption_size.y
            } else {
                0.0
            },
    );
    if disclosure.is_some() {
        item_size = item_size.max(egui::Vec2::splat(48.0)) + egui::vec2(control_padding, 6.0);
    }
    let (rect, response) = if let Some((id, _)) = disclosure {
        let (_, rect) = ui.allocate_space(item_size);
        let response = ui
            .interact(rect, id, egui::Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        (rect, response)
    } else {
        ui.allocate_exact_size(item_size, egui::Sense::hover())
    };
    let describe = || {
        let mut spoken = if mark.thesis || matches!(mark.value, Grade::Numeric(_)) {
            let message = if mark.thesis {
                Message::ThesisMark
            } else {
                Message::NumericMark
            };
            locale.format(message, &[("mark", label.to_owned())])
        } else {
            label.to_owned()
        };
        if let Some(day) = mark.date {
            spoken.push_str(", ");
            spoken.push_str(&locale.long_date(day));
        }
        spoken
    };
    let clicked = response.clicked();
    if let Some((id, expanded)) = disclosure {
        response.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::WidgetType::Button,
                response.enabled(),
                format!(
                    "{} · {}",
                    describe(),
                    locale.text(Message::SubjectAssessmentDetails)
                ),
            )
        });
        ui.ctx()
            .accesskit_node_builder(id, |node| node.set_expanded(expanded));
        if clicked {
            response.request_focus();
        }
        if response.gained_focus() && !ui.clip_rect().contains_rect(rect) {
            response.scroll_to_me(None);
        }
    } else {
        response
            .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, describe()));
    }
    if !ui.is_rect_visible(rect) {
        return clicked;
    }
    let painter = ui.painter();
    let inset = if let Some((id, expanded)) = disclosure {
        let amount = motion::selection(ui.ctx(), id.with("expanded"), expanded, motion::EFFECTS)
            .clamp(0.0, 1.0);
        let base = if response.hovered() {
            p.high
        } else {
            Color32::TRANSPARENT
        };
        let border = if response.has_focus() {
            Stroke::new(2.0_f32, p.primary)
        } else {
            Stroke::NONE
        };
        painter.rect(
            rect,
            14,
            base.lerp_to_gamma(p.secondary_container, amount),
            border,
            egui::StrokeKind::Inside,
        );
        3.0
    } else {
        0.0
    };
    let badge = egui::Rect::from_center_size(
        rect.center_top() + egui::vec2(0.0, badge_size.y * 0.5 + inset),
        badge_size,
    );
    painter.rect(badge, radius, background, outline, egui::StrokeKind::Inside);
    let text_left = badge.center() - egui::vec2(content_width * 0.5, 0.0);
    if let Some(tag) = tag {
        painter.galley(
            text_left - egui::vec2(0.0, tag.size().y * 0.5),
            tag,
            foreground,
        );
    }
    painter.galley(
        text_left + egui::vec2(tag_width, -text.size().y * 0.5),
        text,
        foreground,
    );
    let caption = badge.center_bottom() + egui::vec2(-caption_size.x * 0.5, 3.0);
    if let Some(date) = date {
        painter.galley(
            caption + egui::vec2(0.0, (caption_size.y - date_size.y) * 0.5),
            date,
            p.muted,
        );
    }
    if let Some((id, expanded)) = disclosure {
        let progress =
            motion::selection(ui.ctx(), id.with("chevron"), expanded, motion::FAST_SPATIAL);
        let angle = std::f32::consts::PI * progress;
        let rotation = egui::emath::Rot2::from_angle(angle);
        let center = caption + egui::vec2(date_size.x + 7.0, caption_size.y * 0.5);
        painter.add(egui::Shape::line(
            [(-4.0, -2.0), (0.0, 2.0), (4.0, -2.0)]
                .map(|(x, y)| center + rotation * egui::vec2(x, y))
                .to_vec(),
            Stroke::new(1.5_f32, p.primary),
        ));
        response.on_hover_text(locale.text(Message::SubjectAssessmentDetails));
    } else {
        response.on_hover_ui(|ui| {
            ui.set_max_width(ui.spacing().tooltip_width);
            ui.label(describe());
        });
    }
    clicked
}

#[derive(Clone, Default)]
struct AssessmentDisclosure {
    mark: Option<egui::Id>,
    open: bool,
    springs: Option<[Spring; 2]>,
}

fn assessment_marks(ui: &mut egui::Ui, id: egui::Id, marks: &[&RecordedMark], p: Palette) {
    let action_id = |mark: &RecordedMark| {
        // Report rows can reuse positional mark IDs after a sync.
        mark.assessment
            .as_deref()
            .filter(|topic| !topic.trim().is_empty())
            .map(|topic| id.with((&mark.id, &mark.label, mark.date, mark.thesis, topic)))
    };
    let mut state = ui
        .ctx()
        .data(|data| data.get_temp::<AssessmentDisclosure>(id))
        .unwrap_or_default();
    if let Some(selected) = state.mark
        && !marks.iter().any(|mark| action_id(mark) == Some(selected))
    {
        state = AssessmentDisclosure::default();
    }
    if !marks.is_empty() {
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), 0.0),
            egui::Layout::left_to_right(egui::Align::Min).with_main_wrap(true),
            |ui| {
                ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
                for mark in marks {
                    let action = action_id(mark)
                        .map(|mark_id| (mark_id, state.open && state.mark == Some(mark_id)));
                    let clicked = grade_badge(ui, mark, p, REGULAR_BADGE, true, action, None);
                    if clicked && let Some((mark_id, expanded)) = action {
                        state.open = !expanded;
                        if state.mark != Some(mark_id)
                            && let Some([_, effects]) = &mut state.springs
                        {
                            *effects = Spring::new(ui.input(|input| input.time), false);
                        }
                        state.mark = Some(mark_id);
                    }
                }
            },
        );
    }
    if let Some(mark_id) = state.mark
        && let Some(mark) = marks.iter().find(|mark| action_id(mark) == Some(mark_id))
    {
        let now = ui.input(|input| input.time);
        let [geometry, effects] = state
            .springs
            .get_or_insert_with(|| [Spring::new(now, false); 2]);
        let progress = geometry
            .sample(now, state.open, motion::SPATIAL)
            .clamp(0.0, 1.0);
        let opacity = effects
            .sample(now, state.open, motion::EFFECTS)
            .clamp(0.0, 1.0);
        if geometry.moving() || effects.moving() {
            ui.ctx().request_repaint();
        } else if !state.open {
            state.mark = None;
        }
        if progress > 0.0
            && let Some(topic) = &mark.assessment
        {
            assessment_card(ui, mark.date, topic, progress, opacity, p);
        }
    }
    ui.ctx().data_mut(|data| data.insert_temp(id, state));
}

fn assessment_card(
    ui: &mut egui::Ui,
    date: Option<LocalDate>,
    topic: &str,
    progress: f32,
    opacity: f32,
    p: Palette,
) {
    let locale = Locale::current(ui.ctx());
    let width = ui.available_width();
    let body = ui.painter().layout(
        topic.to_owned(),
        egui::FontId::proportional(15.0),
        p.text,
        (width - 28.0).max(1.0),
    );
    let date_text = date.map(|date| locale.long_date(date));
    let header = date_text.as_ref().map(|date| {
        ui.painter()
            .layout_no_wrap(date.clone(), egui::FontId::proportional(12.0), p.primary)
    });
    let heading_height = header.as_ref().map_or(0.0, |header| header.size().y + 4.0);
    let full_height = 24.0 + heading_height + body.size().y;
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(width, (full_height * progress).round()),
        egui::Sense::hover(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Label,
            true,
            date_text
                .as_ref()
                .map_or_else(|| topic.to_owned(), |date| format!("{date}, {topic}")),
        )
    });
    if ui.is_rect_visible(rect) {
        let mut painter = ui.painter_at(rect);
        painter.multiply_opacity(opacity);
        let full_rect = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), full_height));
        painter.rect(
            full_rect,
            18,
            p.high,
            p.control_border(),
            egui::StrokeKind::Inside,
        );
        let start = rect.min + egui::vec2(14.0, 12.0);
        if let Some(header) = header {
            painter.galley(start, header, p.primary);
        }
        painter.galley(start + egui::vec2(0.0, heading_height), body, p.text);
    }
}

#[derive(Default)]
pub struct DetailSources<'a> {
    pub overview: Option<&'a Overview>,
    pub timetable: Option<&'a Timetable>,
    pub overview_pending: bool,
    pub timetable_pending: bool,
    pub cached: bool,
    pub dashboard_grades: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetailEvent {
    Showing,
    ClosingForHomework,
    Closed,
}

pub fn details(
    ctx: &egui::Context,
    student: &str,
    label: &str,
    book: &Gradebook,
    data: DetailSources<'_>,
    motion: &mut ModalMotion,
) -> DetailEvent {
    let opening = motion.opening();
    let now = ctx.input(|input| input.time);
    let frame = motion.sample(now);
    if motion.closing() && frame.opacity < 0.002 {
        return DetailEvent::Closed;
    }
    let locale = Locale::current(ctx);
    let mut reports = [None; 3];
    for (report, output) in book.subjects_by_period().into_iter().zip(&mut reports) {
        let mut matches = report
            .unwrap_or_default()
            .iter()
            .filter(|subject| subject.label == label);
        *output = matches.next();
        if matches.next().is_some() {
            return DetailEvent::Closed;
        }
    }
    if reports.iter().all(Option::is_none) {
        return DetailEvent::Closed;
    }
    let row = &SubjectRow {
        label,
        reports,
        ambiguous_reports: [false; 3],
    };
    let subject = [row.combined()];
    let attendance = data.overview.map(|data| {
        [
            data.attendance.for_period(Period::First),
            data.attendance.for_period(Period::Second),
            data.attendance.for_period(Period::Unknown),
        ]
    });
    let sources = SubjectSources {
        student,
        current_period: data
            .overview
            .map_or(Period::Unknown, |data| data.current_period),
        subjects: &subject,
        homework: data.overview.and_then(|data| data.homework.as_deref()),
        timetable: data.timetable,
        attendance: attendance
            .as_ref()
            .map(|[first, second, unknown]| [first, second, unknown]),
    };
    let Some(details) = sources.details(student, label) else {
        return DetailEvent::Closed;
    };
    let bounds = ctx.content_rect();
    let width = bounds.width().min(560.0);
    let padding = if bounds.width() < 600.0 { 16 } else { 24 };
    let p = Palette::current(ctx);
    let id = egui::Id::new(("subject-details", student, label));
    if opening {
        ctx.data_mut(|data| {
            for (period, _) in PERIODS {
                data.remove::<AssessmentDisclosure>(id.with(period));
            }
        });
    }
    if frame.moving {
        ctx.request_repaint();
    }
    // Keep the surface connected to the window edge even at the spring's peak.
    let offset = egui::vec2(
        f32::from(padding) * (1.0 - frame.position).clamp(0.0, 1.0),
        0.0,
    );
    let modal = egui::Modal::new(id)
        .area(
            egui::Modal::default_area(id)
                .default_size(egui::vec2(width, bounds.height()))
                .anchor(egui::Align2::RIGHT_TOP, offset)
                .constrain(offset.x == 0.0)
                .fade_in(false),
        )
        .backdrop_color(Color32::from_black_alpha(82).gamma_multiply(frame.opacity))
        .frame(
            egui::Frame::new()
                .fill(p.low.gamma_multiply(frame.opacity))
                .inner_margin(padding),
        )
        .show(ctx, |ui| {
            ui.set_width(width - 2.0 * f32::from(padding));
            ui.set_height(bounds.height() - 2.0 * f32::from(padding));
            ui.multiply_opacity(frame.opacity);
            let close = ui
                .horizontal_top(|ui| {
                    let available = ui.available_width() - 48.0 - ui.spacing().item_spacing.x;
                    ui.allocate_ui_with_layout(
                        egui::vec2(available, 0.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_width(available);
                            ui.label(locale.text(Message::SubjectDetails));
                            ui.add(egui::Label::new(appearance::display(label, 28.0)).wrap());
                            if let Some(teacher) = &details.subject.teacher {
                                ui.add(
                                    egui::Label::new(RichText::new(teacher).color(p.muted)).wrap(),
                                );
                            }
                        },
                    );
                    let close_label = locale.text(Message::SubjectClose);
                    let close = ui
                        .add(
                            egui::Button::new(RichText::new("×").size(24.0).color(p.muted))
                                .frame(false)
                                .min_size(egui::Vec2::splat(48.0)),
                        )
                        .on_hover_text(close_label);
                    close.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, close_label)
                    });
                    if opening {
                        close.request_focus();
                    }
                    close.clicked()
                })
                .inner;
            ui.spacing_mut().scroll = appearance::content_scroll_style();
            let mut scrolling = egui::ScrollArea::vertical();
            if opening {
                scrolling = scrolling.vertical_scroll_offset(0.0);
            }
            let mut open_homework = false;
            scrolling.show(ui, |ui| {
                ui.add_space(12.0);
                ui.label(RichText::new(locale.text(Message::SubjectCoverage)).color(p.muted));
                if data.cached {
                    ui.label(RichText::new(locale.text(Message::SubjectCached)).color(p.muted));
                }
                if data.dashboard_grades {
                    ui.label(
                        RichText::new(locale.text(Message::DashboardGradeReports)).color(p.muted),
                    );
                }
                if details
                    .homework
                    .as_ref()
                    .is_some_and(|tasks| !tasks.is_empty())
                {
                    ui.add_space(4.0);
                    let action = ui.add_enabled(
                        !motion.closing(),
                        appearance::pill(
                            appearance::display(locale.text(Message::SubjectHomeworkOpen), 14.0)
                                .color(p.on_secondary_container),
                            p.secondary_container,
                            24,
                        )
                        .stroke(p.control_border())
                        .min_size(egui::vec2(256.0, 48.0)),
                    );
                    if action.gained_focus() && !ui.clip_rect().contains_rect(action.rect) {
                        action.scroll_to_me(None);
                    }
                    open_homework = action.clicked();
                }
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
                for ((period, title), report) in PERIODS.into_iter().zip(reports) {
                    section(ui, title, |ui| {
                        if period != Period::Unknown
                            && let Some(average) = report.and_then(|report| report.reported_average)
                        {
                            let value =
                                locale.decimal(format!("{}.{:02}", average / 100, average % 100));
                            ui.label(
                                locale.format(Message::SubjectReportedAverage, &[("value", value)]),
                            );
                        }
                        let marks: Vec<_> = details.marks(period).collect();
                        if marks.is_empty() {
                            ui.label(locale.text(missing_marks(book, period, row, false)));
                        }
                        assessment_marks(ui, id.with(period), &marks, p);
                    });
                }
                section(ui, Message::TabAbsences, |ui| {
                    let records = details.absences.as_deref().unwrap_or_default();
                    if let Some(counts) = &details.absence_counts {
                        ui.label(locale.format(
                            Message::AttendanceCounts,
                            &[
                                ("excused", counts.excused.to_string()),
                                ("unexcused", counts.unexcused.to_string()),
                            ],
                        ));
                    } else if records.is_empty() {
                        ui.label(locale.text(overview_status(&data)));
                    } else {
                        known_absence_counts(ui, records, locale, p);
                    }
                    for record in records {
                        crate::attendance_view::row(ui, record, p);
                    }
                });
                subject_schedule(ui, details, &data, crate::today(), p);
            });
            (close, open_homework)
        });
    let (close, homework) = modal.inner;
    if close || homework || modal.should_close() {
        motion.close(now);
        ctx.request_repaint();
    }
    if homework {
        DetailEvent::ClosingForHomework
    } else {
        DetailEvent::Showing
    }
}

fn known_absence_counts(ui: &mut egui::Ui, records: &[&Absence], locale: Locale, p: Palette) {
    let [mut excused, mut unexcused, mut unknown] = [0; 3];
    for record in records {
        match record.status {
            Status::Excused => excused += 1,
            Status::Unexcused => unexcused += 1,
            Status::Unknown => unknown += 1,
        }
    }
    ui.label(RichText::new(locale.text(Message::SubjectKnownAbsences)).color(p.muted));
    ui.label(locale.format(
        Message::SubjectKnownAbsenceCounts,
        &[
            ("excused", excused.to_string()),
            ("unexcused", unexcused.to_string()),
            ("unknown", unknown.to_string()),
        ],
    ));
}

fn overview_status(data: &DetailSources<'_>) -> Message {
    if data.overview_pending {
        Message::SyncSyncing
    } else {
        Message::SubjectUnavailable
    }
}

fn subject_schedule(
    ui: &mut egui::Ui,
    details: SubjectDetails<'_>,
    data: &DetailSources<'_>,
    today: LocalDate,
    p: Palette,
) {
    let locale = Locale::current(ui.ctx());
    section(ui, Message::TabHomework, |ui| match details.homework {
        Some(tasks) if tasks.is_empty() => {
            ui.label(locale.text(Message::SubjectHomeworkEmpty));
        }
        Some(mut tasks) => {
            crate::home_view::sort_homework(&mut tasks, today);
            for task in tasks {
                crate::home_view::task_row(ui, task, today, p, false);
            }
        }
        None => {
            ui.label(locale.text(overview_status(data)));
        }
    });
    section(ui, Message::TabTimetable, |ui| {
        let (Some(timetable), Some(lessons)) = (data.timetable, details.lessons) else {
            let status = if data.timetable_pending {
                Message::ScheduleLoading
            } else {
                Message::SubjectUnavailable
            };
            ui.label(locale.text(status));
            return;
        };
        let (start, end) = timetable.coverage().bounds();
        ui.label(
            RichText::new(locale.format(
                Message::SubjectWeekCoverage,
                &[
                    ("start", locale.short_date(start)),
                    ("end", locale.short_date(end)),
                ],
            ))
            .color(p.muted),
        );
        if lessons.is_empty() {
            ui.label(locale.text(Message::SubjectWeekEmpty));
        }
        for lesson in lessons {
            ui.label(format!(
                "{} · {}",
                locale.long_date(lesson.day),
                crate::schedule_view::hour(lesson.start_minute)
            ));
            if let Some(room) = &lesson.room {
                ui.label(locale.format(Message::RoomPrefix, &[("room", room.clone())]));
            }
            if let Some(teacher) = &lesson.teacher {
                ui.add(egui::Label::new(RichText::new(teacher).color(p.muted)).wrap());
            }
        }
    });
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

    #[test]
    fn offscreen_badges_preserve_layout_and_accessible_text_without_painting() {
        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        Locale::En.apply(&ctx);
        ctx.enable_accesskit();
        let mark = |value: u16| RecordedMark {
            id: value.to_string(),
            value: Grade::Numeric(value * 100),
            label: value.to_string(),
            period: Period::First,
            date: Some("2026-11-24".parse().unwrap()),
            thesis: false,
            assessment: None,
        };
        let mut reserved = 0.0;
        let output = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let mut clip = ui.clip_rect();
                clip.max.y = 120.0;
                ui.set_clip_rect(clip);
                let p = Palette::current(ctx);
                badge(ui, &mark(9), p);
                ui.add_space(200.0);
                let before = ui.cursor().top();
                badge(ui, &mark(7), p);
                reserved = ui.cursor().top() - before;
            });
        });
        let painted = |label| {
            output.shapes.iter().any(|item| {
                matches!(
                    &item.shape, egui::Shape::Text(text) if text.galley.job.text == label
                )
            })
        };
        assert!(painted("9"));
        assert!(!painted("7"));
        assert!(reserved >= 40.0);
        let update = output.platform_output.accesskit_update.unwrap();
        assert!(
            update
                .nodes
                .iter()
                .any(|(_, node)| { node.value() == Some("Grade 7, Tuesday, 24 November") })
        );
    }

    #[test]
    fn wide_grade_headers_stay_at_the_viewport_edge_until_the_table_ends() {
        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        Locale::En.apply(&ctx);
        ctx.enable_accesskit();
        let book = Gradebook::new(
            Ok((1..=12)
                .map(|index| {
                    subject(
                        &format!("Synthetic subject {index:02}"),
                        "Teacher",
                        Period::First,
                    )
                })
                .collect()),
            Ok(vec![]),
        );
        let frame = |offset| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1000.0, 318.0),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        egui::ScrollArea::vertical()
                            .vertical_scroll_offset(offset)
                            .show(ui, |ui| {
                                grades(ui, &book, false);
                                ui.add_space(1000.0);
                            });
                    });
                },
            )
        };
        let visible_header = |frame: &egui::FullOutput| {
            frame.shapes.iter().find_map(|item| match &item.shape {
                egui::Shape::Text(text)
                    if text.galley.job.text == Locale::En.text(Message::Semester1Marks)
                        && item.clip_rect.contains(text.pos) =>
                {
                    Some((text.pos, item.clip_rect.top()))
                }
                _ => None,
            })
        };
        let (top, _) = visible_header(&frame(0.0)).unwrap();
        let output = frame(245.0);
        let (scrolled, clip_top) =
            visible_header(&output).expect("semester heading must stay visible");
        assert!((scrolled.x - top.x).abs() < 0.5);
        assert!((scrolled.y - clip_top - 12.0).abs() < 0.5);
        assert_eq!(visible_header(&frame(435.0)).unwrap().0, scrolled);
        let tree = output.platform_output.accesskit_update.unwrap();
        let headers: Vec<_> = tree
            .nodes
            .iter()
            .filter(|(_, node)| node.role() == egui::accesskit::Role::ColumnHeader)
            .collect();
        assert_eq!(headers.len(), 4);
        let (_, first) = headers
            .iter()
            .find(|(_, node)| node.label() == Some(Locale::En.text(Message::Semester1Marks)))
            .unwrap();
        assert!((first.bounds().unwrap().y0 - f64::from(scrolled.y)).abs() < 0.5);
        assert!(visible_header(&frame(1230.0)).is_none());
    }

    #[test]
    fn cached_badge_text_wraps_to_each_columns_width() {
        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        let mark = RecordedMark {
            id: "synthetic".into(),
            value: Grade::Other,
            label: "Synthetic descriptor text".into(),
            date: None,
            period: Period::First,
            thesis: false,
            assessment: None,
        };
        let mut badge_text = BadgeText::new(&ctx);
        let output = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let p = Palette::current(ctx);
                for width in [240.0, 96.0, 240.0] {
                    ui.allocate_ui_with_layout(
                        egui::vec2(width, 0.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_width(width);
                            grade_badge(
                                ui,
                                &mark,
                                p,
                                REGULAR_BADGE,
                                false,
                                None,
                                Some(&mut badge_text),
                            );
                        },
                    );
                }
            });
        });
        let rows: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.job.text == mark.label => {
                    Some(text.galley.rows.len())
                }
                _ => None,
            })
            .collect();
        assert_eq!(badge_text.grades.len(), 2);
        assert_eq!(rows[0], 1);
        assert!(rows[1] > 1);
        assert_eq!(rows[2], 1);
    }

    #[test]
    fn assessment_topics_are_accessible_on_demand_and_follow_verified_marks() {
        use egui::accesskit::{Action, ActionRequest, Role};

        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        Locale::En.apply(&ctx);
        ctx.enable_accesskit();
        let label = "Synthetic mathematics";
        let mut first = subject(label, "Synthetic teacher", Period::First);
        let mut plain = first.marks[0].clone();
        plain.id = "2".into();
        plain.label = "8".into();
        plain.value = Grade::Numeric(800);
        plain.date = Some("2026-10-21".parse().unwrap());
        first.marks.push(plain);
        let topic = "Synthetic assessment topic";
        first.marks[0].assessment = Some(topic.into());
        let mut revised = first.clone();
        revised.marks[0].assessment = Some("A different assessment topic".into());
        let book = Gradebook::new(Ok(vec![first]), Ok(vec![]));
        let refreshed = Gradebook::new(Ok(vec![revised]), Ok(vec![]));
        let mut motion = ModalMotion::default();
        let mut draw = |time, events, book| {
            ctx.run(
                egui::RawInput {
                    time: Some(time),
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1000.0, 800.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    details(
                        ctx,
                        "synthetic",
                        label,
                        book,
                        DetailSources::default(),
                        &mut motion,
                    );
                },
            )
        };
        let painted = |frame: &egui::FullOutput, label: &str| {
            frame.shapes.iter().any(|item| {
                matches!(
                    &item.shape, egui::Shape::Text(text) if text.galley.job.text == label
                )
            })
        };
        draw(0.0, vec![], &book);
        let settled = draw(0.3, vec![], &book);
        assert!(!painted(&settled, topic));
        assert!(painted(&settled, "21 Oct"));
        let tree = settled.platform_output.accesskit_update.unwrap();
        let (mark, node) = tree
            .nodes
            .iter()
            .find(|(_, node)| {
                node.role() == Role::Button && node.label() == Some("Grade 9 · Assessment details")
            })
            .unwrap();
        assert_eq!(node.is_expanded(), Some(false));
        let bounds = node.bounds().unwrap();
        assert!(bounds.height() >= 48.0 && bounds.width() >= 48.0);
        assert!(!tree.nodes.iter().any(|(_, node)| {
            node.role() == Role::Button
                && node.label().is_some_and(|label| label.contains("Grade 8"))
        }));

        let activate = || {
            vec![egui::Event::AccessKitActionRequest(ActionRequest {
                action: Action::Click,
                target: *mark,
                data: None,
            })]
        };
        draw(0.4, activate(), &book);
        let opened = draw(0.7, vec![], &book);
        assert!(painted(&opened, topic));
        draw(
            0.8,
            vec![egui::Event::Key {
                key: egui::Key::Space,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            &book,
        );
        assert!(!painted(&draw(1.2, vec![], &book), topic));
        draw(1.3, activate(), &book);
        assert!(painted(&draw(1.7, vec![], &book), topic));
        let updated = draw(1.8, vec![], &refreshed);
        assert!(!painted(&updated, topic));
        assert!(!painted(&updated, "A different assessment topic"));
    }

    #[test]
    fn subject_details_labels_partial_absence_counts_and_preserves_unknown_status() {
        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        Locale::En.apply(&ctx);
        let records = [
            ("1", Status::Excused),
            ("2", Status::Unexcused),
            ("3", Status::Unknown),
            ("4", Status::Unknown),
        ]
        .map(|(id, status)| Absence {
            id: id.into(),
            subject: "Synthetic mathematics".into(),
            date: "2026-10-19".parse().unwrap(),
            lesson_number: None,
            lesson_time: None,
            period: Period::Unknown,
            status,
        });
        let output = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                known_absence_counts(ui, &records.each_ref(), Locale::En, Palette::current(ctx));
            });
        });
        let text: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|item| match &item.shape {
                egui::Shape::Text(text) => Some(text.galley.job.text.as_str()),
                _ => None,
            })
            .collect();
        assert!(text.contains(&"Absences in available records"));
        assert!(text.contains(&"Excused: 1 · Unexcused: 1 · Unclassified: 2"));
    }

    #[test]
    fn dashboard_keeps_available_marks_visible_when_reports_cannot_load() {
        use open_sime_native::portal::{client::OverviewDocuments, documents::Documents};
        let mut overview = Documents
            .overview(include_str!(
                "../../../android/app/src/test/resources/fixtures/portal/dashboard_student_a_sanitized.html"
            ))
            .unwrap()
            .data;
        let render = |overview: &Overview, book: Option<&Gradebook>, cached| {
            let ctx = egui::Context::default();
            appearance::apply(&ctx);
            ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default()
                    .show(ctx, |ui| dashboard_grades(ui, overview, book, cached));
            })
            .shapes
            .into_iter()
            .filter_map(|item| match item.shape {
                egui::Shape::Text(text) => Some(text.galley.job.text.clone()),
                _ => None,
            })
            .collect::<Vec<_>>()
        };
        let inline = render(&overview, None, false);
        for label in [
            Locale::Ro.text(Message::DashboardGradeReports),
            "Matematica",
            "8",
            "10",
        ] {
            assert!(inline.iter().any(|text| text == label), "missing {label}");
        }

        overview.inline_grades[1] = Some(vec![subject("Sintetic II", "Test", Period::Second)]);
        let previous = Gradebook::new(
            Ok(overview.inline_grades[0].clone().unwrap()),
            Err(open_sime_native::portal::SessionError::IncompleteDashboard),
        );
        let fallback_book =
            subject_with_dashboard(&overview, Some(&previous), "Sintetic II").unwrap();
        assert!(fallback_book.first.unwrap().is_empty());
        assert_eq!(fallback_book.second.unwrap()[0].marks[0].label, "9");
        assert!(subject_with_dashboard(&overview, Some(&previous), "Matematica").is_none());
        let combined = subject_with_dashboard(&overview, None, "Matematica").unwrap();
        assert_eq!(combined.first.unwrap()[0].marks.len(), 2);
        overview.inline_grades[1].as_mut().unwrap().push(subject(
            "Matematica",
            "Test",
            Period::Second,
        ));
        let combined = subject_with_dashboard(&overview, Some(&previous), "Matematica").unwrap();
        assert_eq!(combined.first.unwrap()[0].marks.len(), 2);
        assert_eq!(combined.second.unwrap()[0].marks[0].label, "9");
        overview.inline_grades[1].as_mut().unwrap().pop();
        let supplement = render(&overview, Some(&previous), true);
        assert!(supplement.iter().any(|text| text == "Sintetic II"));
        assert!(
            supplement
                .iter()
                .any(|text| text == Locale::Ro.text(Message::SyncCached))
        );
        assert!(!supplement.iter().any(|text| text == "Matematica"));
        let complete = Gradebook::new(Ok(Vec::new()), Ok(Vec::new()));
        assert!(render(&overview, Some(&complete), false).is_empty());
        assert!(subject_with_dashboard(&overview, Some(&complete), "Sintetic II").is_none());

        let disputed = subject("Sintetic II", "Alt profesor", Period::Second);
        let subjects = overview.inline_grades[1].as_mut().unwrap();
        subjects.push(disputed);
        let mut verified = subject("Fizică", "Profesor sintetic", Period::Second);
        verified.marks[0].label = "7".into();
        verified.marks[0].value = Grade::Numeric(700);
        subjects.push(verified);
        let supplement = render(&overview, Some(&previous), false);
        assert!(subject_with_dashboard(&overview, Some(&previous), "Sintetic II").is_none());
        assert_eq!(
            supplement
                .iter()
                .filter(|text| text.as_str() == "Sintetic II")
                .count(),
            1
        );
        assert!(
            supplement
                .iter()
                .any(|text| text == Locale::Ro.text(Message::UnverifiedData))
        );
        assert!(!supplement.iter().any(|text| text == "9"));
        assert!(supplement.iter().any(|text| text == "7"));

        overview.inline_grades = [None, None];
        let recent = render(&overview, None, false);
        for label in [
            Locale::Ro.text(Message::DashboardRecentGrades),
            "Educație fizică",
            Locale::Ro.text(Message::QualifierVeryGood),
        ] {
            assert!(recent.iter().any(|text| text == label), "missing {label}");
        }
    }

    #[test]
    fn dashboard_report_subject_can_open_details() {
        use open_sime_native::portal::{client::OverviewDocuments, documents::Documents};
        let overview = Documents
            .overview(include_str!(
                "../../../android/app/src/test/resources/fixtures/portal/dashboard_student_a_sanitized.html"
            ))
            .unwrap()
            .data;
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
                        .show(ctx, |ui| dashboard_grades(ui, &overview, None, false))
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
        let (subject, _) = selected.expect("fallback subject opens its details");
        assert!(subject_with_dashboard(&overview, None, &subject).is_some());
    }

    #[test]
    fn wide_grade_rows_highlight_under_the_pointer() {
        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        let book = Gradebook::new(
            Ok(vec![subject(
                "Matematică",
                "Profesor sintetic",
                Period::First,
            )]),
            Ok(Vec::new()),
        );
        let draw = |time, events| {
            ctx.run(
                egui::RawInput {
                    time: Some(time),
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1000.0, 600.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| grades(ui, &book, false));
                },
            )
        };
        let initial = draw(0.0, Vec::new());
        let label_pos = initial
            .shapes
            .iter()
            .find_map(|item| match &item.shape {
                egui::Shape::Text(text) if text.galley.job.text == "Matematică" => Some(text.pos),
                _ => None,
            })
            .unwrap();
        draw(0.1, vec![egui::Event::PointerMoved(label_pos)]);
        let hovered = draw(0.4, Vec::new());
        assert!(hovered.shapes.iter().any(|item| matches!(
            &item.shape,
            egui::Shape::Rect(rect)
                if rect.rect.contains(label_pos) && rect.fill == Palette::current(&ctx).high
        )));
    }

    #[test]
    fn subject_sheet_motion_preserves_position_and_opacity_on_interrupted_open() {
        let mut motion = ModalMotion::default();
        assert_eq!(motion.sample(0.0).opacity, 0.0);
        let mid_open = motion.sample(0.08);
        assert!((0.0..1.0).contains(&mid_open.position));
        assert!((0.0..1.0).contains(&mid_open.opacity));
        motion.close(0.08);
        let reversed = motion.sample(0.08);
        assert_eq!(reversed.position, mid_open.position);
        assert_eq!(reversed.opacity, mid_open.opacity);
        let exit = motion.sample(0.16);
        assert!(exit.position < mid_open.position);
        assert!(exit.opacity < mid_open.opacity);
        let settled = motion.sample(0.7);
        assert_eq!(settled.opacity, 0.0);
        assert!(!settled.moving);
    }

    #[test]
    fn subject_sheet_close_is_named_and_fits_beside_long_titles() {
        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        Locale::En.apply(&ctx);
        ctx.enable_accesskit();
        let name = "Synthetic subject with a long name that needs to wrap over several lines";
        let teacher =
            "Synthetic teacher with a long name that needs to wrap beside the close button";
        let book = Gradebook::new(
            Ok(vec![subject(name, teacher, Period::First)]),
            Ok(Vec::new()),
        );
        let width = 304.0;
        let height = 440.0;
        let mut motion = ModalMotion::default();
        let mut close_found = false;
        for time in [0.0, 0.1] {
            let output = ctx.run(
                egui::RawInput {
                    time: Some(time),
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width, height),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    assert_eq!(
                        details(
                            ctx,
                            "synthetic",
                            name,
                            &book,
                            DetailSources::default(),
                            &mut motion
                        ),
                        DetailEvent::Showing
                    );
                },
            );
            if let Some(update) = output.platform_output.accesskit_update {
                for (_, node) in update.nodes {
                    if node.label() == Some(Locale::En.text(Message::SubjectClose)) {
                        assert_eq!(node.role(), egui::accesskit::Role::Button);
                        let bounds = node.bounds().unwrap();
                        assert!(bounds.x0 >= 0.0 && bounds.x1 <= f64::from(width));
                        assert!(bounds.x1 >= f64::from(width) - 22.0);
                        assert!(bounds.y0 >= 0.0 && bounds.y1 <= f64::from(height));
                        assert!(
                            bounds.width() >= 48.0 && bounds.height() >= 48.0,
                            "close button bounds: {bounds:?}"
                        );
                        close_found = true;
                    }
                }
            }
        }
        assert!(close_found);
    }

    #[test]
    fn subject_homework_action_requires_matching_assignments() {
        use egui::accesskit::{Action, ActionRequest, Role};
        use open_sime_native::portal::{client::OverviewDocuments, documents::Documents};
        use open_sime_native::subject::Homework;

        let mut overview = Documents
            .overview(include_str!(
                "../../../android/app/src/test/resources/fixtures/portal/dashboard_student_a_sanitized.html"
            ))
            .unwrap()
            .data;
        let current = "Synthetic Biology";
        let book = Gradebook::new(
            Ok(vec![subject(current, "Teacher", Period::First)]),
            Ok(vec![]),
        );
        for (homework, visible) in [
            (None, false),
            (Some(vec![]), false),
            (
                Some(vec![Homework {
                    subject: "Synthetic Chemistry".into(),
                    description: "Read the worksheet.".into(),
                    due: None,
                }]),
                false,
            ),
            (
                Some(vec![Homework {
                    subject: current.into(),
                    description: "Sketch a diagram.".into(),
                    due: None,
                }]),
                true,
            ),
        ] {
            overview.homework = homework;
            let ctx = egui::Context::default();
            appearance::apply(&ctx);
            ctx.enable_accesskit();
            let mut motion = ModalMotion::default();
            let mut run = |time, events| {
                let mut event = DetailEvent::Showing;
                let output = ctx.run(
                    egui::RawInput {
                        time: Some(time),
                        events,
                        ..Default::default()
                    },
                    |ctx| {
                        event = details(
                            ctx,
                            "synthetic",
                            current,
                            &book,
                            DetailSources {
                                overview: Some(&overview),
                                ..Default::default()
                            },
                            &mut motion,
                        );
                    },
                );
                (event, output.platform_output.accesskit_update.unwrap())
            };
            run(0.0, vec![]);
            let (_, tree) = run(0.3, vec![]);
            let action = tree.nodes.iter().find(|(_, node)| {
                node.role() == Role::Button
                    && node.label() == Some(Locale::Ro.text(Message::SubjectHomeworkOpen))
            });
            assert_eq!(action.is_some(), visible);
            if let Some((id, node)) = action {
                assert!(node.bounds().unwrap().height() >= 48.0);
                let (event, _) = run(
                    0.4,
                    vec![egui::Event::AccessKitActionRequest(ActionRequest {
                        action: Action::Click,
                        target: *id,
                        data: None,
                    })],
                );
                assert_eq!(event, DetailEvent::ClosingForHomework);
                assert_eq!(run(0.43, vec![]).0, DetailEvent::Showing);
                assert_eq!(run(0.9, vec![]).0, DetailEvent::Closed);
            }
        }
    }

    #[test]
    fn escape_keeps_the_subject_sheet_modal_until_the_exit_finishes() {
        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        let book = Gradebook::new(
            Ok(vec![subject(
                "Matematică",
                "Profesor de test",
                Period::First,
            )]),
            Ok(Vec::new()),
        );
        let mut motion = ModalMotion::default();
        for (time, escape, closed) in [
            (0.0, false, false),
            (0.25, false, false),
            (0.3, true, false),
            (0.4, false, false),
            (0.55, false, true),
        ] {
            let mut input = egui::RawInput {
                time: Some(time),
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1000.0, 700.0),
                )),
                ..Default::default()
            };
            if escape {
                input.events.push(egui::Event::Key {
                    key: egui::Key::Escape,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                });
            }
            let _ = ctx.run(input, |ctx| {
                assert_eq!(
                    details(
                        ctx,
                        "synthetic",
                        "Matematică",
                        &book,
                        DetailSources::default(),
                        &mut motion,
                    ),
                    if closed {
                        DetailEvent::Closed
                    } else {
                        DetailEvent::Showing
                    }
                );
            });
            if !closed {
                assert!(ctx.memory(|memory| memory.top_modal_layer().is_some()));
            }
        }
    }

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

    fn grade_text(book: &Gradebook, width: f32) -> Vec<String> {
        render_grades(book, width)
            .shapes
            .into_iter()
            .filter_map(|item| match item.shape {
                egui::Shape::Text(text) => Some(text.galley.job.text.clone()),
                _ => None,
            })
            .collect()
    }

    fn render_grades(book: &Gradebook, width: f32) -> egui::FullOutput {
        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, 720.0),
                )),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| grades(ui, book, false));
            },
        )
    }

    #[test]
    fn grade_scales_sit_directly_below_the_subject_name() {
        let mut descriptors = subject("Synthetic descriptor course", "Teacher", Period::First);
        descriptors.scale = Scale::Descriptor;
        let mut qualifiers = subject("Synthetic exercise", "Teacher", Period::First);
        qualifiers.scale = Scale::Qualitative;
        let book = Gradebook::new(Ok(vec![descriptors, qualifiers]), Ok(vec![]));
        for width in [960.0, 1216.0] {
            let output = render_grades(&book, width);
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
            for (subject, scale) in [
                ("Synthetic descriptor course", Message::ScaleDescriptors),
                ("Synthetic exercise", Message::ScaleQualifiers),
            ] {
                let subject = text(subject);
                let scale = text(Locale::Ro.text(scale));
                let gap = scale.pos.y - subject.pos.y - subject.galley.size().y;
                assert!((0.0..=9.0).contains(&gap), "gap {gap} at width {width}");
                assert!(scale.pos.x - subject.pos.x < 12.0);
            }
        }
    }

    fn grade_focus_frame(
        ctx: &egui::Context,
        book: &Gradebook,
        student: &str,
        size: egui::Vec2,
        events: Vec<egui::Event>,
    ) -> (egui::accesskit::TreeUpdate, f32) {
        let mut offset = 0.0;
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    offset = egui::ScrollArea::vertical()
                        .animated(false)
                        .show(ui, |ui| {
                            ui.push_id(("student-grades", student), |ui| grades(ui, book, false));
                        })
                        .state
                        .offset
                        .y;
                });
            },
        );
        (output.platform_output.accesskit_update.unwrap(), offset)
    }

    fn subject_node(
        tree: &egui::accesskit::TreeUpdate,
        label: &str,
    ) -> (egui::accesskit::NodeId, egui::accesskit::Rect) {
        let (id, node) = tree
            .nodes
            .iter()
            .find(|(_, node)| {
                node.role() == egui::accesskit::Role::Button && node.label() == Some(label)
            })
            .unwrap();
        (*id, node.bounds().unwrap())
    }

    #[test]
    fn subject_focus_target_survives_grade_refresh_and_resize() {
        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        ctx.enable_accesskit();
        let name = "Synthetic Biology";
        let mut rows = vec![subject(name, "Synthetic teacher", Period::First)];
        let book = Gradebook::new(Ok(rows.clone()), Ok(vec![]));
        let (wide, _) =
            grade_focus_frame(&ctx, &book, "child-a", egui::vec2(1200.0, 700.0), vec![]);
        rows.insert(
            0,
            subject("Synthetic Art", "Synthetic teacher", Period::First),
        );
        let book = Gradebook::new(Ok(rows), Ok(vec![]));
        let (compact, _) =
            grade_focus_frame(&ctx, &book, "child-a", egui::vec2(430.0, 700.0), vec![]);
        let (other_child, _) =
            grade_focus_frame(&ctx, &book, "child-b", egui::vec2(430.0, 700.0), vec![]);

        assert_eq!(subject_node(&wide, name).0, subject_node(&compact, name).0);
        assert_ne!(
            subject_node(&compact, name).0,
            subject_node(&other_child, name).0
        );
    }

    #[test]
    fn focusing_an_offscreen_subject_scrolls_it_into_view() {
        use egui::accesskit::{Action, ActionRequest};

        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        ctx.enable_accesskit();
        let rows = (1..=12)
            .map(|index| {
                subject(
                    &format!("Synthetic subject {index:02}"),
                    "Teacher",
                    Period::First,
                )
            })
            .collect();
        let book = Gradebook::new(Ok(rows), Ok(vec![]));
        let frame =
            |events| grade_focus_frame(&ctx, &book, "child-a", egui::vec2(430.0, 340.0), events);
        let name = "Synthetic subject 12";
        let (initial, initial_offset) = frame(vec![]);
        let (target, initial_bounds) = subject_node(&initial, name);
        assert_eq!(initial_offset, 0.0);
        assert!(initial_bounds.y0 > 340.0);
        frame(vec![egui::Event::AccessKitActionRequest(ActionRequest {
            action: Action::Focus,
            target,
            data: None,
        })]);
        let (focused, offset) = frame(vec![]);
        let (_, bounds) = subject_node(&focused, name);
        assert_eq!(focused.focus, target);
        assert!(offset > 0.0);
        assert!(bounds.y0 >= 0.0 && bounds.y1 <= 340.0, "{bounds:?}");
    }

    #[test]
    fn unassigned_full_report_displays_marks_for_subjects_on_both_layouts() {
        let missing = Err(SessionError::IncompleteDashboard);
        let mut book = Gradebook::new(missing.clone(), missing);
        book.unassigned
            .push(subject("Muzică", "Profesor de test", Period::Unknown));
        for width in [400.0, 1000.0] {
            let text = grade_text(&book, width);
            assert!(text.iter().any(|value| value == "Muzică"));
            assert!(text.iter().any(|value| value == "9"));
        }
        assert!(has_subject(book.subjects_by_period(), "Muzică"));
    }

    #[test]
    fn compact_grades_show_verified_qualifier_scale_and_dates() {
        let day = "2026-10-12".parse().unwrap();
        let mut music = subject("Muzică", "Profesor de test", Period::First);
        music.scale = Scale::Qualitative;
        music.marks[0].label = "FB".into();
        music.marks[0].value = Grade::Qualitative(Qualifier::VeryGood);
        music.marks[0].date = Some(day);
        let mut music_second = subject("Muzică", "Profesor de test", Period::Second);
        music_second.marks.clear();
        let book = Gradebook::new(Ok(vec![music]), Ok(vec![music_second]));
        let date = Locale::Ro.short_date(day);
        for width in [400.0, 1000.0] {
            let text = grade_text(&book, width);
            assert!(text.iter().any(|label| label == "Calificative"));
            assert!(text.iter().any(|label| label == "Foarte bine"));
            assert!(!text.iter().any(|label| label == "FB"));
            assert_eq!(text.contains(&date), width < 840.0);
        }
    }

    #[test]
    fn gradebook_labels_descriptors_in_both_layouts() {
        let mut civics = subject(
            "Educație pentru societate",
            "Profesor de test",
            Period::First,
        );
        civics.scale = Scale::Descriptor;
        civics.marks[0].value = Grade::Other;
        civics.marks[0].label = "25".into();
        let book = Gradebook::new(Ok(vec![civics]), Ok(vec![]));
        for width in [400.0, 1440.0] {
            let text = grade_text(&book, width);
            assert!(text.iter().any(|label| label == "Descriptori"));
            assert!(text.iter().any(|label| label == "25"));
        }
        let rows = subject_rows(&book);
        assert!(matches!(rows[0].combined().scale, Scale::Descriptor));
    }

    #[test]
    fn thesis_badge_keeps_its_label_separate_from_the_grade() {
        let mut physics = subject("Fizică", "Profesor de test", Period::First);
        physics.marks[0].thesis = true;
        let value = physics.marks[0].label.clone();
        let book = Gradebook::new(Ok(vec![physics]), Ok(Vec::new()));
        let text = grade_text(&book, 400.0);
        assert!(text.contains(&value));
        assert!(text.iter().any(|label| label == "TEZĂ"));
    }

    #[test]
    fn failed_report_does_not_confirm_an_empty_gradebook() {
        use open_sime_native::portal::SessionError;
        let partial = Gradebook::new(Ok(Vec::new()), Err(SessionError::Unavailable));
        let complete = Gradebook::new(Ok(Vec::new()), Ok(Vec::new()));
        let title = Locale::Ro.text(Message::NoDisciplinesTitle);
        assert!(
            !grade_text(&partial, 400.0)
                .iter()
                .any(|label| label == title)
        );
        assert!(
            grade_text(&complete, 400.0)
                .iter()
                .any(|label| label == title)
        );
    }

    #[test]
    fn subject_details_show_portal_averages_and_matching_lesson_metadata() {
        use open_sime_native::{
            portal::{
                client::{CalendarDocuments, GradeDocuments},
                documents::Documents,
            },
            timetable::CalendarRange,
        };

        let report = include_str!(
            "../../../android/app/src/test/resources/fixtures/portal/report_sem1_marks_theses_qualifiers.html"
        );
        let mut book = Gradebook::new(
            Documents.report_rows(report, Period::First),
            Documents.report_rows(&report.replace("9,00", "8,25"), Period::Second),
        );
        let mut unknown = subject("Fizica", "Test", Period::Unknown);
        unknown.reported_average = Some(650);
        book.unassigned.push(unknown);
        let calendar = Documents
            .calendar_rows(include_str!(
                "../../../android/app/src/test/resources/fixtures/portal/calendar_events_week_sanitized.json"
            ))
            .unwrap();
        let week = CalendarRange::school_week("2026-10-24".parse().unwrap()).unwrap();
        let timetable = Timetable::verify(week, calendar).unwrap();

        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        Locale::En.apply(&ctx);
        let mut motion = ModalMotion::default();
        let mut render = |time| {
            ctx.run(
                egui::RawInput {
                    time: Some(time),
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1000.0, 1800.0),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    assert_eq!(
                        details(
                            ctx,
                            "synthetic",
                            "Fizica",
                            &book,
                            DetailSources {
                                timetable: Some(&timetable),
                                ..Default::default()
                            },
                            &mut motion
                        ),
                        DetailEvent::Showing
                    );
                },
            )
        };
        let _ = render(0.0);
        let output = render(0.1);
        let text: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|item| match &item.shape {
                egui::Shape::Text(text) => Some(text.galley.job.text.as_str()),
                _ => None,
            })
            .collect();
        let position = |label| {
            text.iter()
                .position(|text| *text == label)
                .unwrap_or_else(|| panic!("missing {label:?} in {text:?}"))
        };
        let order = [
            Locale::En.text(Message::SubjectProvisional),
            Locale::En.text(Message::Semester1),
            "Portal-reported average · 9.00",
            Locale::En.text(Message::Semester2),
            "Portal-reported average · 8.25",
            Locale::En.text(Message::SubjectUnknownPeriod),
        ];
        assert!(
            order
                .windows(2)
                .all(|pair| position(pair[0]) < position(pair[1]))
        );
        assert!(!text.contains(&"Portal-reported average · 6.50"));
        assert!(text.contains(&"Profesor 2"), "{text:?}");
        assert!(text.contains(&"Room 101"));
        assert!(!text.contains(&"Profesor 3"));
    }

    #[test]
    fn subject_schedule_only_confirms_empty_items_with_coverage() {
        use open_sime_native::timetable::CalendarRange;
        let today = "2026-10-12".parse().unwrap();
        let week = CalendarRange::school_week(today).unwrap();
        let timetable = Timetable::verify(week, []).unwrap();
        let subjects = [subject("Matematică", "Profesor de test", Period::First)];
        let locale = Locale::Ro;
        for (ready, loading) in [(false, false), (false, true), (true, false)] {
            let ctx = egui::Context::default();
            appearance::apply(&ctx);
            let source = SubjectSources {
                student: "synthetic",
                current_period: Period::First,
                subjects: &subjects,
                homework: ready.then_some(&[]),
                timetable: ready.then_some(&timetable),
                attendance: None,
            };
            let output = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    subject_schedule(
                        ui,
                        source.details("synthetic", "Matematică").unwrap(),
                        &DetailSources {
                            timetable: source.timetable,
                            overview_pending: loading,
                            timetable_pending: loading,
                            ..Default::default()
                        },
                        today,
                        Palette::current(ctx),
                    );
                });
            });
            let text = output
                .shapes
                .iter()
                .filter_map(|item| match &item.shape {
                    egui::Shape::Text(text) => Some(text.galley.job.text.as_str()),
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert_eq!(
                text.contains(&locale.text(Message::SubjectHomeworkEmpty)),
                ready
            );
            assert_eq!(
                text.contains(&locale.text(Message::SubjectWeekEmpty)),
                ready
            );
            assert_eq!(
                text.contains(&locale.text(Message::SubjectUnavailable)),
                !ready && !loading
            );
            assert_eq!(text.contains(&locale.text(Message::SyncSyncing)), loading);
            assert_eq!(
                text.contains(&locale.text(Message::ScheduleLoading)),
                loading
            );
            let (start, end) = week.bounds();
            let period = locale.format(
                Message::SubjectWeekCoverage,
                &[
                    ("start", locale.short_date(start)),
                    ("end", locale.short_date(end)),
                ],
            );
            assert_eq!(text.contains(&period.as_str()), ready);
        }
    }

    #[test]
    fn long_grade_rows_wrap_inside_their_semester_column() {
        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        let mut first = subject("Matematică", "Profesor de test", Period::First);
        first.marks = vec![first.marks[0].clone(); 12];
        let mut second = subject("Matematică", "Profesor de test", Period::Second);
        second.marks[0].label = "7".into();
        second.marks[0].value = Grade::Numeric(700);
        let book = Gradebook::new(Ok(vec![first]), Ok(vec![second]));
        let output = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(640.0, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_width(640.0);
                        grades(ui, &book, false)
                    },
                );
            });
        });
        let positions = |label| {
            output
                .shapes
                .iter()
                .filter_map(move |item| match &item.shape {
                    egui::Shape::Text(text) if text.galley.job.text == label => {
                        Some(egui::Rect::from_min_size(text.pos, text.galley.size()))
                    }
                    _ => None,
                })
        };
        let second_column = positions("7").next().unwrap();
        let first_column = positions("9").collect::<Vec<_>>();
        assert_eq!(first_column.len(), 12);
        assert!(
            first_column
                .iter()
                .any(|mark| mark.top() > first_column[0].top())
        );
        assert!(
            first_column
                .iter()
                .all(|mark| mark.right() < second_column.left())
        );
    }

    #[test]
    fn narrow_desktop_table_uses_available_space_for_the_populated_semester() {
        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        let mut first = subject("Synthetic subject", "Synthetic teacher", Period::First);
        first.marks = vec![first.marks[0].clone(); 4];
        let book = Gradebook::new(Ok(vec![first]), Ok(vec![]));
        let output = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(640.0, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_width(640.0);
                        grades(ui, &book, false);
                    },
                );
            });
        });
        let positions: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|item| match &item.shape {
                egui::Shape::Text(text) if text.galley.job.text == "9" => Some(text.pos),
                _ => None,
            })
            .collect();
        assert_eq!(positions.len(), 4);
        assert!(
            positions
                .windows(2)
                .all(|pair| { pair[0].x < pair[1].x && (pair[0].y - pair[1].y).abs() < 0.5 })
        );
    }

    #[test]
    fn grades_table_shows_subjects_in_alphabetical_order() {
        let book = Gradebook::new(
            Ok(vec![
                subject("Matematică", "Profesor A", Period::First),
                subject("Biologie", "Profesor B", Period::First),
                subject("Științe", "Profesor C", Period::First),
            ]),
            Ok(vec![subject("Tehnologie", "Profesor A", Period::Second)]),
        );
        let text = grade_text(&book, 1440.0);
        let subjects: Vec<_> = text
            .iter()
            .map(String::as_str)
            .filter(|label| matches!(*label, "Biologie" | "Matematică" | "Științe" | "Tehnologie"))
            .collect();
        assert_eq!(
            subjects,
            ["Biologie", "Matematică", "Științe", "Tehnologie"]
        );
    }

    #[test]
    fn wide_grades_table_reserves_more_space_for_the_populated_semester() {
        for period in [Period::First, Period::Second] {
            let rows = vec![subject("Matematică", "Profesor de test", period)];
            let book = if period == Period::First {
                Gradebook::new(Ok(rows), Ok(vec![]))
            } else {
                Gradebook::new(Ok(vec![]), Ok(rows))
            };
            let output = render_grades(&book, 1440.0);
            let position = |key| {
                let label = Locale::Ro.text(key);
                output
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        egui::Shape::Text(text) if text.galley.job.text == label => {
                            Some(text.pos.x)
                        }
                        _ => None,
                    })
                    .unwrap()
            };
            let first = position(Message::Semester2Marks) - position(Message::Semester1Marks);
            let second =
                position(Message::SubjectUnknownPeriod) - position(Message::Semester2Marks);
            assert!((first > second) == (period == Period::First));
        }
    }

    #[test]
    fn semester_reports_share_one_subject_row_and_keep_both_marks() {
        let book = Gradebook::new(
            Ok(vec![subject("Matematică", "Profesor A", Period::First)]),
            Ok(vec![
                subject("Matematică", "Profesor B", Period::Second),
                subject("Fizică", "Profesor A", Period::Second),
            ]),
        );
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
        let mut verified = subject("Matematică", "Profesor C", Period::Second);
        verified.marks[0].value = Grade::Numeric(800);
        verified.marks[0].label = "8".into();
        let book = Gradebook::new(
            Ok(vec![
                subject("Matematică", "Profesor A", Period::First),
                subject("Matematică", "Profesor B", Period::First),
            ]),
            Ok(vec![
                verified,
                subject("Fizică", "Profesor A", Period::Second),
            ]),
        );
        let rows = subject_rows(&book);
        assert!(rows[0].ambiguous(Period::First));
        assert!(!rows[0].ambiguous(Period::Second));
        assert_eq!(rows[0].marks(Period::First).count(), 0);
        assert_eq!(rows[0].marks(Period::Second).count(), 1);
        assert_eq!(rows[1].marks(Period::Second).count(), 1);
        for width in [400.0, 1000.0] {
            let text = grade_text(&book, width);
            assert_eq!(text.iter().filter(|label| label.as_str() == "8").count(), 1);
            assert_eq!(text.iter().filter(|label| label.as_str() == "9").count(), 1);
            assert!(
                text.iter()
                    .any(|label| label == Locale::Ro.text(Message::UnverifiedData))
            );
        }
        assert_eq!(
            details(
                &egui::Context::default(),
                "test-student",
                "Matematică",
                &book,
                DetailSources::default(),
                &mut ModalMotion::default(),
            ),
            DetailEvent::Closed
        );
    }
}
