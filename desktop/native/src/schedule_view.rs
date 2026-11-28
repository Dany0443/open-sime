//! Weekday picker and lesson cards from the web Timetable view.

use crate::locale::{Locale, Message};
use eframe::egui::{self, RichText};

use open_sime_native::{
    LoadError, View,
    portal::client::PortalData,
    timetable::{CalendarRange, Lesson, LocalDate},
};

use crate::{
    appearance::{self, Palette},
    icons::Icon,
};

pub fn hour(minute: u16) -> String {
    format!("{:02}:{:02}", (minute / 60) % 24, minute % 60)
}

#[derive(Clone, Copy)]
pub struct SchoolClock {
    pub day: LocalDate,
    pub minute: u16,
}

struct SchoolWeek {
    first: LocalDate,
    last: LocalDate,
}

impl SchoolWeek {
    fn current(day: LocalDate) -> Option<Self> {
        let first = CalendarRange::school_week(day).ok()?.bounds().0;
        Some(Self {
            first,
            last: first.shift_days(4)?,
        })
    }

    fn contains(&self, day: LocalDate) -> bool {
        (self.first..=self.last).contains(&day)
    }

    fn selected(&self, previous: LocalDate, today: LocalDate) -> LocalDate {
        if self.contains(previous) {
            previous
        } else if self.contains(today) {
            today
        } else {
            self.first
        }
    }

    fn step(&self, day: LocalDate, delta: i8) -> Option<LocalDate> {
        day.shift_days(delta).filter(|day| self.contains(*day))
    }
}

pub fn selected_weekday(previous: LocalDate, today: LocalDate) -> LocalDate {
    SchoolWeek::current(today).map_or(today, |week| week.selected(previous, today))
}

pub fn picker(ui: &mut egui::Ui, selected: &mut LocalDate, today: LocalDate) {
    let locale = Locale::current(ui.ctx());
    let Some(week) = SchoolWeek::current(today) else {
        return;
    };
    let picker_id = ui.make_persistent_id("timetable-weekdays");
    let day_id = |day| picker_id.with(day);
    let focus = ui.memory(|memory| {
        memory
            .focused()
            .filter(|_| memory.allows_interaction(ui.layer_id()))
    });
    if let Some(focus) = focus
        && let Some(day) = (0..5)
            .filter_map(|index| week.first.shift_days(index))
            .find(|day| day_id(*day) == focus)
    {
        let delta = ui.input_mut(|input| {
            if input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft) {
                Some(-1)
            } else if input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight) {
                Some(1)
            } else {
                None
            }
        });
        if let Some(delta) = delta {
            ui.memory_mut(|memory| {
                memory.move_focus(egui::FocusDirection::None);
                if let Some(day) = week.step(day, delta) {
                    *selected = day;
                    memory.request_focus(day_id(day));
                }
            });
        }
    }
    let p = Palette::current(ui.ctx());
    let width = ui.available_width();
    let arrows_inline = width >= 7.0 * 48.0;
    let day_space = if arrows_inline { width - 96.0 } else { width };
    let gaps = if arrows_inline { 6.0 } else { 4.0 };
    let gap = ((day_space - 5.0 * 48.0) / gaps).clamp(0.0, 6.0);
    let width_of_day = (day_space - gaps * gap) / 5.0;
    let step = |ui: &mut egui::Ui, selected: &mut LocalDate, delta| {
        let target = week.step(*selected, delta);
        let (icon, title) = if delta < 0 {
            (Icon::ChevronLeft, Message::PrevDay)
        } else {
            (Icon::ChevronRight, Message::NextDay)
        };
        if step_button(ui, icon, locale.text(title), target.is_some(), p)
            && let Some(day) = target
        {
            *selected = day;
        }
    };
    ui.allocate_ui_with_layout(
        egui::vec2(width, 62.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = gap;
            if arrows_inline {
                step(ui, selected, -1);
            }
            for (index, label) in locale.weekdays_short().into_iter().enumerate() {
                let Some(day) = week.first.shift_days(index as i8) else {
                    break;
                };
                let active = day == *selected;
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
                let (_, rect) = ui.allocate_space(egui::vec2(width_of_day, 62.0));
                let response = ui.interact(rect, day_id(day), egui::Sense::click());
                let options = appearance::options(ui.ctx());
                let progress = ui.ctx().animate_bool_with_time_and_easing(
                    response.id,
                    active,
                    if options.reduce_motion || options.high_contrast {
                        0.0
                    } else {
                        0.36
                    },
                    |value| crate::cubic_ease(value, 0.16, 0.3),
                );
                let pressed = response.is_pointer_button_down_on();
                let radius = if pressed {
                    if active { 8 } else { 16 }
                } else {
                    egui::lerp(24.0..=16.0, progress).round() as u8
                };
                let paint = ui.painter().with_clip_rect(rect);
                paint.rect_filled(rect, radius, p.high);
                if progress > 0.0 {
                    paint.rect_filled(rect, radius, p.primary.gamma_multiply(progress));
                }
                if response.hovered() || pressed {
                    let amount = if pressed { 0.12 } else { 0.08 };
                    paint.rect_filled(rect, radius, p.text.gamma_multiply(amount));
                }
                let outline = if response.has_focus() {
                    egui::Stroke::new(2.0_f32, if active { p.on_primary } else { p.primary })
                } else {
                    p.control_border()
                };
                paint.rect_stroke(rect, radius, outline, egui::StrokeKind::Inside);
                let foreground = if active { p.on_primary } else { p.muted };
                let display =
                    |size| egui::FontId::new(size, egui::FontFamily::Name("display".into()));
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
                    paint.circle_filled(
                        rect.center_bottom() - egui::vec2(0.0, 5.0),
                        2.5,
                        foreground,
                    );
                }
                response.widget_info(|| {
                    egui::WidgetInfo::selected(egui::WidgetType::Button, true, active, &full_date)
                });
                if response.on_hover_text(full_date).clicked() {
                    *selected = day;
                }
            }
            if arrows_inline {
                step(ui, selected, 1);
            }
        },
    );
    if !arrows_inline {
        ui.horizontal(|ui| {
            step(ui, selected, -1);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                step(ui, selected, 1);
            });
        });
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
    if response.has_focus() {
        ui.painter().rect_stroke(
            response.rect,
            24,
            egui::Stroke::new(2.0_f32, p.primary),
            egui::StrokeKind::Inside,
        );
    }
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

pub fn timetable(ui: &mut egui::Ui, view: View<'_, PortalData>, day: LocalDate, now: SchoolClock) {
    let locale = Locale::current(ui.ctx());
    let lessons = day_lessons(&view, day);
    let p = Palette::current(ui.ctx());
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().interact_size.y = 0.0;
        ui.label(appearance::display(locale.long_date(day), 24.0));
        if day == now.day {
            chip(
                ui,
                locale.text(Message::Today),
                p.primary_container,
                p.on_primary_container,
            );
        }
        if let Some(lessons) = lessons.filter(|lessons| !lessons.is_empty()) {
            let count = locale.lesson_count(lessons.len());
            chip(ui, count, p.highest, p.muted);
        }
    });
    ui.add_space(4.0);
    notice(ui, &view, lessons.is_some());
    match lessons {
        Some([]) => {
            egui::Frame::new()
                .fill(p.low)
                .corner_radius(28)
                .inner_margin(egui::Margin::symmetric(20, 40))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical_centered(|ui| {
                        ui.label(appearance::display(
                            locale.text(Message::NoLessonsTitle),
                            17.0,
                        ));
                        ui.label(RichText::new(locale.text(Message::NoLessonsSub)).color(p.muted));
                    });
                });
        }
        Some(lessons) => lesson_list(ui, lessons, now),
        None => {}
    }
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
                View::Ready(_)
                | View::Unavailable {
                    error: LoadError::Incomplete | LoadError::StudentMismatch,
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

fn lesson_list(ui: &mut egui::Ui, lessons: &[Lesson], now: SchoolClock) {
    let locale = Locale::current(ui.ctx());
    let p = Palette::current(ui.ctx());
    let next = next_index(lessons, now);
    let wide = ui.ctx().content_rect().width() >= 600.0;
    let mut latest_end = 0;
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
        lesson_card(
            ui,
            lesson,
            index + 1,
            timing(lesson, index, next, now),
            now.minute,
            p,
        );
        latest_end = latest_end.max(lesson.end_minute);
    }
}

fn lesson_card(
    ui: &mut egui::Ui,
    lesson: &Lesson,
    period: usize,
    timing: Timing,
    minute: u16,
    p: Palette,
) {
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
    egui::Frame::new()
        .fill(fill)
        .stroke(p.control_border())
        .corner_radius(radius)
        .inner_margin(if wide {
            egui::Margin::symmetric(20, 18)
        } else {
            egui::Margin::same(16)
        })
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
                    if !appearance::options(ui.ctx()).simple
                        && (lesson.room.is_some() || lesson.teacher.is_some())
                    {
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
    use open_sime_native::timetable::Timetable;

    fn date(value: &str) -> LocalDate {
        value.parse().unwrap()
    }

    #[test]
    fn weekdays_follow_web_weekend_and_rollover_rules() {
        let saturday = date("2026-01-03");
        let week = SchoolWeek::current(saturday).unwrap();
        let monday = date("2025-12-29");
        let friday = date("2026-01-02");
        assert_eq!(week.selected(saturday, saturday), monday);
        assert_eq!(week.selected(friday, saturday), friday);
        assert_eq!(week.step(friday, 1), None);
        assert_eq!(week.step(monday, -1), None);
        assert_eq!(week.step(monday, 1), Some(date("2025-12-30")));
        let next_monday = date("2026-01-05");
        let next_week = SchoolWeek::current(next_monday).unwrap();
        assert_eq!(next_week.selected(friday, next_monday), next_monday);
        assert_eq!(Locale::Ro.long_date(monday), "Luni, 29 decembrie");
    }

    #[test]
    fn weekday_picker_exposes_the_selected_day_and_disabled_week_edges() {
        let today = date("2026-01-05");
        for (width, selected_day, previous_disabled, next_disabled) in [
            (280.0, today, true, false),
            (320.0, today, true, false),
            (355.0, today, true, false),
            (720.0, date("2026-01-09"), false, true),
        ] {
            let ctx = egui::Context::default();
            appearance::apply(&ctx);
            ctx.enable_accesskit();
            let mut selected = selected_day;
            let result = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width, 720.0),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| picker(ui, &mut selected, today));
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
            let previous = node(Locale::Ro.text(Message::PrevDay));
            let next = node(Locale::Ro.text(Message::NextDay));
            assert_eq!(previous.is_disabled(), previous_disabled);
            assert_eq!(next.is_disabled(), next_disabled);
            for arrow in [previous, next] {
                let rect = arrow.bounds().unwrap();
                assert!(rect.width() >= 48.0 && rect.height() >= 48.0);
                assert!(rect.x0 >= 0.0 && rect.x1 <= f64::from(width));
            }
            for index in 0..5 {
                let day = today.shift_days(index).unwrap();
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
    fn weekday_arrow_keys_select_and_focus_adjacent_days() {
        for width in [280.0, 720.0] {
            let today = date("2026-01-05");
            let ctx = egui::Context::default();
            appearance::apply(&ctx);
            ctx.enable_accesskit();
            let mut selected = today;
            let mut frame = |key: Option<egui::Key>| {
                let output = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(width, 720.0),
                        )),
                        events: key
                            .map(|key| egui::Event::Key {
                                key,
                                physical_key: None,
                                pressed: true,
                                repeat: false,
                                modifiers: egui::Modifiers::NONE,
                            })
                            .into_iter()
                            .collect(),
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default()
                            .show(ctx, |ui| picker(ui, &mut selected, today));
                    },
                );
                (selected, output.platform_output.accesskit_update.unwrap())
            };
            let (_, initial) = frame(None);
            let id = |offset| {
                let label = Locale::Ro.long_date(today.shift_days(offset).unwrap());
                initial
                    .nodes
                    .iter()
                    .find(|(_, node)| node.label().is_some_and(|text| text.starts_with(&label)))
                    .unwrap()
                    .0
            };
            let (_, focused) = frame(Some(egui::Key::Tab));
            assert_eq!(focused.focus, id(0));
            for (key, offset) in [
                (egui::Key::ArrowLeft, 0),
                (egui::Key::ArrowRight, 1),
                (egui::Key::ArrowRight, 2),
                (egui::Key::ArrowRight, 3),
                (egui::Key::ArrowRight, 4),
                (egui::Key::ArrowRight, 4),
                (egui::Key::ArrowLeft, 3),
            ] {
                let (selected, focus) = frame(Some(key));
                assert_eq!(selected, today.shift_days(offset).unwrap());
                assert_eq!(focus.focus, id(offset));
            }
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
                    SchoolClock { day, minute: 0 },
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
        use open_sime_native::portal::{client::CalendarDocuments, documents::Documents};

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
    fn empty_copy_requires_verified_coverage_and_cached_status_is_visible() {
        let day = date("2026-01-05");
        let range = CalendarRange::school_week(day).unwrap();
        let empty = PortalData::Timetable(Timetable::verify(range, []).unwrap());
        for locale in [Locale::Ro, Locale::Ru, Locale::En] {
            let empty_label = locale.text(Message::NoLessonsTitle);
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
