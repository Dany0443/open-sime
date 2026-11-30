//! Weekday picker and lesson cards from the web Timetable view.

use std::collections::HashMap;

use crate::locale::{Locale, Message};
use eframe::egui::{self, RichText};

use open_sime_desktop::{
    LoadError, View,
    portal::client::PortalData,
    subject::Subject,
    timetable::{CalendarRange, Lesson, LocalDate},
};

use crate::{
    appearance::{self, Palette},
    icons::Icon,
    motion,
};

pub fn hour(minute: u16) -> String {
    format!("{:02}:{:02}", (minute / 60) % 24, minute % 60)
}

#[derive(Clone, Copy)]
pub struct SchoolClock {
    pub day: LocalDate,
    pub minute: u16,
}

#[derive(Clone, Copy)]
pub struct SubjectLinks<'a> {
    pub student: &'a str,
    pub reports: [Option<&'a [Subject]>; 3],
}

#[derive(Debug, PartialEq, Eq)]
pub enum TimetableAction {
    FollowToday,
    OpenSubject(String, egui::Id),
}

struct SchoolWeek {
    first: LocalDate,
    last: LocalDate,
}

impl SchoolWeek {
    fn current(day: LocalDate) -> Option<Self> {
        let (first, last) = CalendarRange::school_week(day).ok()?.bounds();
        Some(Self { first, last })
    }
}

fn picker_id(ui: &egui::Ui) -> egui::Id {
    ui.make_persistent_id("timetable-weekdays")
}

pub fn follow_today(ui: &egui::Ui, chosen: &mut Option<LocalDate>, today: LocalDate) {
    *chosen = None;
    ui.memory_mut(|memory| memory.request_focus(picker_id(ui).with(today)));
    ui.ctx().request_repaint();
}

pub fn selected_day(chosen: Option<LocalDate>, today: LocalDate) -> LocalDate {
    chosen
        .filter(|day| school_weeks(today).is_some_and(|weeks| weeks.contains(day)))
        .unwrap_or(today)
}

fn school_weeks(today: LocalDate) -> Option<std::ops::RangeInclusive<LocalDate>> {
    let (first, last) = CalendarRange::school_year_weeks(today).ok()?.bounds();
    Some(first..=last)
}

pub fn picker(ui: &mut egui::Ui, chosen: &mut Option<LocalDate>, today: LocalDate) -> LocalDate {
    use egui::{Key, Modifiers};

    let locale = Locale::current(ui.ctx());
    let Some(allowed) = school_weeks(today) else {
        *chosen = None;
        return today;
    };
    *chosen = chosen.filter(|day| allowed.contains(day));
    let current = chosen.unwrap_or(today);
    let week = SchoolWeek::current(current).expect("day in a complete browsing week");
    let picker = picker_id(ui);
    let day_id = |day| picker.with(day);
    let focus = ui.memory(|memory| {
        memory
            .focused()
            .filter(|_| memory.allows_interaction(ui.layer_id()))
    });
    let mut keyboard = None;
    if let Some(focus) = focus
        && let Some(day) = (0..7)
            .filter_map(|index| week.first.shift_days(index))
            .find(|day| day_id(*day) == focus)
    {
        let intent = ui.input_mut(|input| {
            [
                Key::ArrowLeft,
                Key::ArrowRight,
                Key::Home,
                Key::End,
                Key::PageUp,
                Key::PageDown,
            ]
            .into_iter()
            .find(|&key| input.consume_key(Modifiers::NONE, key))
        });
        if let Some(key) = intent {
            ui.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
            keyboard = match key {
                Key::ArrowLeft => day.shift_days(-1),
                Key::ArrowRight => day.shift_days(1),
                Key::Home => Some(week.first),
                Key::End => Some(week.last),
                Key::PageUp => day.shift_days(-7),
                Key::PageDown => day.shift_days(7),
                _ => None,
            }
            .filter(|day| allowed.contains(day));
        }
    }

    let p = Palette::current(ui.ctx());
    let width = ui.available_width();
    let adjacent_week = |offset| {
        current
            .shift_days(offset)
            .filter(|day| allowed.contains(day))
    };
    let previous = adjacent_week(-7);
    let next = adjacent_week(7);
    let (range_label, page) = ui
        .horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let back = step_button(
                ui,
                Icon::ChevronLeft,
                locale.text(Message::PrevWeek),
                previous.is_some(),
                p,
            );
            let (_, label) = ui.allocate_exact_size(
                egui::vec2((width - 112.0).max(0.0), 48.0),
                egui::Sense::hover(),
            );
            let forward = step_button(
                ui,
                Icon::ChevronRight,
                locale.text(Message::NextWeek),
                next.is_some(),
                p,
            );
            let page = if back {
                previous
            } else if forward {
                next
            } else {
                None
            };
            (label, page)
        })
        .inner;
    let mut selected = page.or(keyboard).unwrap_or(current);
    let week = SchoolWeek::current(selected).expect("day in a complete browsing week");
    let first = locale.short_date(week.first);
    let last = locale.short_date(week.last);
    let (first_year, last_year) = (week.first.year(), week.last.year());
    let week_text = if first_year == last_year {
        format!("{first} – {last} · {last_year}")
    } else {
        format!("{first} {first_year} – {last} {last_year}")
    };
    range_label
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &week_text));
    ui.painter().text(
        range_label.rect.center(),
        egui::Align2::CENTER_CENTER,
        week_text,
        egui::FontId::proportional(14.0),
        p.muted,
    );

    let gap = ((width - 7.0 * 48.0) / 6.0).clamp(0.0, 6.0);
    let width_of_day = (width - 6.0 * gap).max(7.0 * 48.0) / 7.0;
    let days: [(LocalDate, egui::Response); 7] = ui
        .allocate_ui_with_layout(
            egui::vec2(width, 62.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = gap;
                std::array::from_fn(|index| {
                    let day = week
                        .first
                        .shift_days(index as i8)
                        .expect("day in school week");
                    let (_, rect) = ui.allocate_space(egui::vec2(width_of_day, 62.0));
                    (day, ui.interact(rect, day_id(day), egui::Sense::click()))
                })
            },
        )
        .inner;
    let clicked_day = days
        .iter()
        .find_map(|(day, response)| response.clicked().then_some(*day));
    if let Some(day) = clicked_day {
        selected = day;
    }
    if page.is_some() || keyboard.is_some() || clicked_day.is_some() {
        *chosen = (selected != today).then_some(selected);
        if page.is_none() {
            ui.memory_mut(|memory| memory.request_focus(day_id(selected)));
        }
        ui.ctx().request_repaint();
    }
    let labels = locale.weekdays_short();
    let index = selected.days_since_monday();
    let position = motion::position(
        ui.ctx(),
        picker.with(("indicator", week.first)),
        Some(f32::from(index)),
        motion::SPATIAL,
    )
    .clamp(0.0, 6.0);
    for (_, response) in &days {
        ui.painter().rect_filled(response.rect, 24, p.high);
    }
    let step = days[1].1.rect.left() - days[0].1.rect.left();
    let indicator = days[0].1.rect.translate(egui::vec2(step * position, 0.0));
    let radius = motion::press_radius(ui.ctx(), &days[index as usize].1, 18.0, 10.0);
    ui.painter()
        .rect_filled(indicator, radius, p.primary_container);
    for ((day, response), label) in days.into_iter().zip(labels) {
        let active = day == selected;
        let is_today = day == today;
        let full_date = if is_today {
            format!(
                "{} · {}",
                locale.long_date(day),
                locale.text(Message::Today)
            )
        } else {
            locale.long_date(day)
        };
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::Button,
                response.enabled(),
                active,
                &full_date,
            )
        });
        let emphasis =
            (1.0 - (f32::from(day.days_since_monday()) - position).abs()).clamp(0.0, 1.0);
        paint_day(ui, &response, label, day, is_today, emphasis, p);
        response.on_hover_text(full_date);
    }
    selected
}

fn paint_day(
    ui: &egui::Ui,
    response: &egui::Response,
    label: &str,
    day: LocalDate,
    is_today: bool,
    emphasis: f32,
    p: Palette,
) {
    let pressed = response.is_pointer_button_down_on();
    let foreground = p.text;
    let radius = egui::lerp(24.0..=18.0, emphasis).round() as u8;
    let rect = response.rect;
    let paint = ui.painter().with_clip_rect(rect);
    if response.hovered() || pressed {
        let amount = if pressed { 0.12 } else { 0.08 };
        paint.rect_filled(rect, radius, foreground.gamma_multiply(amount));
    }
    let outline = if appearance::focus_visible(response) {
        egui::Stroke::new(2.0_f32, p.primary)
    } else {
        p.control_border()
    };
    paint.rect_stroke(rect, radius, outline, egui::StrokeKind::Inside);
    let display = |size| egui::FontId::new(size, egui::FontFamily::Name("display".into()));
    paint.text(
        rect.center() - egui::vec2(0.0, 12.0),
        egui::Align2::CENTER_CENTER,
        label,
        display(12.0),
        foreground,
    );
    paint.text(
        rect.center() + egui::vec2(0.0, 9.0),
        egui::Align2::CENTER_CENTER,
        day.month_and_day().1,
        display(20.0),
        foreground,
    );
    if is_today {
        paint.circle_filled(rect.center_bottom() - egui::vec2(0.0, 5.0), 2.5, p.primary);
    }
}

fn step_button(ui: &mut egui::Ui, icon: Icon, title: &str, enabled: bool, p: Palette) -> bool {
    let response = ui.add_enabled(
        enabled,
        appearance::pill("", p.secondary_container, 24)
            .stroke(p.control_border())
            .min_size(egui::Vec2::splat(48.0)),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, title));
    icon.paint(
        ui.painter(),
        response.rect.center(),
        if enabled {
            p.on_secondary_container
        } else {
            p.on_secondary_container.gamma_multiply(0.38)
        },
    );
    response.on_hover_text(title).clicked()
}

pub fn timetable(
    ui: &mut egui::Ui,
    view: View<'_, PortalData>,
    day: LocalDate,
    now: SchoolClock,
    links: Option<SubjectLinks<'_>>,
) -> Option<TimetableAction> {
    let locale = Locale::current(ui.ctx());
    let lessons = day_lessons(&view, day);
    let p = Palette::current(ui.ctx());
    let title = locale.long_date(day);
    let today_label = locale.text(Message::Today);
    let today = (day == now.day).then_some(today_label);
    let count = lessons
        .filter(|lessons| !lessons.is_empty())
        .map(|lessons| locale.lesson_count(lessons.len()));
    let text_width = |text, size| {
        egui::WidgetText::from(appearance::display(text, size))
            .into_galley(
                ui,
                Some(egui::TextWrapMode::Extend),
                f32::INFINITY,
                egui::TextStyle::Body,
            )
            .size()
            .x
            .ceil()
    };
    let badge_width: f32 = [today, count.as_deref()]
        .into_iter()
        .flatten()
        .map(|text| text_width(text, 12.0) + 18.0 + ui.spacing().item_spacing.x)
        .sum();
    let button_width = if today.is_none() {
        (text_width(today_label, 14.0) + 32.0).max(76.0)
    } else {
        0.0
    };
    let inline =
        text_width(&title, 24.0) + badge_width + button_width + ui.spacing().item_spacing.x
            <= ui.available_width();
    if !inline {
        appearance::heading(ui, &title, 24.0, 2);
    }
    let mut follow_today = false;
    if inline || today.is_some() || count.is_some() || button_width > 0.0 {
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), 48.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.spacing_mut().interact_size.y = 0.0;
                if inline {
                    appearance::heading(ui, &title, 24.0, 2);
                }
                if let Some(today) = today {
                    chip(ui, today, p.primary_container, p.on_primary_container);
                }
                if let Some(count) = count {
                    chip(ui, count, p.highest, p.muted);
                }
                if button_width > 0.0 {
                    follow_today = ui
                        .with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.add(
                                appearance::pill(
                                    appearance::display(today_label, 14.0)
                                        .color(p.on_secondary_container),
                                    p.secondary_container,
                                    24,
                                )
                                .stroke(p.control_border())
                                .min_size(egui::vec2(button_width, 48.0)),
                            )
                            .on_hover_text(locale.long_date(now.day))
                            .clicked()
                        })
                        .inner;
                }
            },
        );
    }
    ui.add_space(4.0);
    notice(ui, &view, lessons.is_some());
    let selected = match lessons {
        Some([]) => {
            let (title, note) = free_day_copy(locale, day, now.day);
            egui::Frame::new()
                .fill(p.low)
                .corner_radius(28)
                .inner_margin(egui::Margin::symmetric(20, 40))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical_centered(|ui| {
                        ui.label(appearance::display(title, 20.0));
                        ui.label(RichText::new(note).color(p.muted));
                    });
                });
            None
        }
        Some(lessons) => lesson_list(ui, lessons, now, links),
        None => None,
    };
    follow_today
        .then_some(TimetableAction::FollowToday)
        .or(selected)
}

pub fn free_day_copy(
    locale: Locale,
    day: LocalDate,
    today: LocalDate,
) -> (&'static str, &'static str) {
    if day != today {
        return (
            locale.text(Message::NoLessonsTitle),
            locale.text(Message::NoLessonsSub),
        );
    }
    let note = if day.days_since_monday() > 4 {
        Message::NoLessonsWeekendSub
    } else {
        Message::NoLessonsTodaySub
    };
    (locale.text(Message::NoLessonsTodayTitle), locale.text(note))
}

pub fn day_lessons<'a>(view: &View<'a, PortalData>, day: LocalDate) -> Option<&'a [Lesson]> {
    let data = match view {
        View::Ready(data) => Some(*data),
        View::Loading { previous, .. } | View::Unavailable { previous, .. } => *previous,
        View::Idle => None,
    };
    match data {
        Some(PortalData::Timetable(data)) => data.day(day),
        _ => None,
    }
}

pub fn notice(ui: &mut egui::Ui, view: &View<'_, PortalData>, verified: bool) {
    let locale = Locale::current(ui.ctx());
    let p = Palette::current(ui.ctx());
    match (view, verified) {
        (View::Idle | View::Loading { .. }, false) => {
            ui.horizontal(|ui| {
                appearance::spinner(ui);
                ui.label(locale.text(Message::ScheduleLoading));
            });
        }
        (View::Loading { .. } | View::Unavailable { .. }, true) => {
            ui.label(RichText::new(locale.text(Message::ScheduleCached)).color(p.muted));
        }
        (view, false) => {
            let notice = match view {
                View::Unavailable {
                    error: LoadError::RateLimited { .. },
                    ..
                } => locale.text(Message::PortalBusy),
                View::Unavailable {
                    error: LoadError::StudentMismatch,
                    ..
                } => locale.text(Message::ErrStudentMismatch),
                View::Ready(_)
                | View::Unavailable {
                    error: LoadError::Incomplete,
                    ..
                } => locale.text(Message::ScheduleIncomplete),
                _ => locale.text(Message::ScheduleFailed),
            };
            ui.label(RichText::new(notice).color(p.muted));
        }
        (_, true) => {}
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Timing {
    Scheduled,
    Past,
    Next,
    Active,
}

pub fn timing(lesson: &Lesson, index: usize, next: Option<usize>, now: SchoolClock) -> Timing {
    if lesson.day < now.day || (lesson.day == now.day && lesson.end_minute <= now.minute) {
        Timing::Past
    } else if lesson.day == now.day && lesson.start_minute <= now.minute {
        Timing::Active
    } else if Some(index) == next {
        Timing::Next
    } else {
        Timing::Scheduled
    }
}

pub fn next_index(lessons: &[Lesson], now: SchoolClock) -> Option<usize> {
    lessons
        .iter()
        .position(|lesson| lesson.day == now.day && lesson.start_minute > now.minute)
}

fn lesson_list(
    ui: &mut egui::Ui,
    lessons: &[Lesson],
    now: SchoolClock,
    links: Option<SubjectLinks<'_>>,
) -> Option<TimetableAction> {
    let locale = Locale::current(ui.ctx());
    let p = Palette::current(ui.ctx());
    let next = next_index(lessons, now);
    let wide = ui.ctx().content_rect().width() >= 600.0;
    let mut latest_end = 0;
    let mut selected = None;
    let mut occurrences = HashMap::new();
    let actions = ui.make_persistent_id("timetable-subject-details");
    for (index, lesson) in lessons.iter().enumerate() {
        let gap = lesson.start_minute.saturating_sub(latest_end);
        if index > 0 && gap >= 5 {
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width(), 0.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.add_space(if wide { 120.0 } else { 104.0 });
                    ui.label(
                        RichText::new(
                            locale.format(Message::BreakText, &[("time", locale.minutes(gap))]),
                        )
                        .size(13.0)
                        .color(p.muted),
                    );
                },
            );
        }
        let action = links
            .filter(|links| crate::grade_view::has_subject(links.reports, &lesson.subject))
            .map(|links| {
                let lesson_key = (
                    lesson.day,
                    lesson.start_minute,
                    lesson.end_minute,
                    lesson.subject.as_str(),
                    lesson.teacher.as_deref(),
                    lesson.room.as_deref(),
                );
                let occurrence = occurrences.entry(lesson_key).or_insert(0usize);
                let id = actions.with((links.student, lesson_key, *occurrence));
                *occurrence += 1;
                id
            });
        if let Some(id) = lesson_card(
            ui,
            lesson,
            index + 1,
            timing(lesson, index, next, now),
            now.minute,
            p,
            action,
        ) {
            selected = Some(TimetableAction::OpenSubject(lesson.subject.clone(), id));
        }
        latest_end = latest_end.max(lesson.end_minute);
    }
    selected
}

fn lesson_card(
    ui: &mut egui::Ui,
    lesson: &Lesson,
    period: usize,
    timing: Timing,
    minute: u16,
    p: Palette,
    details: Option<egui::Id>,
) -> Option<egui::Id> {
    let locale = Locale::current(ui.ctx());
    let wide = ui.ctx().content_rect().width() >= 600.0;
    let (fill, text, subdued, radius, status) = match timing {
        Timing::Past => (
            p.low,
            p.muted,
            p.muted,
            24,
            Some(locale.text(Message::PastBadge)),
        ),
        Timing::Next => (
            p.tertiary_container,
            p.on_tertiary_container,
            p.on_tertiary_container,
            24,
            Some(locale.text(Message::NextBadge)),
        ),
        Timing::Active => (
            p.primary,
            p.on_primary,
            p.on_primary,
            32,
            Some(locale.text(Message::LiveBadge)),
        ),
        Timing::Scheduled => (p.container, p.text, p.muted, 24, None),
    };
    let mut margin = if wide {
        egui::Margin::symmetric(20, 18)
    } else {
        egui::Margin::same(16)
    };
    if details.is_some() {
        margin.right += 56;
    }
    let card = egui::Frame::new()
        .fill(fill)
        .stroke(p.control_border())
        .corner_radius(radius)
        .inner_margin(margin)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().interact_size.y = 0.0;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                ui.vertical(|ui| {
                    ui.set_width(if wide { 80.0 } else { 64.0 });
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(appearance::display(hour(lesson.start_minute), 18.0).color(text));
                    ui.label(
                        RichText::new(hour(lesson.end_minute))
                            .size(14.0)
                            .color(subdued),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(
                            locale.format(Message::LessonPeriod, &[("period", period.to_string())]),
                        )
                        .size(12.0)
                        .color(subdued),
                    );
                });
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    ui.horizontal_wrapped(|ui| {
                        ui.label(appearance::display(&lesson.subject, 17.0).color(text));
                        if let Some(status) = status {
                            let (background, foreground) = match timing {
                                Timing::Active => (p.on_primary, p.primary),
                                Timing::Next => (p.tertiary, p.on_tertiary),
                                _ => (p.low, p.muted),
                            };
                            if timing == Timing::Past {
                                egui::Frame::new()
                                    .stroke(egui::Stroke::new(1.0_f32, p.divider))
                                    .corner_radius(13)
                                    .inner_margin(egui::Margin::symmetric(9, 3))
                                    .show(ui, |ui| {
                                        ui.label(
                                            appearance::display(status, 12.0).color(foreground),
                                        );
                                    });
                            } else {
                                chip(ui, status, background, foreground);
                            }
                        }
                    });
                    if lesson.room.is_some() || lesson.teacher.is_some() {
                        ui.horizontal_wrapped(|ui| {
                            if let Some(room) = &lesson.room {
                                meta(ui, room, true, subdued);
                            }
                            if let Some(teacher) = &lesson.teacher {
                                meta(ui, teacher, false, subdued);
                            }
                        });
                    }
                    if let Some(topic) = &lesson.topic {
                        ui.add(
                            egui::Label::new(RichText::new(topic).size(14.0).color(subdued)).wrap(),
                        );
                    }
                    if timing == Timing::Active {
                        let elapsed = f32::from(minute - lesson.start_minute);
                        let duration = f32::from(lesson.end_minute - lesson.start_minute);
                        ui.add_space(6.0);
                        ui.visuals_mut().extreme_bg_color = p.on_primary.gamma_multiply(0.24);
                        ui.add(
                            egui::ProgressBar::new(elapsed / duration)
                                .fill(p.on_primary)
                                .desired_height(8.0),
                        );
                        ui.label(
                            RichText::new(locale.format(
                                Message::TimeLeft,
                                &[("time", locale.minutes(lesson.end_minute - minute))],
                            ))
                            .size(13.0)
                            .color(subdued),
                        );
                    }
                });
            });
        });
    let id = details?;
    let center = card.response.rect.right_center() - egui::vec2(f32::from(margin.left) + 24.0, 0.0);
    let target = egui::Rect::from_center_size(center, egui::Vec2::splat(48.0));
    let response = ui.interact(target, id, egui::Sense::click());
    let label = locale.format(
        Message::LessonSubjectDetails,
        &[
            ("subject", lesson.subject.clone()),
            ("time", hour(lesson.start_minute)),
        ],
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, response.enabled(), &label)
    });
    ui.ctx().accesskit_node_builder(id, |node| {
        node.set_has_popup(egui::accesskit::HasPopup::Dialog)
    });
    if response.gained_focus() && !ui.clip_rect().contains_rect(target) {
        response.scroll_to_me(None);
    }
    if ui.is_rect_visible(target) {
        let hover = motion::selection(
            ui.ctx(),
            id.with("hover"),
            response.hovered() || appearance::focus_visible(&response),
            motion::EFFECTS,
        )
        .clamp(0.0, 1.0);
        let radius = motion::press_radius(ui.ctx(), &response, 24.0, 12.0);
        let outline = if appearance::focus_visible(&response) {
            egui::Stroke::new(2.0_f32, text)
        } else {
            p.control_border()
        };
        ui.painter().rect(
            target,
            radius,
            text.gamma_multiply(0.08 + 0.08 * hover),
            outline,
            egui::StrokeKind::Inside,
        );
        Icon::ChevronRight.paint_sized(ui.painter(), center, 20.0, text);
    }
    response.on_hover_text(label).clicked().then_some(id)
}

pub fn meta(ui: &mut egui::Ui, label: &str, room: bool, color: egui::Color32) {
    let text = ui.painter().layout(
        label.to_owned(),
        egui::FontId::proportional(14.0),
        color,
        (ui.available_width() - 20.0).max(1.0),
    );
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(20.0 + text.size().x, text.size().y.max(16.0)),
        egui::Sense::hover(),
    );
    let icon = if room { Icon::Room } else { Icon::Person };
    icon.paint_sized(ui.painter(), rect.min + egui::vec2(8.0, 8.0), 16.0, color);
    let pos = rect.left_center() + egui::vec2(20.0, -text.size().y * 0.5);
    ui.painter().galley(pos, text, color);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, label));
}

pub fn chip(ui: &mut egui::Ui, label: impl Into<String>, fill: egui::Color32, text: egui::Color32) {
    egui::Frame::new()
        .fill(fill)
        .corner_radius(13)
        .inner_margin(egui::Margin::symmetric(9, 4))
        .show(ui, |ui| {
            ui.label(appearance::display(label, 12.0).color(text));
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use open_sime_desktop::timetable::Timetable;

    fn date(value: &str) -> LocalDate {
        value.parse().unwrap()
    }

    #[test]
    fn the_picker_uses_the_full_verified_calendar_week_across_years() {
        let saturday = date("2026-01-03");
        let week = SchoolWeek::current(saturday).unwrap();
        let monday = date("2025-12-29");
        let sunday = date("2026-01-04");
        assert_eq!(week.first, monday);
        assert_eq!(week.last, sunday);
        assert_eq!(selected_day(None, saturday), saturday);
        assert_eq!(selected_day(Some(monday), saturday), monday);
        assert_eq!(selected_day(Some(date("2025-08-24")), saturday), saturday);
        assert_eq!(Locale::Ro.long_date(monday), "Luni, 29 decembrie");
    }

    #[test]
    fn picker_follows_today_until_a_date_is_selected_in_the_school_year() {
        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        let render = |chosen: &mut Option<LocalDate>, today| {
            let mut selected = None;
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    selected = Some(picker(ui, chosen, today));
                });
            });
            selected.unwrap()
        };
        let monday = date("2026-01-05");
        let tuesday = date("2026-01-06");
        let next_monday = date("2026-01-12");
        let mut chosen = None;
        assert_eq!(render(&mut chosen, monday), monday);
        assert_eq!(render(&mut chosen, tuesday), tuesday);
        assert_eq!(chosen, None);

        chosen = Some(monday);
        assert_eq!(render(&mut chosen, tuesday), monday);
        assert_eq!(chosen, Some(monday));
        assert_eq!(render(&mut chosen, next_monday), monday);
        assert_eq!(chosen, Some(monday));
        let september = date("2026-09-01");
        assert_eq!(render(&mut chosen, september), september);
        assert_eq!(chosen, None);
    }

    #[test]
    fn activating_previous_week_keeps_the_weekday_and_updates_the_rail() {
        use egui::accesskit::{Action, ActionRequest, Toggled};

        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        ctx.enable_accesskit();
        Locale::En.apply(&ctx);
        let today = date("2026-01-07");
        let previous = date("2025-12-31");
        let mut chosen = None;
        let mut render = |events| {
            let mut selected = today;
            let output = ctx.run(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default()
                        .show(ctx, |ui| selected = picker(ui, &mut chosen, today));
                },
            );
            (selected, output.platform_output.accesskit_update.unwrap())
        };
        let (_, initial) = render(vec![]);
        let (target, _) = initial
            .nodes
            .iter()
            .find(|(_, node)| node.label() == Some("Previous week"))
            .unwrap();
        let (selected, after) = render(vec![egui::Event::AccessKitActionRequest(ActionRequest {
            action: Action::Click,
            target: *target,
            data: None,
        })]);
        assert_eq!(selected, previous);
        let date = Locale::En.long_date(previous);
        assert!(after.nodes.iter().any(|(_, node)| {
            node.label() == Some(date.as_str()) && node.toggled() == Some(Toggled::True)
        }));
    }

    #[test]
    fn timetable_opens_on_sunday_and_shows_verified_weekend_lessons() {
        let sunday = date("2026-01-04");
        let lessons = PortalData::Timetable(
            Timetable::verify(
                CalendarRange::school_week(sunday).unwrap(),
                [Some(Lesson {
                    day: sunday,
                    start_minute: 540,
                    end_minute: 585,
                    subject: "Synthetic weekend lesson".into(),
                    teacher: None,
                    room: None,
                    topic: None,
                })],
            )
            .unwrap(),
        );
        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        let mut selected = None;
        let output = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let day = picker(ui, &mut None, sunday);
                selected = Some(day);
                timetable(
                    ui,
                    View::Ready(&lessons),
                    day,
                    SchoolClock {
                        day: sunday,
                        minute: 0,
                    },
                    None,
                );
            });
        });
        assert_eq!(selected, Some(sunday));
        assert!(output.shapes.iter().any(|item| matches!(
            &item.shape, egui::Shape::Text(text) if text.galley.job.text == "Synthetic weekend lesson"
        )));
        assert!(!output.shapes.iter().any(|item| matches!(
            &item.shape, egui::Shape::Text(text)
                if text.galley.job.text == Locale::Ro.text(Message::NoLessonsTodayTitle)
        )));
    }

    #[test]
    fn weekday_picker_exposes_the_selected_day_and_school_year_edges() {
        let today = date("2025-11-24");
        for (width, selected_day, previous_disabled, next_disabled) in [
            (360.0, today, false, false),
            (450.0, date("2025-09-04"), true, false),
            (650.0, today, false, false),
            (720.0, date("2026-08-31"), false, true),
        ] {
            let ctx = egui::Context::default();
            appearance::apply(&ctx);
            ctx.enable_accesskit();
            let mut chosen = Some(selected_day);
            let result = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width, 720.0),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| picker(ui, &mut chosen, today));
                },
            );
            let update = result.platform_output.accesskit_update.unwrap();
            let node = |label: &str| {
                update
                    .nodes
                    .iter()
                    .find_map(|(_, node)| (node.label() == Some(label)).then_some(node))
                    .unwrap()
            };
            let previous = node(Locale::Ro.text(Message::PrevWeek));
            let next = node(Locale::Ro.text(Message::NextWeek));
            assert_eq!(previous.is_disabled(), previous_disabled);
            assert_eq!(next.is_disabled(), next_disabled);
            for arrow in [previous, next] {
                let rect = arrow.bounds().unwrap();
                assert!(rect.width() >= 48.0 && rect.height() >= 48.0);
                assert!(rect.x0 >= 0.0 && rect.x1 <= f64::from(width));
            }
            let week = SchoolWeek::current(selected_day).unwrap();
            for index in 0..7 {
                let day = week.first.shift_days(index).unwrap();
                let label = if day == today {
                    format!(
                        "{} · {}",
                        Locale::Ro.long_date(today),
                        Locale::Ro.text(Message::Today)
                    )
                } else {
                    Locale::Ro.long_date(day)
                };
                let weekday = node(&label);
                let rect = weekday.bounds().unwrap();
                assert!(rect.width() >= 47.99 && rect.height() >= 48.0);
                assert!(rect.x0 >= 0.0 && rect.x1 <= f64::from(width));
                assert_eq!(
                    weekday.toggled() == Some(egui::accesskit::Toggled::True),
                    day == selected_day
                );
            }
        }
    }

    #[test]
    fn activating_a_weekday_updates_its_selected_state_in_the_same_frame() {
        use egui::accesskit::{Action, ActionRequest, Toggled};

        let today = date("2026-01-05");
        let tomorrow = today.shift_days(1).unwrap();
        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        ctx.enable_accesskit();
        let mut selected = today;
        let mut chosen = None;
        let mut frame = |events| {
            let output = ctx.run(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default()
                        .show(ctx, |ui| selected = picker(ui, &mut chosen, today));
                },
            );
            (selected, output.platform_output.accesskit_update.unwrap())
        };
        let (_, old) = frame(vec![]);
        let id = |label| {
            old.nodes
                .iter()
                .find(|(_, node)| node.label().is_some_and(|name| name.starts_with(label)))
                .unwrap()
                .0
        };
        let monday = Locale::Ro.long_date(today);
        let tuesday = Locale::Ro.long_date(tomorrow);
        let monday = id(monday.as_str());
        let tuesday = id(tuesday.as_str());
        let (selected, new) = frame(vec![egui::Event::AccessKitActionRequest(ActionRequest {
            action: Action::Click,
            target: tuesday,
            data: None,
        })]);
        let state = |id| {
            new.nodes
                .iter()
                .find(|(node, _)| *node == id)
                .unwrap()
                .1
                .toggled()
        };
        assert_eq!(selected, tomorrow);
        assert_eq!(state(monday), Some(Toggled::False));
        assert_eq!(state(tuesday), Some(Toggled::True));
    }

    #[test]
    fn today_shortcut_resumes_following_the_date_and_moves_keyboard_focus() {
        use egui::accesskit::{Action, ActionRequest, Role, Toggled};

        let sunday = date("2026-01-04");
        let friday = date("2026-01-02");
        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        ctx.enable_accesskit();
        let mut chosen = Some(friday);
        let mut frame = |events| {
            let mut selected = friday;
            let output = ctx.run(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        selected = picker(ui, &mut chosen, sunday);
                        let clicked = egui::ScrollArea::vertical()
                            .show(ui, |ui| {
                                timetable(
                                    ui,
                                    View::Idle,
                                    selected,
                                    SchoolClock {
                                        day: sunday,
                                        minute: 600,
                                    },
                                    None,
                                )
                            })
                            .inner;
                        if clicked == Some(TimetableAction::FollowToday) {
                            follow_today(ui, &mut chosen, sunday);
                        }
                    });
                },
            );
            (
                selected,
                chosen,
                output.platform_output.accesskit_update.unwrap(),
            )
        };
        let (selected, _, old) = frame(vec![]);
        assert_eq!(selected, friday);
        let find = |update: &egui::accesskit::TreeUpdate, label: &str| {
            update
                .nodes
                .iter()
                .find(|(_, node)| node.role() == Role::Button && node.label() == Some(label))
                .map(|(id, node)| (*id, node.toggled()))
        };
        let today = Locale::Ro.text(Message::Today);
        let today_button = find(&old, today).unwrap().0;
        let sunday_label = format!("{} · {today}", Locale::Ro.long_date(sunday));
        let (sunday_button, _) = find(&old, &sunday_label).unwrap();
        assert_eq!(
            frame(vec![egui::Event::AccessKitActionRequest(ActionRequest {
                action: Action::Click,
                target: today_button,
                data: None,
            })])
            .1,
            None
        );
        let (selected, chosen, updated) = frame(vec![]);
        assert_eq!(selected, sunday);
        assert!(chosen.is_none());
        assert_eq!(updated.focus, sunday_button);
        assert_eq!(
            find(&updated, &sunday_label),
            Some((sunday_button, Some(Toggled::True)))
        );
        assert!(find(&updated, today).is_none());
    }

    #[test]
    fn the_primary_indicator_slides_without_changing_weekday_ink() {
        let monday = date("2026-01-05");
        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        let indicator_left = |time, mut chosen| {
            let output = ctx.run(
                egui::RawInput {
                    time: Some(time),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| picker(ui, &mut chosen, monday));
                },
            );
            let p = Palette::current(&ctx);
            let indicator: Vec<_> = output
                .shapes
                .iter()
                .filter_map(|item| match &item.shape {
                    egui::Shape::Rect(rect) if rect.fill == p.primary_container => {
                        Some(rect.rect.left())
                    }
                    _ => None,
                })
                .collect();
            let weekday_labels = Locale::current(&ctx).weekdays_short();
            let weekdays: Vec<_> = output
                .shapes
                .iter()
                .filter_map(|item| match &item.shape {
                    egui::Shape::Text(text)
                        if weekday_labels.contains(&text.galley.job.text.as_str()) =>
                    {
                        Some(text.fallback_color)
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(weekdays, vec![p.text; 7]);
            assert_eq!(indicator.len(), 1);
            indicator[0]
        };
        let start = indicator_left(0.0, None);
        let friday = monday.shift_days(4);
        assert_eq!(indicator_left(0.05, friday), start);
        let moving = indicator_left(0.14, friday);
        let settled = indicator_left(0.7, friday);
        assert!(start < moving && moving < settled);
    }

    #[test]
    fn weekday_arrow_keys_select_and_focus_adjacent_days() {
        for width in [360.0, 720.0] {
            let today = date("2026-01-05");
            let ctx = egui::Context::default();
            appearance::apply(&ctx);
            ctx.enable_accesskit();
            let mut selected = today;
            let mut chosen = None;
            let mut frame = |events| {
                let output = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(width, 720.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default()
                            .show(ctx, |ui| selected = picker(ui, &mut chosen, today));
                    },
                );
                (selected, output.platform_output.accesskit_update.unwrap())
            };
            let (_, initial) = frame(vec![]);
            let label = Locale::Ro.long_date(today);
            let (target, _) = initial
                .nodes
                .iter()
                .find(|(_, node)| node.label().is_some_and(|text| text.starts_with(&label)))
                .unwrap();
            let (_, focused) = frame(vec![egui::Event::AccessKitActionRequest(
                egui::accesskit::ActionRequest {
                    action: egui::accesskit::Action::Focus,
                    target: *target,
                    data: None,
                },
            )]);
            assert_eq!(focused.focus, *target);
            for (key, offset) in [
                (egui::Key::ArrowLeft, -1),
                (egui::Key::ArrowRight, 0),
                (egui::Key::PageUp, -7),
                (egui::Key::PageDown, 0),
                (egui::Key::ArrowRight, 1),
                (egui::Key::Home, 0),
                (egui::Key::End, 6),
                (egui::Key::ArrowRight, 7),
            ] {
                let (selected, frame) = frame(vec![egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }]);
                let day = today.shift_days(offset).unwrap();
                assert_eq!(selected, day);
                let label = Locale::Ro.long_date(day);
                assert!(frame.nodes.iter().any(|(id, node)| {
                    *id == frame.focus && node.label().is_some_and(|text| text.starts_with(&label))
                }));
            }
        }
    }

    #[test]
    fn a_long_timetable_date_keeps_the_lesson_count_on_one_line() {
        let today = date("2026-11-24");
        let data = PortalData::Timetable(
            Timetable::verify(
                CalendarRange::school_week(today).unwrap(),
                [Some(Lesson {
                    day: today,
                    start_minute: 540,
                    end_minute: 585,
                    subject: "Synthetic subject".into(),
                    teacher: None,
                    room: None,
                    topic: None,
                })],
            )
            .unwrap(),
        );
        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        Locale::En.apply(&ctx);
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(380.0, 600.0),
                )),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    timetable(
                        ui,
                        View::Ready(&data),
                        today,
                        SchoolClock {
                            day: today,
                            minute: 500,
                        },
                        None,
                    );
                });
            },
        );
        let badge = output
            .shapes
            .iter()
            .find_map(|item| match &item.shape {
                egui::Shape::Text(text) if text.galley.job.text == "1 lesson" => Some(text),
                _ => None,
            })
            .unwrap();
        assert_eq!(badge.galley.rows.len(), 1);
        assert!(badge.pos.x + badge.galley.size().x <= 372.0);
    }

    #[test]
    fn lesson_details_require_an_unambiguous_subject_and_ignore_a_previous_childs_action() {
        use egui::accesskit::{Action, ActionRequest, HasPopup, Role};
        use open_sime_desktop::grades::Scale;

        let day = date("2026-01-05");
        let label = "Synthetic biology";
        let scene = |teacher: &str| {
            PortalData::Timetable(
                Timetable::verify(
                    CalendarRange::school_week(day).unwrap(),
                    [Some(Lesson {
                        day,
                        start_minute: 540,
                        end_minute: 585,
                        subject: label.into(),
                        teacher: Some(teacher.into()),
                        room: None,
                        topic: None,
                    })],
                )
                .unwrap(),
            )
        };
        let subject = |label: &str, teacher: &str| Subject {
            label: label.into(),
            teacher: Some(teacher.into()),
            scale: Scale::Numeric,
            reported_average: None,
            marks: Vec::new(),
        };
        let first = scene("Synthetic teacher A");
        let second = scene("Synthetic teacher B");
        let first_report = [subject(label, "Synthetic teacher A")];
        let second_report = [subject(label, "Synthetic teacher B")];
        let other_report = [subject("Synthetic chemistry", "Synthetic teacher B")];
        let ambiguous = [
            second_report[0].clone(),
            subject(label, "Different teacher"),
        ];

        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        Locale::En.apply(&ctx);
        ctx.enable_accesskit();
        let frame = |data: &PortalData, student: &str, report: &[Subject], events| {
            let mut action = None;
            let output = ctx.run(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        action = timetable(
                            ui,
                            View::Ready(data),
                            day,
                            SchoolClock { day, minute: 400 },
                            Some(SubjectLinks {
                                student,
                                reports: [Some(report), None, None],
                            }),
                        );
                    });
                },
            );
            (action, output.platform_output.accesskit_update.unwrap())
        };
        let popup = |tree: &egui::accesskit::TreeUpdate| {
            tree.nodes.iter().find_map(|(id, node)| {
                (node.role() == Role::Button && node.has_popup() == Some(HasPopup::Dialog)).then(
                    || {
                        assert_eq!(
                            node.label(),
                            Some("Subject details for Synthetic biology, 09:00")
                        );
                        let rect = node.bounds().unwrap();
                        assert!(rect.width() >= 48.0 && rect.height() >= 48.0);
                        *id
                    },
                )
            })
        };
        let (_, original) = frame(&first, "student-a", &first_report, vec![]);
        let old_id = popup(&original).unwrap();
        let click = |id| {
            vec![egui::Event::AccessKitActionRequest(ActionRequest {
                action: Action::Click,
                target: id,
                data: None,
            })]
        };
        let (stale, switched) = frame(&second, "student-b", &second_report, click(old_id));
        assert_eq!(stale, None);
        let new_id = popup(&switched).unwrap();
        assert_ne!(old_id, new_id);
        let (valid, _) = frame(&second, "student-b", &second_report, click(new_id));
        let Some(TimetableAction::OpenSubject(selected, trigger)) = valid else {
            panic!("expected a subject action");
        };
        assert_eq!(selected, label);
        assert_eq!(trigger.value(), new_id.0);
        for unavailable in [&other_report[..], &ambiguous[..], &[]] {
            let (action, tree) = frame(&second, "student-b", unavailable, click(new_id));
            assert_eq!(action, None);
            assert_eq!(popup(&tree), None);
        }
    }

    #[test]
    fn states_roll_over_at_the_local_lesson_boundaries() {
        let day = date("2026-01-05");
        let lessons = [480, 540].map(|start_minute| Lesson {
            day,
            start_minute,
            end_minute: start_minute + 45,
            subject: "Matematică".into(),
            teacher: None,
            room: None,
            topic: None,
        });
        let clock = SchoolClock { day, minute: 480 };
        let next = next_index(&lessons, clock);
        assert_eq!(timing(&lessons[0], 0, next, clock), Timing::Active);
        assert_eq!(timing(&lessons[1], 1, next, clock), Timing::Next);
        let clock = SchoolClock {
            minute: 525,
            ..clock
        };
        assert_eq!(timing(&lessons[0], 0, next, clock), Timing::Past);
        let clock = SchoolClock {
            day: date("2026-01-04"),
            minute: 1000,
        };
        assert_eq!(next_index(&lessons, clock), None);
        assert_eq!(timing(&lessons[0], 0, None, clock), Timing::Scheduled);
    }

    fn visible_text(locale: Locale, view: View<'_, PortalData>, day: LocalDate) -> String {
        visible_text_on(locale, view, day, day)
    }

    fn visible_text_on(
        locale: Locale,
        view: View<'_, PortalData>,
        day: LocalDate,
        today: LocalDate,
    ) -> String {
        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        locale.apply(&ctx);
        let mut view = Some(view);
        let output = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                timetable(
                    ui,
                    view.take().unwrap(),
                    day,
                    SchoolClock {
                        day: today,
                        minute: 0,
                    },
                    None,
                );
            });
        });
        output
            .shapes
            .into_iter()
            .filter_map(|item| match item.shape {
                egui::Shape::Text(shape) => Some(shape.galley.job.text.clone()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn portal_lesson_notes_appear_on_the_corresponding_timetable_cards() {
        use open_sime_desktop::portal::{client::CalendarDocuments, documents::Documents};

        let day = date("2026-10-23");
        let body = include_str!("../tests/fixtures/calendar_lesson_notes.json");
        let rows = Documents.calendar_rows(body).unwrap();
        let range = CalendarRange::school_week(day).unwrap();
        let timetable = Timetable::verify(range, rows).unwrap();
        let schedule = PortalData::Timetable(timetable);
        let text = visible_text(Locale::Ro, View::Ready(&schedule), day);
        assert!(text.contains("Fișă sintetică Exercițiul 2."));
        assert!(text.contains("Recapitulare sintetică."));
        assert!(!text.contains("Duplicat sintetic."));
        assert!(
            !visible_text(Locale::Ro, View::Ready(&schedule), date("2026-10-22"))
                .contains("Fișă sintetică")
        );
    }

    #[test]
    fn timetable_shows_breaks_only_after_all_overlapping_lessons_end() {
        let day = date("2026-01-05");
        let rows =
            [(480, 600), (510, 525), (540, 555), (610, 650)].map(|(start_minute, end_minute)| {
                Some(Lesson {
                    day,
                    start_minute,
                    end_minute,
                    subject: "Lecție sintetică".into(),
                    teacher: None,
                    room: None,
                    topic: None,
                })
            });
        let schedule = PortalData::Timetable(
            Timetable::verify(CalendarRange::school_week(day).unwrap(), rows).unwrap(),
        );
        let locale = Locale::Ro;
        let format_break =
            |minutes| locale.format(Message::BreakText, &[("time", locale.minutes(minutes))]);
        let text = visible_text(locale, View::Ready(&schedule), day);
        assert!(text.contains(&format_break(10)));
        assert!(!text.contains(&format_break(15)));
        assert!(!text.contains(&format_break(55)));
    }

    #[test]
    fn verified_free_days_use_weekend_wishes_only_for_today_on_a_weekend() {
        let friday = date("2026-01-09");
        let sunday = date("2026-01-11");
        let range = CalendarRange::school_week(friday).unwrap();
        let empty = PortalData::Timetable(Timetable::verify(range, []).unwrap());

        let weekday = visible_text(Locale::Ro, View::Ready(&empty), friday);
        assert!(weekday.contains("Azi ai liber!"));
        assert!(weekday.contains("Bucură-te de ziua ta!"));
        assert!(!weekday.contains("weekend"));

        let weekend = visible_text(Locale::Ro, View::Ready(&empty), sunday);
        assert!(weekend.contains("Azi ai liber!"));
        assert!(weekend.contains("Bucură-te de weekend!"));

        let browsing = visible_text_on(Locale::Ro, View::Ready(&empty), sunday, friday);
        assert!(browsing.contains("Zi liberă"));
        assert!(browsing.contains("Nu ai ore în această zi."));
        assert!(!browsing.contains("Azi ai liber!"));
        assert!(!browsing.contains("Bucură-te de weekend!"));
    }

    #[test]
    fn empty_copy_requires_verified_coverage_and_cached_status_is_visible() {
        let day = date("2026-01-05");
        let range = CalendarRange::school_week(day).unwrap();
        let empty = PortalData::Timetable(Timetable::verify(range, []).unwrap());
        for locale in [Locale::Ro, Locale::Ru, Locale::En] {
            let empty_label = locale.text(Message::NoLessonsTodayTitle);
            let visible = |view, day| visible_text(locale, view, day);
            let confirmed = visible(View::Ready(&empty), day);
            assert!(confirmed.contains(empty_label));
            assert!(confirmed.contains(&locale.long_date(day)));
            assert!(!visible(View::Ready(&empty), date("2026-01-12")).contains(empty_label));

            let loading = visible(
                View::Loading {
                    previous: None,
                    preview: None,
                },
                day,
            );
            assert!(loading.contains(locale.text(Message::ScheduleLoading)));
            assert!(!loading.contains(empty_label));
            let unavailable = visible(
                View::Unavailable {
                    error: LoadError::Incomplete,
                    previous: None,
                },
                day,
            );
            assert!(unavailable.contains(locale.text(Message::ScheduleIncomplete)));
            assert!(!unavailable.contains(empty_label));
            let mismatched = visible(
                View::Unavailable {
                    error: LoadError::StudentMismatch,
                    previous: None,
                },
                day,
            );
            assert!(mismatched.contains(locale.text(Message::ErrStudentMismatch)));
            assert!(!mismatched.contains(empty_label));
            let rate_limited = visible(
                View::Unavailable {
                    error: LoadError::RateLimited {
                        retry_after: std::time::Duration::from_secs(30),
                    },
                    previous: None,
                },
                day,
            );
            assert!(rate_limited.contains(locale.text(Message::PortalBusy)));
            assert!(!rate_limited.contains(locale.text(Message::ScheduleLoading)));
            assert!(!rate_limited.contains(empty_label));
            let cached = visible(
                View::Unavailable {
                    error: LoadError::Network,
                    previous: Some(&empty),
                },
                day,
            );
            assert!(cached.contains(locale.text(Message::ScheduleCached)));
            assert!(cached.contains(empty_label));
        }
    }
}
