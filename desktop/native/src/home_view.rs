//! The web Home dashboard rendered with native widgets.

use std::{cmp::Reverse, time::Duration};

use crate::locale::{Locale, Message};
use eframe::egui::{self, Color32, RichText};
use open_sime_native::{
    View,
    attendance::ReportedTotals,
    grades::{Grade, Period},
    overview::Overview,
    portal::client::{Gradebook, PortalData},
    subject::{Homework, RecordedMark, Subject, provisional_general_average},
    timetable::{Lesson, LocalDate},
};

use crate::{
    appearance::{self, Palette},
    grade_view,
    icons::Icon,
    motion,
    schedule_view::{self, SchoolClock, Timing, chip, hour},
};

pub enum Destination {
    Grades,
    Attendance,
    Homework,
    Timetable,
    Subject(String, egui::Id),
}

pub fn home(
    ui: &mut egui::Ui,
    overview: View<'_, PortalData>,
    schedule: View<'_, PortalData>,
    grades: Option<&Gradebook>,
    now: SchoolClock,
) -> Option<Destination> {
    let locale = Locale::current(ui.ctx());
    let p = Palette::current(ui.ctx());
    let pending = matches!(
        overview,
        View::Idle
            | View::Loading {
                previous: None,
                preview: None,
            }
    );
    let overview = match crate::verified(overview) {
        Some(PortalData::Overview(data)) => Some(data.as_ref()),
        _ => None,
    };
    if overview.is_some_and(|data| data.has_cached_sections) {
        ui.label(locale.text(Message::OverviewCachedSections));
    }
    let reports = grade_view::available_reports(overview, grades);
    let mut recent = recent_marks(overview, [reports[0], reports[1]]);
    recent.truncate(5);
    let wide = ui.ctx().content_rect().width() >= 1000.0;
    ui.spacing_mut().item_spacing = egui::vec2(12.0, 12.0);
    let narrow_timetable = !wide && live(ui, &schedule, now, p);
    let metric_action = if pending && grades.is_none() {
        appearance::loading_surface(ui, 160.0);
        None
    } else {
        metrics(ui, overview, reports, recent.first().copied(), p)
    };
    let previews = |ui: &mut egui::Ui| {
        let mut mark_action = None;
        let grades = if pending && recent.is_empty() {
            appearance::loading_surface(ui, 220.0);
            false
        } else {
            panel(ui, p.low, 32, 20, |ui| {
                let destination = heading(
                    ui,
                    locale.text(Message::RecentGrades),
                    locale.text(Message::AllMarks),
                    p,
                );
                match overview.and_then(|data| data.recent_grades.as_deref()) {
                    _ if !recent.is_empty() => {
                        for (index, &(subject, mark)) in recent.iter().enumerate() {
                            let row = ui.scope(|ui| {
                                panel(ui, p.container, 24, 10, |ui| {
                                    ui.horizontal(|ui| {
                                        grade_view::badge(ui, mark, p);
                                        mark_text(
                                            ui,
                                            subject,
                                            mark,
                                            |day| locale.long_date(day),
                                            p.muted,
                                        );
                                    });
                                });
                            });
                            let id =
                                ui.make_persistent_id(("recent-mark", subject, &mark.id, index));
                            let label = mark.date.map_or_else(
                                || subject.to_owned(),
                                |day| format!("{subject} · {}", locale.long_date(day)),
                            );
                            let has_details = grade_view::has_subject(reports, subject);
                            if card_action(
                                ui,
                                row.response.rect,
                                24.into(),
                                id,
                                &label,
                                p.text,
                                has_details,
                            ) {
                                mark_action = Some(if has_details {
                                    Destination::Subject(subject.to_owned(), id)
                                } else {
                                    Destination::Grades
                                });
                            }
                        }
                    }
                    Some([]) => empty(
                        ui,
                        locale.text(Message::NoGradesTitle),
                        locale.text(Message::NoGradesSub),
                        p,
                    ),
                    _ => {
                        ui.label(
                            RichText::new(locale.text(Message::RecentUnavailable)).color(p.muted),
                        );
                    }
                }
                destination
            })
        };
        let homework = if pending {
            appearance::loading_surface(ui, 200.0);
            false
        } else {
            panel(ui, p.low, 32, 20, |ui| {
                let destination = heading(
                    ui,
                    locale.text(Message::HomeworkPreview),
                    locale.text(Message::AllHomework),
                    p,
                );
                match overview.and_then(|data| data.homework.as_deref()) {
                    Some([]) => empty(
                        ui,
                        locale.text(Message::NoHomeworkTitle),
                        locale.text(Message::NoHomeworkSub),
                        p,
                    ),
                    Some(tasks) => {
                        for task in ordered_homework(tasks, now.day).into_iter().take(4) {
                            task_row(ui, task, now.day, p, true);
                        }
                    }
                    None => {
                        ui.label(
                            RichText::new(locale.text(Message::HomeworkUnavailable)).color(p.muted),
                        );
                    }
                }
                destination
            })
        };
        if mark_action.is_some() {
            mark_action
        } else if grades {
            Some(Destination::Grades)
        } else if homework {
            Some(Destination::Homework)
        } else {
            None
        }
    };

    let preview_action = if wide {
        let width = ui.available_width() - 12.0;
        ui.horizontal_top(|ui| {
            let timetable = column(ui, width * (7.0 / 12.0), |ui| live(ui, &schedule, now, p));
            let action = column(ui, width * (5.0 / 12.0), previews);
            timetable.then_some(Destination::Timetable).or(action)
        })
        .inner
    } else {
        previews(ui)
    };
    narrow_timetable
        .then_some(Destination::Timetable)
        .or(metric_action)
        .or(preview_action)
}

fn live(ui: &mut egui::Ui, schedule: &View<'_, PortalData>, now: SchoolClock, p: Palette) -> bool {
    let locale = Locale::current(ui.ctx());
    panel(ui, p.low, 32, 20, |ui| {
        let open_timetable = live_heading(ui, now.day, locale, p);
        let Some(lessons) = schedule_view::day_lessons(schedule, now.day) else {
            if matches!(schedule, View::Idle | View::Loading { .. }) {
                ui.label(RichText::new(locale.text(Message::ScheduleLoading)).color(p.muted));
            } else {
                schedule_view::notice(ui, schedule, false);
            }
            return open_timetable;
        };
        let next = schedule_view::next_index(lessons, now);
        let active = lessons
            .iter()
            .position(|lesson| lesson.start_minute <= now.minute && now.minute < lesson.end_minute);
        let hero_size = (ui.ctx().content_rect().width() * 0.06).clamp(28.0, 40.0);
        if let Some(index) = active {
            let lesson = &lessons[index];
            panel(ui, p.primary, 32, 20, |ui| {
                lesson_header(
                    ui,
                    lesson,
                    locale.text(Message::LiveBadge),
                    p.on_primary,
                    p.primary,
                    p.on_primary,
                );
                lesson_body(ui, lesson, hero_size, p.on_primary);
                ui.visuals_mut().extreme_bg_color = p.on_primary.gamma_multiply(0.24);
                ui.add(
                    egui::ProgressBar::new(elapsed(lesson, now.minute))
                        .desired_height(8.0)
                        .fill(p.on_primary),
                );
                ui.label(
                    RichText::new(locale.format(
                        Message::TimeLeft,
                        &[("time", locale.minutes(lesson.end_minute - now.minute))],
                    ))
                    .color(p.on_primary),
                );
            });
        } else if let Some(index) = next {
            let lesson = &lessons[index];
            panel(ui, p.tertiary_container, 32, 20, |ui| {
                let label = if index > 0 {
                    locale.text(Message::BreakBadge)
                } else {
                    locale.text(Message::NextBadge)
                };
                lesson_header(
                    ui,
                    lesson,
                    label,
                    p.tertiary,
                    p.on_tertiary,
                    p.on_tertiary_container,
                );
                lesson_body(ui, lesson, hero_size, p.on_tertiary_container);
                let prefix = if index > 0 {
                    Message::NextLessonStartsIn
                } else {
                    Message::FirstLessonStartsIn
                };
                ui.label(
                    RichText::new(locale.format(
                        prefix,
                        &[("time", locale.minutes(lesson.start_minute - now.minute))],
                    ))
                    .color(p.on_tertiary_container),
                );
            });
        } else {
            panel(ui, p.high, 32, 20, |ui| {
                let (state, title, note) =
                    if let Some(last) = lessons.iter().max_by_key(|lesson| lesson.end_minute) {
                        (
                            locale.text(Message::EndedBadge),
                            locale.text(Message::LessonsFinishedToday),
                            locale.format(
                                Message::LastLessonInfo,
                                &[
                                    ("subject", last.subject.clone()),
                                    ("end", hour(last.end_minute)),
                                ],
                            ),
                        )
                    } else {
                        let state = if now.day.days_since_monday() > 4 {
                            locale.text(Message::WeekendBadge)
                        } else {
                            locale.text(Message::FreeDayBadge)
                        };
                        let (title, note) = schedule_view::free_day_copy(locale, now.day, now.day);
                        (state, title, note.into())
                    };
                chip(ui, state, p.highest, p.muted);
                ui.label(appearance::display(title, hero_size));
                ui.label(RichText::new(note).color(p.muted));
            });
        }
        schedule_view::notice(ui, schedule, true);
        if let (Some(_), Some(index)) = (active, next) {
            let next = &lessons[index];
            panel(ui, p.container, 24, 12, |ui| {
                ui.horizontal_wrapped(|ui| {
                    chip(
                        ui,
                        locale.text(Message::NextBadge),
                        p.tertiary,
                        p.on_tertiary,
                    );
                    ui.label(appearance::display(&next.subject, 15.0));
                    ui.label(
                        RichText::new(locale.format(
                            Message::StartsAtIn,
                            &[
                                ("start", hour(next.start_minute)),
                                ("time", locale.minutes(next.start_minute - now.minute)),
                            ],
                        ))
                        .color(p.muted),
                    );
                });
            });
        }
        if !lessons.is_empty() {
            day_track(ui, lessons, now.minute, p);
            ui.spacing_mut().item_spacing.y = 2.0;
            for (index, lesson) in lessons.iter().enumerate() {
                let (background, text) = match schedule_view::timing(lesson, index, next, now) {
                    Timing::Active => (p.primary_container, p.on_primary_container),
                    Timing::Next => (p.tertiary_container, p.on_tertiary_container),
                    Timing::Past => (Color32::TRANSPARENT, p.muted),
                    Timing::Scheduled => (Color32::TRANSPARENT, p.text),
                };
                egui::Frame::new()
                    .fill(background)
                    .corner_radius(14)
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().interact_size.y = 0.0;
                            ui.label(
                                appearance::display(hour(lesson.start_minute), 15.0).color(text),
                            );
                            ui.add_space(8.0);
                            if let Some(room) = &lesson.room {
                                let room_space = (ui.available_width() * 0.2).clamp(18.0, 56.0);
                                let width = (ui.available_width() - room_space - 12.0).max(0.0);
                                ui.allocate_ui_with_layout(
                                    egui::vec2(width, 0.0),
                                    egui::Layout::top_down(egui::Align::Min),
                                    |ui| {
                                        ui.set_width(width);
                                        ui.label(RichText::new(&lesson.subject).color(text));
                                    },
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::TOP),
                                    |ui| {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(room).color(text).size(13.0),
                                            )
                                            .halign(egui::Align::LEFT)
                                            .wrap(),
                                        );
                                    },
                                );
                            } else {
                                ui.label(RichText::new(&lesson.subject).color(text));
                            }
                        });
                    });
            }
        }
        open_timetable
    })
}

fn live_heading(ui: &mut egui::Ui, day: LocalDate, locale: Locale, p: Palette) -> bool {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let width = (ui.available_width() - 56.0).max(0.0);
        column(ui, width, |ui| {
            let title = appearance::display(locale.text(Message::TodaysLessons), 20.0);
            let date = RichText::new(locale.long_date(day))
                .color(p.muted)
                .size(14.0);
            let measure = |text: RichText| {
                egui::WidgetText::from(text)
                    .into_galley(
                        ui,
                        Some(egui::TextWrapMode::Extend),
                        f32::INFINITY,
                        egui::TextStyle::Body,
                    )
                    .size()
                    .x
            };
            if measure(title.clone()) + measure(date.clone()) + 12.0 <= width {
                ui.allocate_ui_with_layout(
                    egui::vec2(width, 48.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        ui.label(title);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.add(egui::Label::new(date).halign(egui::Align::LEFT));
                        });
                    },
                );
            } else {
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.add(egui::Label::new(title).wrap());
                ui.add(egui::Label::new(date).wrap());
            }
        });
        let action =
            crate::topbar::icon_button(ui, Icon::ChevronRight, locale.text(Message::OpenTimetable));
        if action.gained_focus() && !ui.clip_rect().contains_rect(action.rect) {
            action.scroll_to_me(None);
        }
        action.clicked()
    })
    .inner
}

fn lesson_header(
    ui: &mut egui::Ui,
    lesson: &Lesson,
    title: &str,
    fill: Color32,
    fg: Color32,
    text: Color32,
) {
    ui.horizontal_wrapped(|ui| {
        chip(ui, title, fill, fg);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add(
                egui::Label::new(
                    appearance::display(
                        format!(
                            "{} - {}",
                            hour(lesson.start_minute),
                            hour(lesson.end_minute)
                        ),
                        15.0,
                    )
                    .color(text),
                )
                .halign(egui::Align::LEFT)
                .wrap(),
            );
        });
    });
}

fn lesson_body(ui: &mut egui::Ui, lesson: &Lesson, size: f32, text: Color32) {
    ui.label(appearance::display(&lesson.subject, size).color(text));
    if lesson.room.is_some() || lesson.teacher.is_some() {
        ui.horizontal_wrapped(|ui| {
            if let Some(room) = &lesson.room {
                schedule_view::meta(ui, room, true, text);
            }
            if let Some(teacher) = &lesson.teacher {
                schedule_view::meta(ui, teacher, false, text);
            }
        });
    }
}

fn elapsed(lesson: &Lesson, minute: u16) -> f32 {
    let length = lesson.end_minute - lesson.start_minute;
    f32::from(minute.saturating_sub(lesson.start_minute).min(length)) / f32::from(length)
}

fn day_track(ui: &mut egui::Ui, lessons: &[Lesson], minute: u16, p: Palette) {
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 10.0), egui::Sense::hover());
    let total: f32 = lessons
        .iter()
        .map(|l| f32::from(l.end_minute - l.start_minute))
        .sum();
    let width = (rect.width() - 4.0 * (lessons.len() - 1) as f32).max(0.0);
    let mut x = rect.left();
    for lesson in lessons {
        let segment_width = width * f32::from(lesson.end_minute - lesson.start_minute) / total;
        let segment =
            egui::Rect::from_min_size(egui::pos2(x, rect.top()), egui::vec2(segment_width, 10.0));
        ui.painter()
            .rect_filled(segment, 5, p.primary.gamma_multiply(0.18));
        let progress = elapsed(lesson, minute);
        if progress > 0.0 {
            let filled =
                egui::Rect::from_min_size(segment.min, egui::vec2(segment_width * progress, 10.0));
            ui.painter().rect_filled(filled, 5, p.primary);
        }
        x += segment_width + 4.0;
    }
}

fn average_star(ui: &egui::Ui, top_right: egui::Pos2, corner_radius: f32, color: Color32) {
    const TURN_SECONDS: f64 = 38.0;
    const STAR_RADIUS: f32 = 74.0;
    let center = top_right + egui::vec2(-51.0, 51.0);
    let bounds = egui::Rect::from_center_size(center, egui::Vec2::splat(STAR_RADIUS * 2.0));
    if !ui.is_rect_visible(bounds) {
        return;
    }
    let (time, not_minimized, predicted) = ui.ctx().input(|input| {
        (
            input.time,
            input.viewport().minimized != Some(true),
            Duration::from_secs_f32(input.predicted_dt),
        )
    });
    if not_minimized {
        ui.ctx()
            .request_repaint_after(Duration::from_millis(33) + predicted);
    }
    let rotation = (time.rem_euclid(TURN_SECONDS) / TURN_SECONDS) as f32 * std::f32::consts::TAU;
    let mut star = appearance::scallop_mesh(center, STAR_RADIUS, rotation, color);
    clip_average_star(&mut star, center, top_right, corner_radius);
    ui.painter().add(egui::Shape::mesh(star));
}

fn clip_average_star(
    star: &mut egui::Mesh,
    center: egui::Pos2,
    top_right: egui::Pos2,
    radius: f32,
) {
    let corner = top_right + egui::vec2(-radius, radius);
    let inside = |pos: egui::Pos2| {
        egui::vec2((pos.x - corner.x).max(0.0), (corner.y - pos.y).max(0.0)).length_sq()
            <= radius * radius
    };
    // Clamp each spoke to the straight edges or the rounded corner.
    for vertex in &mut star.vertices {
        if !inside(vertex.pos) {
            let (mut low, mut high) = (0.0, 1.0);
            for _ in 0..9 {
                let fraction = (low + high) * 0.5;
                if inside(center.lerp(vertex.pos, fraction)) {
                    low = fraction;
                } else {
                    high = fraction;
                }
            }
            vertex.pos = center.lerp(vertex.pos, low);
        }
    }
}

fn metrics(
    ui: &mut egui::Ui,
    overview: Option<&Overview>,
    reports: [Option<&[Subject]>; 3],
    last: Option<(&str, &RecordedMark)>,
    p: Palette,
) -> Option<Destination> {
    let locale = Locale::current(ui.ctx());
    let viewport_width = ui.ctx().content_rect().width();
    let wide = viewport_width >= 600.0;
    let metric = |ui: &mut egui::Ui| {
        let period = overview.map_or(Period::Unknown, |overview| overview.current_period);
        let estimate = provisional_general_average(period, reports);
        metric_card(
            ui,
            p.primary_container,
            egui::CornerRadius {
                nw: 44,
                ne: 44,
                sw: 12,
                se: 44,
            },
            |ui| {
                let top_right = ui.max_rect().right_top() + egui::vec2(20.0, -20.0);
                average_star(ui, top_right, 44.0, p.primary.gamma_multiply(0.16));
                ui.label(
                    appearance::display(locale.text(Message::GeneralAverageEstimated), 14.0)
                        .color(p.on_primary_container),
                );
                let number = estimate.as_ref().map_or("—".into(), |value| {
                    format_average(locale, value.hundredths)
                });
                ui.label(
                    appearance::display(
                        number,
                        if wide {
                            72.0
                        } else {
                            (viewport_width * 0.15).clamp(64.0, 88.0)
                        },
                    )
                    .color(p.on_primary_container),
                );
                if let Some(value) = estimate {
                    ui.horizontal_wrapped(|ui| {
                        let (label, fill, text) = match value.hundredths {
                            900.. => (
                                Message::BandTop,
                                p.success_container,
                                p.on_success_container,
                            ),
                            700.. => (
                                Message::BandGood,
                                p.success_container,
                                p.on_success_container,
                            ),
                            500.. => (Message::BandOk, p.warning_container, p.on_warning_container),
                            _ => (Message::BandLow, p.error_container, p.on_error_container),
                        };
                        metric_chip(ui, locale.text(label), fill, text);
                        let semester = if period == Period::First {
                            Message::Semester1
                        } else {
                            Message::Semester2
                        };
                        metric_chip(ui, locale.text(semester), p.highest, p.muted);
                    });
                } else {
                    ui.label(
                        RichText::new(locale.text(Message::AverageUnavailable))
                            .color(p.on_primary_container)
                            .size(13.0),
                    );
                }
            },
        )
    };
    let absences = |ui: &mut egui::Ui| {
        metric_card(ui, p.high, 32, |ui| {
            ui.label(appearance::display(locale.text(Message::TabAbsences), 14.0));
            let count = overview.and_then(yearly_attendance);
            ui.label(appearance::display(
                count.map_or("—".into(), |c| c.total.to_string()),
                if wide { 56.0 } else { 52.0 },
            ));
            let label = match count.map(|c| c.total) {
                Some(0) => locale.text(Message::NoAbsencesThisYear),
                Some(_) => locale.text(Message::InThisSchoolYear),
                None => locale.text(Message::YearAttendanceUnavailable),
            };
            ui.label(RichText::new(label).color(p.muted).size(13.0));
            if let Some(ReportedTotals {
                excused: Some(ok),
                unexcused: Some(bad),
                ..
            }) = count
                && ok + bad > 0
            {
                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 10.0),
                    egui::Sense::hover(),
                );
                let split = (rect.width() - 3.0) * (ok as f32 / (ok + bad) as f32);
                for (width, x, color) in [
                    (split, rect.left(), p.success),
                    (
                        rect.width() - split - 3.0,
                        rect.left() + split + 3.0,
                        p.error,
                    ),
                ] {
                    let segment = egui::Rect::from_min_size(
                        egui::pos2(x, rect.top()),
                        egui::vec2(width, 10.0),
                    );
                    ui.painter().rect_filled(segment, 5, color);
                }
                ui.spacing_mut().item_spacing.y = 4.0;
                for (label, count, color) in [
                    (locale.text(Message::AbsExcused), ok, p.success),
                    (locale.text(Message::AbsUnexcused), bad, p.error),
                ] {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let (dot, _) =
                            ui.allocate_exact_size(egui::Vec2::splat(8.0), egui::Sense::hover());
                        ui.painter().circle_filled(dot.center(), 4.0, color);
                        ui.label(
                            appearance::display(format!("{label} {count}"), 13.0).color(p.muted),
                        );
                    });
                }
            }
        })
    };
    let last_grade = |ui: &mut egui::Ui| {
        metric_card(
            ui,
            p.tertiary_container,
            egui::CornerRadius {
                nw: 32,
                ne: 32,
                sw: 32,
                se: 12,
            },
            |ui| {
                ui.label(
                    appearance::display(locale.text(Message::LastGrade), 14.0)
                        .color(p.on_tertiary_container),
                );
                if let Some((subject, mark)) = last {
                    ui.add_space(8.0);
                    let badge = |ui: &mut egui::Ui| grade_view::large_badge(ui, mark, p);
                    let details = |ui: &mut egui::Ui| {
                        mark_text(
                            ui,
                            subject,
                            mark,
                            |day| locale.short_date(day),
                            p.on_tertiary_container,
                        );
                    };
                    if ui.available_width() < 220.0
                        && (mark.thesis || matches!(mark.value, Grade::Qualitative(_)))
                    {
                        badge(ui);
                        details(ui);
                    } else {
                        ui.horizontal(|ui| {
                            badge(ui);
                            details(ui);
                        });
                    }
                } else {
                    let message = if overview
                        .is_some_and(|data| matches!(data.recent_grades.as_deref(), Some([])))
                    {
                        locale.text(Message::NoGradesYetShort)
                    } else {
                        locale.text(Message::LastGradeUnavailable)
                    };
                    ui.label(
                        RichText::new(message)
                            .color(p.on_tertiary_container)
                            .size(13.0),
                    );
                }
            },
        )
    };
    let [average, attendance, latest] = if wide {
        let width = (ui.available_width() - 24.0) / 3.3;
        ui.horizontal_top(|ui| {
            let average = column(ui, width * 1.3, metric);
            let attendance = column(ui, width, absences);
            let latest = column(ui, width, last_grade);
            paint_metric_row(ui, [average, attendance, latest])
        })
        .inner
    } else {
        let average = metric(ui);
        let [average] = paint_metric_row(ui, [average]);
        let width = (ui.available_width() - 12.0) / 2.0;
        let [attendance, latest] = ui
            .horizontal_top(|ui| {
                let attendance = column(ui, width, absences);
                let latest = column(ui, width, last_grade);
                paint_metric_row(ui, [attendance, latest])
            })
            .inner;
        [average, attendance, latest]
    };
    let subject = last.map(|(subject, _)| subject);
    let has_details = subject.is_some_and(|subject| grade_view::has_subject(reports, subject));
    let latest_label = locale.text(Message::LastGrade);
    let latest_label = subject.map_or_else(
        || latest_label.to_owned(),
        |subject| format!("{latest_label} · {subject}"),
    );
    let latest_id = ui.make_persistent_id(("home-metric", "latest"));
    let latest_action = subject
        .filter(|_| has_details)
        .map_or(Destination::Grades, |label| {
            Destination::Subject(label.to_owned(), latest_id)
        });
    let mut action = None;
    for (card, id, label, foreground, destination) in [
        (
            average,
            ui.make_persistent_id(("home-metric", "average")),
            locale.text(Message::GeneralAverageEstimated),
            p.on_primary_container,
            Destination::Grades,
        ),
        (
            attendance,
            ui.make_persistent_id(("home-metric", "attendance")),
            locale.text(Message::TabAbsences),
            p.text,
            Destination::Attendance,
        ),
        (
            latest,
            latest_id,
            &latest_label,
            p.on_tertiary_container,
            latest_action,
        ),
    ] {
        if card_action(
            ui,
            card.rect,
            card.radius,
            id,
            label,
            foreground,
            matches!(destination, Destination::Subject(..)),
        ) {
            action = Some(destination);
        }
    }
    action
}

fn metric_chip(ui: &mut egui::Ui, label: impl Into<String>, fill: Color32, text: Color32) {
    let label = label.into();
    let galley = ui.painter().layout_no_wrap(
        label.clone(),
        egui::FontId::new(12.0, egui::FontFamily::Name("display".into())),
        text,
    );
    let (rect, response) =
        ui.allocate_exact_size(galley.size() + egui::vec2(18.0, 8.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 13, fill);
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, text);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &label));
}

struct MetricCard {
    shape: egui::layers::ShapeIdx,
    rect: egui::Rect,
    fill: Color32,
    radius: egui::CornerRadius,
}

fn metric_card(
    ui: &mut egui::Ui,
    fill: Color32,
    radius: impl Into<egui::CornerRadius>,
    render: impl FnOnce(&mut egui::Ui),
) -> MetricCard {
    let shape = ui.painter().add(egui::Shape::Noop);
    let rect = egui::Frame::new()
        .inner_margin(20)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(120.0);
            ui.spacing_mut().interact_size.y = 0.0;
            ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
            render(ui);
        })
        .response
        .rect;
    MetricCard {
        shape,
        rect,
        fill,
        radius: radius.into(),
    }
}

fn paint_metric_row<const N: usize>(ui: &egui::Ui, mut cards: [MetricCard; N]) -> [MetricCard; N] {
    let bottom = cards
        .iter()
        .map(|card| card.rect.bottom())
        .fold(f32::NEG_INFINITY, f32::max);
    let border = Palette::current(ui.ctx()).control_border();
    for card in &mut cards {
        card.rect = card.rect.with_max_y(bottom);
        ui.painter().set(
            card.shape,
            egui::epaint::RectShape::new(
                card.rect,
                card.radius,
                card.fill,
                border,
                egui::StrokeKind::Inside,
            ),
        );
    }
    cards
}

fn card_action(
    ui: &egui::Ui,
    rect: egui::Rect,
    radius: egui::CornerRadius,
    id: egui::Id,
    label: &str,
    foreground: Color32,
    opens_dialog: bool,
) -> bool {
    let response = ui
        .interact(rect, id, egui::Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, response.enabled(), label)
    });
    if opens_dialog {
        ui.ctx().accesskit_node_builder(id, |node| {
            node.set_has_popup(egui::accesskit::HasPopup::Dialog);
        });
    }
    if response.gained_focus() && !ui.clip_rect().contains_rect(rect) {
        response.scroll_to_me(None);
    }
    if ui.is_rect_visible(rect) {
        let hover = motion::selection(
            ui.ctx(),
            id.with("hover"),
            response.hovered(),
            motion::EFFECTS,
        );
        let press = motion::selection(
            ui.ctx(),
            id.with("press"),
            response.is_pointer_button_down_on(),
            motion::EFFECTS,
        );
        let opacity = (0.08 * hover + 0.12 * press).clamp(0.0, 0.12);
        let stroke = if appearance::focus_visible(&response) {
            egui::Stroke::new(2.0_f32, foreground)
        } else {
            egui::Stroke::NONE
        };
        if opacity > 0.0 || stroke != egui::Stroke::NONE {
            ui.painter().rect(
                rect,
                radius,
                foreground.gamma_multiply(opacity),
                stroke,
                egui::StrokeKind::Inside,
            );
        }
    }
    response.clicked()
}

fn panel<R>(
    ui: &mut egui::Ui,
    fill: Color32,
    radius: impl Into<egui::CornerRadius>,
    padding: i8,
    render: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    egui::Frame::new()
        .fill(fill)
        .stroke(Palette::current(ui.ctx()).control_border())
        .corner_radius(radius)
        .inner_margin(padding)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().interact_size.y = 0.0;
            render(ui)
        })
        .inner
}

fn column<R>(ui: &mut egui::Ui, width: f32, render: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.allocate_ui_with_layout(
        egui::vec2(width, 0.0),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            ui.set_width(width);
            render(ui)
        },
    )
    .inner
}

fn heading(ui: &mut egui::Ui, title: &str, link: &str, p: Palette) -> bool {
    let width = ui.available_width();
    let action_width = ui
        .painter()
        .layout_no_wrap(
            link.to_owned(),
            egui::FontId::new(14.0, egui::FontFamily::Name("display".into())),
            p.primary,
        )
        .size()
        .x
        + 16.0;
    let action_width = action_width.clamp(48.0, width.max(48.0));
    let button = |ui: &mut egui::Ui, height| {
        ui.add_sized(
            [action_width, height],
            egui::Button::new(appearance::display(link, 14.0).color(p.primary))
                .frame(false)
                .wrap(),
        )
        .clicked()
    };
    let title_width = width - action_width - 12.0;
    if title_width < 80.0 {
        ui.add(egui::Label::new(appearance::display(title, 20.0)).wrap());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            button(ui, 48.0)
        })
        .inner
    } else {
        let text = ui.painter().layout(
            title.to_owned(),
            egui::FontId::new(20.0, egui::FontFamily::Name("display".into())),
            p.text,
            title_width,
        );
        let height = text.size().y.max(48.0);
        ui.allocate_ui_with_layout(
            egui::vec2(width, height),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                let (rect, label) =
                    ui.allocate_exact_size(egui::vec2(title_width, height), egui::Sense::hover());
                label.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Label, true, title)
                });
                ui.painter().galley(
                    rect.left_center() - egui::vec2(0.0, text.size().y * 0.5),
                    text,
                    p.text,
                );
                button(ui, height)
            },
        )
        .inner
    }
}

fn empty(ui: &mut egui::Ui, title: &str, body: &str, p: Palette) {
    ui.vertical_centered(|ui| {
        ui.add_space(24.0);
        ui.label(appearance::display(title, 17.0));
        ui.label(RichText::new(body).color(p.muted));
        ui.add_space(24.0);
    });
}

fn mark_text(
    ui: &mut egui::Ui,
    name: &str,
    mark: &RecordedMark,
    date: impl FnOnce(LocalDate) -> String,
    color: Color32,
) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.add(egui::Label::new(appearance::display(name, 15.0).color(color)).wrap());
        if let Some(day) = mark.date {
            ui.label(RichText::new(date(day)).color(color).size(13.0));
        }
    });
}

pub fn task_row(ui: &mut egui::Ui, task: &Homework, today: LocalDate, p: Palette, compact: bool) {
    let locale = Locale::current(ui.ctx());
    egui::Frame::new()
        .fill(p.container)
        .stroke(p.control_border())
        .corner_radius(24)
        .inner_margin(egui::Margin::symmetric(16, 14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 6.0;
            let width = ui.available_width();
            let subject = appearance::display(&task.subject, 15.0);
            if let Some(day) = task.due {
                let label = format!(
                    "{}, {}",
                    locale.relative_day(day, today),
                    locale.short_date(day)
                );
                let (fill, text) = match day.days_since(today) {
                    ..0 => (p.highest, p.muted),
                    0 | 1 => (p.warning_container, p.on_warning_container),
                    _ => (p.primary_container, p.on_primary_container),
                };
                let measure = |label: RichText| {
                    egui::WidgetText::from(label)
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
                let badge_width = measure(appearance::display(&label, 12.0)) + 18.0;
                if measure(subject.clone()) + badge_width + 12.0 <= width {
                    ui.allocate_ui_with_layout(
                        egui::vec2(width, 24.0),
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 12.0;
                            ui.allocate_ui_with_layout(
                                egui::vec2(badge_width, 24.0),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| chip(ui, label, fill, text),
                            );
                            ui.allocate_ui_with_layout(
                                egui::vec2(ui.available_width(), 24.0),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| ui.label(subject),
                            );
                        },
                    );
                } else {
                    ui.add(egui::Label::new(subject).wrap());
                    chip(ui, label, fill, text);
                }
            } else {
                ui.add(egui::Label::new(subject).wrap());
            }
            let mut description = egui::text::LayoutJob::simple(
                task.description.clone(),
                egui::FontId::proportional(15.0),
                p.muted,
                width,
            );
            if compact {
                description.wrap.max_rows = 2;
            }
            ui.label(description);
        });
}

pub fn homework(
    ui: &mut egui::Ui,
    tasks: Option<&[Homework]>,
    today: LocalDate,
    filter: Option<(&str, bool)>,
) -> bool {
    let p = Palette::current(ui.ctx());
    let locale = Locale::current(ui.ctx());
    let clear = filter.is_some_and(|(subject, focus)| {
        let title = locale.format(
            Message::HomeworkForSubject,
            &[("subject", subject.to_owned())],
        );
        let action = ui
            .horizontal_wrapped(|ui| {
                appearance::heading(ui, &title, 20.0, 2);
                ui.add(
                    appearance::pill(
                        appearance::display(locale.text(Message::AllHomework), 14.0)
                            .color(p.on_secondary_container),
                        p.secondary_container,
                        24,
                    )
                    .stroke(p.control_border())
                    .min_size(egui::vec2(120.0, 48.0)),
                )
            })
            .inner;
        if focus {
            action.request_focus();
        }
        ui.add_space(8.0);
        action.clicked()
    });
    let Some(tasks) = tasks else {
        ui.label(RichText::new(locale.text(Message::HomeworkUnavailable)).color(p.muted));
        return clear;
    };
    let mut tasks: Vec<_> = tasks
        .iter()
        .filter(|task| filter.is_none_or(|(subject, _)| task.subject == subject))
        .collect();
    if tasks.is_empty() {
        panel(ui, p.low, 32, 20, |ui| {
            empty(
                ui,
                locale.text(Message::NoHomeworkTitle),
                locale.text(if filter.is_some() {
                    Message::SubjectHomeworkEmpty
                } else {
                    Message::NoHomeworkListSub
                }),
                p,
            )
        });
        return clear;
    }
    sort_homework(&mut tasks, today);
    for (index, group) in tasks
        .chunk_by(|left, right| left.due == right.due)
        .enumerate()
    {
        if index > 0 {
            ui.add_space(16.0);
        }
        let title = match group[0].due {
            Some(due) => format!(
                "{}, {}",
                locale.relative_day(due, today),
                locale.long_date(due)
            ),
            None => locale.text(Message::NoDueDate).to_owned(),
        };
        appearance::heading(ui, &title, 15.0, 2);
        for task in group {
            task_row(ui, task, today, p, false);
        }
    }
    clear
}

pub fn ordered_homework(tasks: &[Homework], today: LocalDate) -> Vec<&Homework> {
    let mut tasks: Vec<_> = tasks.iter().collect();
    sort_homework(&mut tasks, today);
    tasks
}

pub fn sort_homework(tasks: &mut [&Homework], today: LocalDate) {
    tasks.sort_by(|left, right| match (left.due, right.due) {
        (Some(a), Some(b)) if a < today && b < today => b.cmp(&a),
        (Some(a), Some(b)) => (a < today, a).cmp(&(b < today, b)),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    });
}

#[cfg(test)]
fn available_reports<'a>(
    overview: Option<&'a Overview>,
    book: Option<&'a Gradebook>,
) -> [Option<&'a [Subject]>; 3] {
    grade_view::available_reports(overview, book)
}

fn recent_marks<'a>(
    overview: Option<&'a Overview>,
    reports: [Option<&'a [Subject]>; 2],
) -> Vec<(&'a str, &'a RecordedMark)> {
    let mut recent = Vec::new();
    if let Some(grades) = overview.and_then(|data| data.recent_grades.as_deref()) {
        recent.extend(
            grades
                .iter()
                .map(|grade| (grade.subject.as_str(), &grade.mark)),
        );
    }
    // A verified report can include a mark that has not reached the dashboard
    // widget yet. Keep the dashboard's records on overlapping dates, since the
    // two sources do not provide a shared mark identity.
    let newest_dashboard = recent.iter().filter_map(|(_, mark)| mark.date).max();
    for subject in reports.into_iter().flatten().flatten() {
        recent.extend(
            subject
                .marks
                .iter()
                .filter(|mark| {
                    mark.date
                        .is_some_and(|day| newest_dashboard.is_none_or(|latest| day > latest))
                })
                .map(|mark| (subject.label.as_str(), mark)),
        );
    }
    recent.sort_by_key(|(_, mark)| Reverse(mark.date));
    recent
}

fn yearly_attendance(overview: &Overview) -> Option<ReportedTotals> {
    let first = overview.attendance.first?;
    let second = overview.attendance.second?;
    let total = first.total.checked_add(second.total)?;
    let excused = first
        .excused
        .zip(second.excused)
        .and_then(|(a, b)| a.checked_add(b));
    let unexcused = first
        .unexcused
        .zip(second.unexcused)
        .and_then(|(a, b)| a.checked_add(b));
    if matches!((excused, unexcused), (Some(a), Some(b)) if a.saturating_add(b) > total) {
        return Some(ReportedTotals {
            total,
            excused: None,
            unexcused: None,
        });
    }
    Some(ReportedTotals {
        total,
        excused,
        unexcused,
    })
}

fn format_average(locale: Locale, hundredths: u16) -> String {
    locale.decimal(format!("{}.{:02}", hundredths / 100, hundredths % 100))
}

#[cfg(test)]
mod tests {
    #[test]
    fn average_star_rotates_and_stays_inside_the_rounded_corner() {
        let ctx = egui::Context::default();
        let top_right = egui::pos2(330.0, 30.0);
        let center = top_right + egui::vec2(-51.0, 51.0);
        let draw = |time| {
            ctx.run(
                egui::RawInput {
                    time: Some(time),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        super::average_star(ui, top_right, 44.0, egui::Color32::WHITE);
                    });
                },
            )
            .shapes
            .into_iter()
            .find_map(|shape| match shape.shape {
                egui::Shape::Mesh(mesh) => Some(mesh),
                _ => None,
            })
            .unwrap()
        };
        let first = draw(0.0);
        let later = draw(1.0);
        assert_eq!(first.vertices[0].pos, center);
        assert_ne!(first.vertices[1].pos, later.vertices[1].pos);
        assert_eq!(first.vertices, draw(38.0).vertices);
        let corner = top_right + egui::vec2(-44.0, 44.0);
        assert!(later.vertices.iter().all(|vertex| {
            let pos = vertex.pos;
            egui::vec2((pos.x - corner.x).max(0.0), (corner.y - pos.y).max(0.0)).length() <= 44.01
        }));
    }

    use super::*;

    #[test]
    fn home_metric_cards_expose_keyboard_actions() {
        use egui::accesskit::{Action, ActionRequest, Role};

        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        ctx.enable_accesskit();
        let now = SchoolClock {
            day: date("2026-11-24"),
            minute: 480,
        };
        let draw = |events| {
            let mut destination = None;
            let output = ctx.run(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        destination = home(
                            ui,
                            View::Unavailable {
                                previous: None,
                                error: open_sime_native::LoadError::Network,
                            },
                            View::Idle,
                            None,
                            now,
                        );
                    });
                },
            );
            (
                destination,
                output.platform_output.accesskit_update.unwrap(),
            )
        };
        let (_, tree) = draw(vec![]);
        let action = |message| {
            let target = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.role() == Role::Button && node.label() == Some(Locale::Ro.text(message))
                })
                .unwrap()
                .0;
            let (_, focused) = draw(vec![egui::Event::AccessKitActionRequest(ActionRequest {
                action: Action::Focus,
                target,
                data: None,
            })]);
            assert_eq!(focused.focus, target);
            draw(vec![egui::Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }])
            .0
        };
        assert!(matches!(
            action(Message::GeneralAverageEstimated),
            Some(Destination::Grades)
        ));
        draw(vec![egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: false,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }]);
        assert!(matches!(
            action(Message::TabAbsences),
            Some(Destination::Attendance)
        ));
    }

    #[test]
    fn home_grade_cards_open_only_an_unambiguous_subject() {
        use egui::accesskit::{Action, ActionRequest, HasPopup, Role};
        use open_sime_native::portal::{client::OverviewDocuments, documents::Documents};

        let mut overview = Documents
            .overview(include_str!(
                "../../../android/app/src/test/resources/fixtures/portal/dashboard_student_a_sanitized.html"
            ))
            .unwrap()
            .data;
        let recent = &mut overview.recent_grades.as_mut().unwrap()[0];
        recent.subject = "Synthetic biology".into();
        let subject = recent.subject.clone();
        overview.recent_grades.as_mut().unwrap().truncate(1);
        let report = Subject {
            label: subject.clone(),
            teacher: None,
            scale: open_sime_native::grades::Scale::Numeric,
            reported_average: None,
            marks: Vec::new(),
        };
        for (width, count, has_details) in [(1100.0, 1, true), (960.0, 2, false), (960.0, 0, false)]
        {
            overview.inline_grades = [Some(vec![report.clone(); count]), None];
            let data = PortalData::Overview(Box::new(overview.clone()));
            let ctx = egui::Context::default();
            appearance::apply(&ctx);
            ctx.enable_accesskit();
            let draw = |events| {
                let mut action = None;
                let output = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(width, 820.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            action = home(
                                ui,
                                View::Ready(&data),
                                View::Idle,
                                None,
                                SchoolClock {
                                    day: date("2026-11-24"),
                                    minute: 480,
                                },
                            );
                        });
                    },
                );
                (action, output.platform_output.accesskit_update.unwrap())
            };
            let (_, tree) = draw(vec![]);
            let nodes: Vec<_> = tree
                .nodes
                .iter()
                .filter(|(_, node)| {
                    node.role() == Role::Button
                        && node.label().is_some_and(|label| label.contains(&subject))
                })
                .collect();
            assert_eq!(nodes.len(), 2);
            for (target, node) in nodes {
                assert_eq!(node.has_popup(), has_details.then_some(HasPopup::Dialog));
                let action = draw(vec![egui::Event::AccessKitActionRequest(ActionRequest {
                    action: Action::Click,
                    target: *target,
                    data: None,
                })])
                .0;
                if has_details {
                    assert!(
                        matches!(action, Some(Destination::Subject(label, id)) if label == subject && id.value() == target.0)
                    );
                } else {
                    assert!(matches!(action, Some(Destination::Grades)));
                }
            }
        }
    }

    #[test]
    fn home_reserves_preview_space_while_the_overview_loads() {
        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        ctx.enable_accesskit();
        Locale::En.apply(&ctx);
        let now = SchoolClock {
            day: "2026-11-24".parse().unwrap(),
            minute: 8 * 60,
        };
        let draw = |loading| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(720.0, 900.0),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let overview = if loading {
                            View::Loading {
                                previous: None,
                                preview: None,
                            }
                        } else {
                            View::Unavailable {
                                previous: None,
                                error: open_sime_native::LoadError::Network,
                            }
                        };
                        crate::topbar::sync_progress(ui, loading);
                        home(ui, overview, View::Idle, None, now);
                    });
                },
            )
        };
        let pending = draw(true);
        use egui::accesskit::Role;
        let access = pending.platform_output.accesskit_update.as_ref().unwrap();
        let indicators: Vec<_> = access
            .nodes
            .iter()
            .filter(|(_, node)| node.role() == Role::ProgressIndicator)
            .collect();
        assert_eq!(indicators.len(), 1);
        assert_eq!(
            indicators[0].1.label(),
            Some(Locale::En.text(Message::SyncSyncing))
        );
        assert_eq!(indicators[0].1.numeric_value(), None);
        let heights: Vec<_> = pending
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Rect(rect) if rect.fill == Palette::current(&ctx).container => {
                    Some(rect.rect.height())
                }
                _ => None,
            })
            .collect();
        for height in [160.0, 200.0, 220.0] {
            assert!(heights.contains(&height));
        }
        let failed = draw(false);
        let unavailable = Locale::En.text(Message::HomeworkUnavailable);
        assert!(failed.shapes.iter().any(|shape| matches!(
            &shape.shape, egui::Shape::Text(text) if text.galley.job.text == unavailable
        )));
    }
    use open_sime_native::{
        LoadError,
        grades::{Qualifier, Scale},
        portal::SessionError,
        subject::GeneralEstimate,
        timetable::{CalendarRange, Timetable},
    };

    fn date(value: &str) -> LocalDate {
        value.parse().unwrap()
    }

    fn overview_fixture() -> Overview {
        use open_sime_native::portal::{client::OverviewDocuments, documents::Documents};
        Documents
            .overview(include_str!(
                "../../../android/app/src/test/resources/fixtures/portal/dashboard_student_a_sanitized.html"
            ))
            .unwrap()
            .data
    }

    #[test]
    fn current_semester_chip_wraps_as_a_whole_label() {
        let overview = overview_fixture();
        let subjects = [Subject {
            label: "Synthetic mathematics".into(),
            teacher: None,
            scale: Scale::Numeric,
            reported_average: None,
            marks: vec![RecordedMark {
                id: "synthetic-1".into(),
                value: Grade::Numeric(900),
                label: "9".into(),
                date: None,
                period: Period::First,
                thesis: false,
                assessment: None,
            }],
        }];
        for locale in [Locale::Ro, Locale::Ru, Locale::En] {
            let ctx = egui::Context::default();
            appearance::apply(&ctx);
            locale.apply(&ctx);
            let p = Palette::current(&ctx);
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1000.0, 720.0),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(12.0, 12.0);
                        column(ui, 672.0, |ui| {
                            metrics(ui, Some(&overview), [Some(&subjects), None, None], None, p)
                        });
                    });
                },
            );
            let card = output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Rect(rect) if rect.fill == p.primary_container => Some(rect.rect),
                    _ => None,
                })
                .unwrap();
            let label = locale.text(Message::Semester1);
            let text = output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.job.text == label => Some(text),
                    _ => None,
                })
                .unwrap();
            assert_eq!(text.galley.rows.len(), 1);
            assert!(card.contains_rect(egui::Rect::from_min_size(text.pos, text.galley.size())));
        }
    }

    #[test]
    fn home_metric_cards_share_row_height_at_both_breakpoints() {
        for width in [400.0, 760.0] {
            let ctx = egui::Context::default();
            appearance::apply(&ctx);
            let p = Palette::current(&ctx);
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width, 720.0),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(12.0, 12.0);
                        metrics(ui, None, [None; 3], None, p);
                    });
                },
            );
            let card = |color| {
                output
                    .shapes
                    .iter()
                    .find_map(|item| match &item.shape {
                        egui::Shape::Rect(rect) if rect.fill == color => Some(rect.rect),
                        _ => None,
                    })
                    .unwrap()
            };
            let [average, absences, last] =
                [p.primary_container, p.high, p.tertiary_container].map(card);
            assert_eq!(absences.top(), last.top());
            assert_eq!(absences.bottom(), last.bottom());
            assert!((160.0..200.0).contains(&absences.height()));
            assert!(absences.right() < last.left());
            assert!(last.right() <= width);
            if width < 600.0 {
                assert!(average.bottom() < absences.top());
            } else {
                assert!(average.right() < absences.left());
                assert_eq!(average.bottom(), last.bottom());
            }
        }
    }

    #[test]
    fn todays_lessons_title_and_date_fit_in_each_language() {
        let day = "2026-09-23".parse().unwrap();
        for locale in [Locale::Ro, Locale::Ru, Locale::En] {
            for width in [220.0, 420.0, 520.0] {
                let ctx = egui::Context::default();
                appearance::apply(&ctx);
                locale.apply(&ctx);
                let output = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(width, 480.0),
                        )),
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            live(
                                ui,
                                &View::Idle,
                                SchoolClock { day, minute: 0 },
                                Palette::current(ctx),
                            )
                        });
                    },
                );
                let bounds = |label: &str| {
                    output
                        .shapes
                        .iter()
                        .find_map(|item| match &item.shape {
                            egui::Shape::Text(text) if text.galley.job.text == label => {
                                let bounds =
                                    egui::Rect::from_min_size(text.pos, text.galley.size());
                                assert!(
                                    item.clip_rect.expand(1.0).contains_rect(bounds),
                                    "{label}: {bounds:?}, clip {:?}",
                                    item.clip_rect
                                );
                                assert!(bounds.right() <= width - 20.0);
                                Some(bounds)
                            }
                            _ => None,
                        })
                        .unwrap()
                };
                let title = bounds(locale.text(Message::TodaysLessons));
                let date = bounds(&locale.long_date(day));
                if width < 300.0 || date.top() >= title.bottom() {
                    assert!(width < 500.0);
                    assert!(date.top() >= title.bottom());
                } else {
                    assert!(date.left() > title.right());
                    assert!(date.top() < title.bottom());
                }
            }
        }
    }

    #[test]
    fn home_exposes_a_keyboard_timetable_shortcut_even_when_the_preview_is_unavailable() {
        use egui::accesskit::{Action, ActionRequest, Role};

        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        Locale::En.apply(&ctx);
        ctx.enable_accesskit();
        let render = |events| {
            let mut action = None;
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1100.0, 820.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        action = home(
                            ui,
                            View::Idle,
                            View::Unavailable {
                                previous: None,
                                error: LoadError::Network,
                            },
                            None,
                            SchoolClock {
                                day: date("2026-09-23"),
                                minute: 480,
                            },
                        );
                    });
                },
            );
            (action, output.platform_output.accesskit_update.unwrap())
        };
        let (_, tree) = render(vec![]);
        let button = tree
            .nodes
            .iter()
            .find_map(|(id, node)| {
                (node.role() == Role::Button && node.label() == Some("Open timetable"))
                    .then_some(*id)
            })
            .unwrap();
        let click = egui::Event::AccessKitActionRequest(ActionRequest {
            action: Action::Click,
            target: button,
            data: None,
        });
        assert!(matches!(
            render(vec![click]).0,
            Some(Destination::Timetable)
        ));
    }

    #[test]
    fn narrow_home_heading_keeps_title_and_action_apart() {
        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        let title = "Teme și termene";
        let action = "Toate temele";
        for width in [145.0, 230.0, 360.0] {
            let output = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    column(ui, width, |ui| {
                        heading(ui, title, action, Palette::current(ctx))
                    });
                });
            });
            let bounds = |label| {
                output
                    .shapes
                    .iter()
                    .find_map(|item| match &item.shape {
                        egui::Shape::Text(text) if text.galley.job.text == label => {
                            Some(egui::Rect::from_min_size(text.pos, text.galley.size()))
                        }
                        _ => None,
                    })
                    .unwrap()
            };
            let (title_area, action_area) = (bounds(title), bounds(action));
            assert!(!title_area.intersects(action_area));
            assert!(action_area.right() <= width + 8.0);
            if width >= 230.0 {
                assert!((title_area.center().y - action_area.center().y).abs() <= 1.0);
            }
        }
    }

    #[test]
    fn homework_preview_limits_description_and_wide_rows_align_due_date() {
        let task = Homework {
            subject: "Synthetic subject".into(),
            description: "Read one page. ".repeat(30).trim_end().into(),
            due: Some(date("2026-01-06")),
        };
        let today = date("2026-01-05");
        for (width, compact) in [(240.0, true), (420.0, false)] {
            let ctx = egui::Context::default();
            appearance::apply(&ctx);
            let output = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    column(ui, width, |ui| {
                        task_row(ui, &task, today, Palette::current(ctx), compact)
                    });
                });
            });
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
            let subject = text(task.subject.as_str());
            let description = text(task.description.as_str());
            if compact {
                assert_eq!(description.galley.rows.len(), 2);
                assert!(description.galley.elided);
            } else {
                assert!(description.galley.rows.len() > 2);
                assert!(!description.galley.elided);
                let due = format!(
                    "{}, {}",
                    Locale::Ro.relative_day(task.due.unwrap(), today),
                    Locale::Ro.short_date(task.due.unwrap())
                );
                let badge = text(due.as_str());
                assert!(badge.pos.x - subject.pos.x > width / 2.0);
                assert!(badge.pos.x + badge.galley.size().x <= width);
            }
        }
    }

    #[test]
    fn homework_date_groups_are_localized_headings() {
        use egui::accesskit::Role;

        let due = date("2026-03-30");
        let tasks = [
            Homework {
                subject: "Synthetic history".into(),
                description: "Read the source.".into(),
                due: Some(due),
            },
            Homework {
                subject: "Synthetic science".into(),
                description: "Sketch the diagram.".into(),
                due: None,
            },
        ];
        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        ctx.enable_accesskit();
        let frame = |today| {
            ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default()
                    .show(ctx, |ui| homework(ui, Some(&tasks), today, None));
            })
            .platform_output
            .accesskit_update
            .unwrap()
        };
        let heading = |tree: &egui::accesskit::TreeUpdate, title: &str| {
            tree.nodes.iter().any(|(_, node)| {
                node.role() == Role::Heading
                    && node.level() == Some(2)
                    && node.label() == Some(title)
            })
        };

        for today in [due, date("2026-03-31")] {
            let output = frame(today);
            let locale = Locale::Ro;
            let title = format!(
                "{}, {}",
                locale.relative_day(due, today),
                locale.long_date(due)
            );
            assert!(heading(&output, &title));
            assert!(heading(&output, locale.text(Message::NoDueDate)));
        }
    }

    #[test]
    fn filtered_homework_shows_matching_assignments_and_an_accessible_clear_action() {
        use egui::accesskit::{Action, ActionRequest, Role};

        let today = date("2026-03-30");
        let task = |subject: &str| Homework {
            subject: subject.into(),
            description: format!("Worksheet for {subject}"),
            due: Some(today),
        };
        let tasks = [task("Synthetic Biology"), task("Synthetic Chemistry")];
        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        ctx.enable_accesskit();
        let mut filter = Some(("Synthetic Biology", true));
        let mut frame = |source, events| {
            let mut cleared = false;
            let output = ctx.run(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        cleared = homework(ui, source, today, filter);
                        if cleared {
                            filter = None;
                        }
                    });
                },
            );
            (cleared, output)
        };
        let label = |output: &egui::FullOutput, value: &str| {
            output.shapes.iter().any(|item| {
                matches!(
                    &item.shape, egui::Shape::Text(text) if text.galley.job.text == value
                )
            })
        };
        let (_, unavailable) = frame(None, vec![]);
        assert!(label(
            &unavailable,
            Locale::Ro.text(Message::HomeworkUnavailable)
        ));
        assert!(!label(
            &unavailable,
            Locale::Ro.text(Message::NoHomeworkTitle)
        ));
        let (_, filtered) = frame(Some(tasks.as_slice()), vec![]);
        assert!(label(&filtered, &tasks[0].description));
        assert!(!label(&filtered, &tasks[1].description));
        let tree = filtered.platform_output.accesskit_update.unwrap();
        let (clear, _) = tree
            .nodes
            .iter()
            .find(|(_, node)| {
                node.role() == Role::Button
                    && node.label() == Some(Locale::Ro.text(Message::AllHomework))
            })
            .unwrap();
        assert_eq!(tree.focus, *clear);
        assert!(
            frame(
                Some(tasks.as_slice()),
                vec![egui::Event::AccessKitActionRequest(ActionRequest {
                    action: Action::Click,
                    target: *clear,
                    data: None,
                })]
            )
            .0
        );
        let (_, all) = frame(Some(tasks.as_slice()), vec![]);
        assert!(label(&all, &tasks[0].description));
        assert!(label(&all, &tasks[1].description));
    }

    #[test]
    fn overdue_tasks_follow_upcoming_tasks_and_precede_undated_tasks() {
        let task = |due| Homework {
            subject: "Test".into(),
            description: "Test".into(),
            due,
        };
        let undated = task(None);
        let old = task(Some(date("2026-01-01")));
        let recent = task(Some(date("2026-01-04")));
        let today = task(Some(date("2026-01-05")));
        let future = task(Some(date("2026-01-08")));
        let tasks = [old, undated, future, today, recent];
        let sorted = ordered_homework(&tasks, date("2026-01-05"));
        assert_eq!(
            sorted.iter().map(|task| task.due).collect::<Vec<_>>(),
            [tasks[3].due, tasks[2].due, tasks[4].due, tasks[0].due, None]
        );
    }

    #[test]
    fn home_estimate_names_the_current_semester_and_uses_ordinary_marks() {
        let mut data = overview_fixture();
        data.current_period = Period::Second;
        let subject = |period, marks: &[u16]| Subject {
            label: "Synthetic mathematics".into(),
            teacher: None,
            scale: Scale::Numeric,
            reported_average: Some(950),
            marks: marks
                .iter()
                .enumerate()
                .map(|(index, &value)| RecordedMark {
                    id: index.to_string(),
                    value: Grade::Numeric(value),
                    label: value.to_string(),
                    date: None,
                    period,
                    thesis: index == 1,
                    assessment: None,
                })
                .collect(),
        };
        let first = [subject(Period::First, &[1000])];
        let second = [subject(Period::Second, &[700, 1000])];
        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        let output = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                metrics(
                    ui,
                    Some(&data),
                    [Some(&first), Some(&second), None],
                    None,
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
        assert!(text.contains(&"7,00"));
        assert!(text.contains(&"Semestrul 2"));
        assert!(
            !text
                .iter()
                .any(|line| line.starts_with("Discipline incluse:"))
        );
        assert!(!text.contains(&"9,00"));
        assert!(!text.contains(&"Sem. 1: 9,50"));
    }

    #[test]
    fn averages_weight_subjects_equally_and_exclude_qualifiers() {
        let subject = |label: &str, period, values: &[Grade]| Subject {
            label: label.into(),
            teacher: None,
            scale: Scale::Numeric,
            reported_average: None,
            marks: values
                .iter()
                .enumerate()
                .map(|(index, &value)| RecordedMark {
                    id: index.to_string(),
                    value,
                    label: "test".into(),
                    date: None,
                    period,
                    thesis: false,
                    assessment: None,
                })
                .collect(),
        };
        let mut book = Gradebook::new(
            Ok(vec![
                subject(
                    "Fizică",
                    Period::First,
                    &[Grade::Numeric(600), Grade::Numeric(800)],
                ),
                subject("Matematică", Period::First, &[Grade::Numeric(999)]),
                subject(
                    "Muzică",
                    Period::First,
                    &[Grade::Qualitative(Qualifier::VeryGood)],
                ),
            ]),
            Ok(vec![subject(
                "Fizică",
                Period::Second,
                &[Grade::Numeric(1000)],
            )]),
        );
        let first = Some(GeneralEstimate {
            hundredths: 849,
            included_subjects: 2,
        });
        assert_eq!(
            provisional_general_average(Period::First, available_reports(None, Some(&book))),
            first,
        );
        assert_eq!(
            provisional_general_average(Period::Second, available_reports(None, Some(&book))),
            Some(GeneralEstimate {
                hundredths: 1000,
                included_subjects: 1
            }),
        );
        book.second = Err(SessionError::IncompleteDashboard);
        assert_eq!(
            provisional_general_average(Period::First, available_reports(None, Some(&book))),
            first,
        );
        assert_eq!(
            provisional_general_average(Period::Second, available_reports(None, Some(&book))),
            None,
        );
        assert_eq!(
            provisional_general_average(Period::Unknown, available_reports(None, Some(&book))),
            None,
        );
    }

    #[test]
    fn latest_grade_uses_report_marks_newer_than_the_dashboard() {
        use open_sime_native::portal::{
            client::{GradeDocuments, OverviewDocuments},
            documents::Documents,
        };

        let data = Documents.overview(include_str!(
            "../../../android/app/src/test/resources/fixtures/portal/dashboard_student_a_sanitized.html"
        )).unwrap().data;
        let reports = Documents.report_rows(include_str!(
            "../../../android/app/src/test/resources/fixtures/portal/report_sem1_marks_theses_qualifiers.html"
        ), open_sime_native::grades::Period::First).unwrap();
        let recent = recent_marks(Some(&data), [Some(&reports), None]);
        let dates: Vec<_> = recent.iter().filter_map(|(_, mark)| mark.date).collect();
        assert_eq!(
            dates,
            [
                date("2026-11-15"),
                date("2026-10-25"),
                date("2026-10-22"),
                date("2026-10-20"),
                date("2026-10-19"),
            ]
        );
        assert_eq!(recent[0].0, "Fizica");
        assert!(recent[0].1.thesis);
    }

    #[test]
    fn latest_grade_is_large_and_sits_near_the_card_title() {
        let mark = RecordedMark {
            id: "test-latest".into(),
            value: Grade::Numeric(700),
            label: "7".into(),
            date: Some(date("2026-11-23")),
            period: open_sime_native::grades::Period::First,
            thesis: false,
            assessment: None,
        };
        for width in [420.0, 1100.0] {
            let ctx = egui::Context::default();
            appearance::apply(&ctx);
            let palette = Palette::current(&ctx);
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width, 720.0),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        metrics(
                            ui,
                            None,
                            [None; 3],
                            Some(("Disciplina de test", &mark)),
                            palette,
                        );
                    });
                },
            );
            let latest_card = output
                .shapes
                .iter()
                .find_map(|item| match &item.shape {
                    egui::Shape::Rect(rect) if rect.fill == palette.tertiary_container => {
                        Some(rect.rect)
                    }
                    _ => None,
                })
                .unwrap();
            let grade = output
                .shapes
                .iter()
                .find_map(|item| match &item.shape {
                    egui::Shape::Text(text) if text.galley.job.text == "7" => Some(text),
                    _ => None,
                })
                .unwrap();
            assert!(grade.pos.y - latest_card.top() < 77.0);
            assert_eq!(grade.galley.job.sections[0].format.font_id.size, 34.0);
            assert!(latest_card.contains(grade.pos + grade.galley.size()));
        }
    }

    #[test]
    fn home_renders_verified_inline_grades_before_opening_the_gradebook() {
        let data = overview_fixture();
        let reports = available_reports(Some(&data), None);
        let expected = Some(GeneralEstimate {
            hundredths: 900,
            included_subjects: 1,
        });
        assert_eq!(
            provisional_general_average(data.current_period, reports),
            expected
        );

        let latest = Gradebook::new(
            Err(SessionError::Unavailable),
            Ok(vec![Subject {
                label: "Synthetic geography".into(),
                teacher: None,
                scale: Scale::Numeric,
                reported_average: Some(800),
                marks: Vec::new(),
            }]),
        );
        assert_eq!(
            provisional_general_average(
                data.current_period,
                available_reports(Some(&data), Some(&latest)),
            ),
            expected,
        );

        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        let output = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                metrics(ui, Some(&data), reports, None, Palette::current(ctx));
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
        assert!(text.contains("9,00"));
        assert!(text.contains("Semestrul 1"));
        assert!(!text.contains("Discipline incluse:"));
        assert!(!text.contains("Semestrul 2"));
    }

    #[test]
    fn provisional_average_uses_regular_marks_even_when_portal_means_are_available() {
        let rows = [
            Subject {
                label: "Synthetic math".into(),
                teacher: None,
                scale: Scale::Numeric,
                reported_average: Some(850),
                marks: vec![RecordedMark {
                    id: "m1".into(),
                    value: Grade::Numeric(700),
                    label: "7".into(),
                    date: None,
                    period: Period::First,
                    thesis: false,
                    assessment: None,
                }],
            },
            Subject {
                label: "Synthetic music".into(),
                teacher: None,
                scale: Scale::Qualitative,
                reported_average: Some(1000),
                marks: Vec::new(),
            },
            Subject {
                label: "Educație pentru societate".into(),
                teacher: None,
                scale: Scale::Descriptor,
                reported_average: Some(500),
                marks: Vec::new(),
            },
        ];
        assert_eq!(
            provisional_general_average(Period::First, [Some(&rows), None, None]),
            Some(GeneralEstimate {
                hundredths: 700,
                included_subjects: 1
            }),
        );
        let mut reported_only = rows[0].clone();
        reported_only.marks.clear();
        assert_eq!(
            provisional_general_average(Period::First, [Some(&[reported_only]), None, None]),
            None,
        );
    }

    #[test]
    fn unassigned_marks_and_duplicate_rows_make_the_estimate_unavailable() {
        let data = overview_fixture();
        let first = data.inline_grades[0].as_deref().unwrap();
        let mut unassigned = first.to_vec();
        unassigned[0].marks[0].period = Period::Unknown;
        assert_eq!(
            provisional_general_average(Period::First, [Some(&unassigned), None, None]),
            None,
        );
        let mut unresolved = first[0].clone();
        for mark in &mut unresolved.marks {
            mark.period = Period::Unknown;
        }
        assert_eq!(
            provisional_general_average(Period::First, [Some(first), None, Some(&[unresolved])]),
            None,
        );
        let mut duplicate = first.to_vec();
        duplicate.push(first[0].clone());
        assert_eq!(
            provisional_general_average(Period::First, [Some(&duplicate), None, None]),
            None,
        );
        let mut repeated_id = first.to_vec();
        let mark = repeated_id[0].marks[0].clone();
        repeated_id[0].marks.push(mark);
        assert_eq!(
            provisional_general_average(Period::First, [Some(&repeated_id), None, None]),
            None,
        );
    }

    fn live_text(view: &View<'_, PortalData>, day: LocalDate) -> String {
        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        let output = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                live(
                    ui,
                    view,
                    SchoolClock { day, minute: 500 },
                    Palette::current(ctx),
                )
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
    fn home_keeps_the_active_lesson_time_and_room_inside_the_card() {
        let day = date("2026-01-05");
        let data = PortalData::Timetable(
            Timetable::verify(
                CalendarRange::school_week(day).unwrap(),
                [Some(Lesson {
                    day,
                    start_minute: 480,
                    end_minute: 525,
                    subject: "Matematică".into(),
                    teacher: None,
                    room: Some("A203".into()),
                    topic: None,
                })],
            )
            .unwrap(),
        );
        for width in [280.0, 520.0] {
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
                        live(
                            ui,
                            &View::Ready(&data),
                            SchoolClock { day, minute: 500 },
                            Palette::current(ctx),
                        );
                    });
                },
            );
            for label in ["08:00 - 08:45", "A203"] {
                let mut found = false;
                for shape in &output.shapes {
                    if let egui::Shape::Text(text) = &shape.shape
                        && text.galley.job.text == label
                    {
                        assert!(text.pos.x + text.galley.size().x <= width - 28.0);
                        found = true;
                    }
                }
                assert!(found, "missing {label}");
            }
        }
    }

    #[test]
    fn home_ended_state_uses_the_lesson_that_finishes_last() {
        let day = date("2026-01-05");
        let rows = [(400, 490, "Lecție lungă"), (430, 470, "Lecție scurtă")].map(
            |(start_minute, end_minute, subject)| {
                Some(Lesson {
                    day,
                    start_minute,
                    end_minute,
                    subject: subject.into(),
                    teacher: None,
                    room: None,
                    topic: None,
                })
            },
        );
        let data = PortalData::Timetable(
            Timetable::verify(CalendarRange::school_week(day).unwrap(), rows).unwrap(),
        );
        let text = live_text(&View::Ready(&data), day);
        assert!(text.contains("Ultima oră: Lecție lungă, până la 08:10"));
    }

    #[test]
    fn home_holds_loading_and_failed_timetables_apart_from_verified_empty_days() {
        let today = date("2026-01-05");
        let data = PortalData::Timetable(
            Timetable::verify(CalendarRange::school_week(today).unwrap(), []).unwrap(),
        );
        let empty = "Azi ai liber!";
        let text = live_text(
            &View::Loading {
                previous: None,
                preview: None,
            },
            today,
        );
        assert!(text.contains("Se încarcă orarul"));
        assert!(!text.contains(empty));
        let text = live_text(
            &View::Unavailable {
                error: LoadError::Network,
                previous: None,
            },
            today,
        );
        assert!(text.contains("Orarul nu a putut fi actualizat"));
        assert!(!text.contains(empty));
        let free_day = live_text(&View::Ready(&data), today);
        assert!(free_day.contains(empty));
        assert!(free_day.contains("Bucură-te de ziua ta!"));
        assert!(!live_text(&View::Ready(&data), date("2026-01-12")).contains(empty));
        let text = live_text(
            &View::Unavailable {
                error: LoadError::Network,
                previous: Some(&data),
            },
            today,
        );
        assert!(text.contains("Orar verificat anterior"));
        assert!(text.contains(empty));
    }
}
