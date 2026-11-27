//! Weekday picker and lesson cards from the web Timetable view.

use eframe::egui::{self, RichText};

use open_sime_native::{
    LoadError, View,
    portal::client::PortalData,
    timetable::{CalendarRange, Lesson, LocalDate},
};

use crate::appearance::{self, Palette};

const SHORT_DAYS: [&str; 5] = ["Lu", "Ma", "Mi", "Jo", "Vi"];
const DAYS: [&str; 7] = [
    "Luni",
    "Marți",
    "Miercuri",
    "Joi",
    "Vineri",
    "Sâmbătă",
    "Duminică",
];
const MONTHS: [&str; 12] = [
    "ianuarie",
    "februarie",
    "martie",
    "aprilie",
    "mai",
    "iunie",
    "iulie",
    "august",
    "septembrie",
    "octombrie",
    "noiembrie",
    "decembrie",
];

pub fn short_date(day: LocalDate) -> String {
    let (month, number) = day.month_and_day();
    let names = [
        "ian.", "feb.", "mar.", "apr.", "mai", "iun.", "iul.", "aug.", "sept.", "oct.", "nov.",
        "dec.",
    ];
    format!("{number} {}", names[usize::from(month - 1)])
}

pub fn hour(minute: u16) -> String {
    format!("{:02}:{:02}", minute / 60, minute % 60)
}

pub fn long_date(day: LocalDate) -> String {
    let (month, number) = day.month_and_day();
    format!(
        "{}, {number} {}",
        DAYS[usize::try_from(day.days_since_monday()).unwrap()],
        MONTHS[usize::from(month - 1)],
    )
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

pub fn picker(ui: &mut egui::Ui, selected: &mut LocalDate, today: LocalDate) {
    let Some(week) = SchoolWeek::current(today) else {
        return;
    };
    *selected = week.selected(*selected, today);
    let p = Palette::current(ui.ctx());
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), 64.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            let compact = ui.available_width() < 340.0;
            let arrow_width = if compact { 40.0 } else { 48.0 };
            let gap = if ui.available_width() < 370.0 {
                3.0
            } else {
                6.0
            };
            ui.spacing_mut().item_spacing.x = gap;
            let width = ((ui.available_width() - 2.0 * arrow_width - 6.0 * gap) / 5.0).max(0.0);
            let previous = week.step(*selected, -1);
            let next = week.step(*selected, 1);
            let arrow = |ui: &mut egui::Ui, target: Option<LocalDate>, glyph, title| {
                let response = ui
                    .add_enabled(
                        target.is_some(),
                        appearance::pill(
                            appearance::display(glyph, 24.0),
                            p.secondary_container,
                            24,
                        )
                        .stroke(p.control_border())
                        .min_size(egui::vec2(arrow_width, 48.0)),
                    )
                    .on_hover_text(title);
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Button, target.is_some(), title)
                });
                response.clicked().then_some(target).flatten()
            };
            if let Some(previous) = arrow(ui, previous, "‹", "Ziua anterioară") {
                *selected = previous;
            }
            for (index, label) in SHORT_DAYS.into_iter().enumerate() {
                let Some(day) = week.first.shift_days(index as i8) else {
                    break;
                };
                let active = day == *selected;
                let full_date = if day == today {
                    format!("{} · Astăzi", long_date(day))
                } else {
                    long_date(day)
                };
                let (fill, foreground, radius) = if active {
                    (p.primary, p.on_primary, 16)
                } else {
                    (p.high, p.muted, 28)
                };
                let button = appearance::pill("", fill, radius)
                    .stroke(p.control_border())
                    .min_size(egui::vec2(width, 64.0));
                let response = ui.add(button).on_hover_text(&full_date);
                let center = response.rect.center();
                let display =
                    |size| egui::FontId::new(size, egui::FontFamily::Name("display".into()));
                ui.painter().text(
                    center - egui::vec2(0.0, 12.0),
                    egui::Align2::CENTER_CENTER,
                    label,
                    display(12.0),
                    foreground,
                );
                ui.painter().text(
                    center + egui::vec2(0.0, 6.0),
                    egui::Align2::CENTER_CENTER,
                    day.month_and_day().1,
                    display(20.0),
                    foreground,
                );
                if day == today {
                    let rect = response.rect;
                    ui.painter().circle_filled(
                        egui::pos2(rect.center().x, rect.bottom() - 8.0),
                        2.5,
                        foreground,
                    );
                }
                response.widget_info(|| {
                    egui::WidgetInfo::selected(egui::WidgetType::Button, true, active, &full_date)
                });
                if response.clicked() {
                    *selected = day;
                }
            }
            if let Some(next) = arrow(ui, next, "›", "Ziua următoare") {
                *selected = next;
            }
        },
    );
    ui.add_space(8.0);
}

pub fn timetable(ui: &mut egui::Ui, view: View<'_, PortalData>, day: LocalDate, now: SchoolClock) {
    let lessons = day_lessons(&view, day);
    let p = Palette::current(ui.ctx());
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().interact_size.y = 0.0;
        ui.label(appearance::display(long_date(day), 24.0));
        if day == now.day {
            chip(ui, "Astăzi", p.primary_container, p.on_primary_container);
        }
        if let Some(lessons) = lessons.filter(|lessons| !lessons.is_empty()) {
            let count = if lessons.len() == 1 {
                "1 oră".into()
            } else {
                format!("{} ore", lessons.len())
            };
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
                        ui.label(appearance::display("Nicio oră în orar", 17.0));
                        ui.label(
                            RichText::new("Pentru această zi nu există lecții programate.")
                                .color(p.muted),
                        );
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
        View::Loading { previous } | View::Unavailable { previous, .. } => *previous,
        View::Idle => None,
    };
    match data {
        Some(PortalData::Timetable(data)) => data.day(day),
        _ => None,
    }
}

pub fn notice(ui: &mut egui::Ui, view: &View<'_, PortalData>, verified: bool) {
    let p = Palette::current(ui.ctx());
    match (view, verified) {
        (View::Idle | View::Loading { .. }, false) => {
            ui.horizontal(|ui| {
                appearance::spinner(ui);
                ui.label("Se încarcă orarul…");
            });
        }
        (View::Loading { .. } | View::Unavailable { .. }, true) => {
            ui.label(
                RichText::new("Orar verificat anterior. Actualizarea nu este încă disponibilă.")
                    .color(p.muted),
            );
        }
        (view, false) => {
            let notice = if matches!(
                view,
                View::Ready(_)
                    | View::Unavailable {
                        error: LoadError::Incomplete | LoadError::StudentMismatch,
                        ..
                    }
            ) {
                "Orarul primit este incomplet sau nu poate fi verificat. Încearcă sincronizarea din nou."
            } else {
                "Orarul nu a putut fi actualizat. Încearcă sincronizarea din nou."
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
    let p = Palette::current(ui.ctx());
    let next = next_index(lessons, now);
    let mut previous_end = 0;
    for (index, lesson) in lessons.iter().enumerate() {
        let gap = lesson.start_minute.saturating_sub(previous_end);
        if index > 0 && gap >= 5 {
            ui.horizontal(|ui| {
                ui.spacing_mut().interact_size.y = 0.0;
                ui.add_space(96.0);
                ui.label(
                    RichText::new(format!("Pauză {}", minutes(gap)))
                        .size(13.0)
                        .color(p.muted),
                );
            });
        }
        lesson_card(
            ui,
            lesson,
            index + 1,
            timing(lesson, index, next, now),
            now.minute,
            p,
        );
        previous_end = lesson.end_minute;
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
    let (fill, text, subdued, radius, status) = match timing {
        Timing::Past => (p.low, p.muted, p.muted, 24, Some("Încheiată")),
        Timing::Next => (
            p.tertiary_container,
            p.on_tertiary_container,
            p.on_tertiary_container,
            24,
            Some("Urmează"),
        ),
        Timing::Active => (
            p.primary,
            p.on_primary,
            p.on_primary,
            32,
            Some("În desfășurare"),
        ),
        Timing::Scheduled => (p.container, p.text, p.muted, 24, None),
    };
    egui::Frame::new()
        .fill(fill)
        .stroke(p.control_border())
        .corner_radius(radius)
        .inner_margin(16)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().interact_size.y = 0.0;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                ui.vertical(|ui| {
                    ui.set_width(64.0);
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.label(appearance::display(hour(lesson.start_minute), 18.0).color(text));
                    ui.label(
                        RichText::new(hour(lesson.end_minute))
                            .size(14.0)
                            .color(subdued),
                    );
                    ui.label(
                        RichText::new(format!("Ora {period}"))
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
                            RichText::new(format!(
                                "Mai sunt {}",
                                minutes(lesson.end_minute - minute)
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
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(16.0), egui::Sense::hover());
        let center = rect.center();
        if room {
            ui.painter().add(egui::Shape::convex_polygon(
                [
                    egui::vec2(-4.5, -1.0),
                    egui::vec2(4.5, -1.0),
                    egui::vec2(0.0, 7.0),
                ]
                .map(|offset| center + offset)
                .to_vec(),
                color,
                egui::Stroke::NONE,
            ));
            ui.painter().circle_stroke(
                center - egui::vec2(0.0, 3.0),
                3.2,
                egui::Stroke::new(2.5_f32, color),
            );
        } else {
            ui.painter()
                .circle_filled(center - egui::vec2(0.0, 3.5), 3.0, color);
            ui.painter().rect_filled(
                egui::Rect::from_center_size(center + egui::vec2(0.0, 4.0), egui::vec2(12.0, 5.0)),
                2.0,
                color,
            );
        }
        ui.label(RichText::new(label).size(14.0).color(color));
    });
}

pub fn minutes(total: u16) -> String {
    match (total / 60, total % 60) {
        (0, min) => format!("{min} min"),
        (hours, 0) => format!("{hours} h"),
        (hours, min) => format!("{hours} h {min} min"),
    }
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
        assert_eq!(long_date(monday), "Luni, 29 decembrie");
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

    fn visible_text(view: View<'_, PortalData>, day: LocalDate) -> String {
        let ctx = egui::Context::default();
        appearance::apply(&ctx);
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
    fn empty_copy_requires_verified_coverage_and_cached_status_is_visible() {
        let day = date("2026-01-05");
        let range = CalendarRange::school_week(day).unwrap();
        let empty = PortalData::Timetable(Timetable::verify(range, []).unwrap());
        assert!(visible_text(View::Ready(&empty), day).contains("Nicio oră în orar"));
        assert!(
            !visible_text(View::Ready(&empty), date("2026-01-12")).contains("Nicio oră în orar")
        );
        let loading = visible_text(View::Loading { previous: None }, day);
        assert!(loading.contains("Se încarcă orarul"));
        assert!(!loading.contains("Nicio oră în orar"));
        let error = View::Unavailable {
            error: LoadError::Incomplete,
            previous: None,
        };
        let unavailable = visible_text(error, day);
        assert!(unavailable.contains("Orarul primit este incomplet"));
        assert!(!unavailable.contains("Nicio oră în orar"));
        let error = View::Unavailable {
            error: LoadError::Network,
            previous: Some(&empty),
        };
        let cached = visible_text(error, day);
        assert!(cached.contains("Orar verificat anterior"));
        assert!(cached.contains("Nicio oră în orar"));
    }
}
