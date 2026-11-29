//! Profile and teacher cards from the selected student's verified data.

use std::collections::{BTreeMap, BTreeSet};

use eframe::egui::{self, Color32, RichText};
use open_sime_native::{
    LoadError, View, overview::Overview, portal::client::PortalData, subject::Subject,
    timetable::Timetable,
};

use crate::{
    appearance::{self, Palette},
    grade_view,
    locale::{Locale, Message},
    schedule_view::chip,
    verified,
};

struct Teacher<'a> {
    name: &'a str,
    class_master: bool,
    subjects: BTreeSet<&'a str>,
}

fn collect_teachers<'a>(
    class_master: Option<&'a str>,
    reports: [Option<&'a [Subject]>; 3],
    timetable: Option<&'a Timetable>,
) -> Vec<Teacher<'a>> {
    let mut groups = BTreeMap::<String, Teacher<'a>>::new();
    let mut add = |name: &'a str, subject: Option<&'a str>, class_master| {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        // Match complete names from this student's data. An initial alone
        // cannot establish that two portal records refer to the same teacher.
        let key = name
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        let teacher = groups.entry(key).or_insert_with(|| Teacher {
            name,
            class_master,
            subjects: BTreeSet::new(),
        });
        if let Some(subject) = subject.filter(|subject| !subject.trim().is_empty()) {
            teacher.subjects.insert(subject);
        }
    };
    if let Some(name) = class_master {
        add(name, None, true);
    }
    for subject in reports.into_iter().flatten().flatten() {
        if let Some(name) = &subject.teacher {
            add(name, Some(&subject.label), false);
        }
    }
    if let Some(timetable) = timetable {
        for lesson in timetable.lessons() {
            if let Some(name) = &lesson.teacher {
                add(name, Some(&lesson.subject), false);
            }
        }
    }
    let mut groups: Vec<_> = groups.into_values().collect();
    groups.sort_by_key(|teacher| !teacher.class_master);
    groups
}

pub fn profile(
    ui: &mut egui::Ui,
    overview: &Overview,
    roster_name: Option<&str>,
    student_index: usize,
    grade_view: View<'_, PortalData>,
    schedule_view: View<'_, PortalData>,
) {
    let profile = &overview.profile;
    let locale = Locale::current(ui.ctx());
    let p = Palette::current(ui.ctx());
    let name = profile
        .name
        .as_deref()
        .or(roster_name)
        .unwrap_or_else(|| locale.text(Message::RoleStudent));
    let name = title_case(name);
    let birth = profile.birth_date.map(|date| {
        let (month, day) = date.month_and_day();
        format!("{day:02}.{month:02}.{:04}", date.year())
    });
    card(ui, p.primary_container, 44, 28, p, |ui| {
        let title_size = (ui.ctx().content_rect().width() * 0.06).clamp(28.0, 40.0);
        let title = appearance::display(&name, title_size).color(p.on_primary_container);
        let title_width = egui::WidgetText::from(title.clone())
            .into_galley(
                ui,
                Some(egui::TextWrapMode::Extend),
                f32::INFINITY,
                egui::TextStyle::Body,
            )
            .size()
            .x;
        let details = |ui: &mut egui::Ui| {
            ui.add(egui::Label::new(title).wrap());
            if let Some(class) = &profile.class_name {
                ui.add_space(4.0);
                chip(
                    ui,
                    format!("{}{class}", locale.text(Message::ClassPrefix)),
                    p.secondary_container,
                    p.on_secondary_container,
                );
            }
            if let Some(birth) = &birth {
                let date = ui.add(
                    egui::Label::new(
                        RichText::new(birth)
                            .size(14.0)
                            .color(p.on_primary_container),
                    )
                    .wrap(),
                );
                date.widget_info(|| {
                    let label = format!("{} · {birth}", locale.text(Message::BirthDateLabel));
                    egui::WidgetInfo::labeled(egui::WidgetType::Label, true, label)
                });
            }
            if let Some(status) = &profile.enrollment_status {
                chip(ui, status, p.success_container, p.on_success_container);
            }
        };
        if ui.available_width() >= 104.0 + 24.0 + title_width {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 24.0;
                avatar(ui, &name, student_index, 104.0, p);
                ui.vertical(details);
            });
        } else {
            avatar(ui, &name, student_index, 104.0, p);
            ui.add_space(12.0);
            details(ui);
        }
    });

    let fields: Vec<_> = [
        (Message::SchoolLabel, profile.school_name.as_deref()),
        (Message::ClassMasterLabel, profile.class_master.as_deref()),
        (Message::StudyYearLabel, profile.study_year.as_deref()),
    ]
    .into_iter()
    .filter_map(|(label, value)| Some((label, value?)))
    .collect();
    if !fields.is_empty() {
        let columns = columns(ui, 200.0).min(fields.len());
        for row in fields.chunks(columns) {
            ui.columns(columns, |cols| {
                for (ui, &(label, value)) in cols.iter_mut().zip(row) {
                    card(ui, p.low, 16, egui::Margin::symmetric(18, 14), p, |ui| {
                        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.label(appearance::display(locale.text(label), 13.0).color(p.muted));
                            ui.add(egui::Label::new(RichText::new(value).size(15.0)).wrap());
                        });
                    });
                }
            });
        }
    }

    ui.add_space(20.0);
    ui.label(appearance::display(
        locale.text(Message::TeachersSection),
        24.0,
    ));
    let grade_fresh = matches!(&grade_view, View::Ready(PortalData::Grades(book)) if book.fresh());
    let schedule_fresh = matches!(&schedule_view, View::Ready(PortalData::Timetable(_)));
    let loading = matches!(&grade_view, View::Idle | View::Loading { .. })
        || matches!(&schedule_view, View::Idle | View::Loading { .. });
    let portal_busy = [&grade_view, &schedule_view].into_iter().any(|view| {
        matches!(
            view,
            View::Unavailable {
                error: LoadError::RateLimited { .. },
                ..
            }
        )
    });
    let grades = match verified(grade_view) {
        Some(PortalData::Grades(grades)) => Some(grades),
        _ => None,
    };
    let timetable = match verified(schedule_view) {
        Some(PortalData::Timetable(timetable)) => Some(timetable),
        _ => None,
    };
    let reports = grade_view::available_reports(Some(overview), grades);
    let teachers = collect_teachers(profile.class_master.as_deref(), reports, timetable);
    if loading {
        ui.horizontal(|ui| {
            appearance::spinner(ui);
            ui.label(RichText::new(locale.text(Message::SyncSyncing)).color(p.muted));
        });
    } else if portal_busy {
        ui.label(RichText::new(locale.text(Message::PortalBusy)).color(p.muted));
    } else if teachers.is_empty() {
        card(ui, p.low, 32, 24, p, |ui| {
            ui.vertical_centered(|ui| {
                ui.label(appearance::display(
                    locale.text(Message::NoTeachersTitle),
                    17.0,
                ));
                ui.label(RichText::new(locale.text(Message::NoTeachersSub)).color(p.muted));
            });
        });
    } else if !grade_fresh || !schedule_fresh {
        ui.label(RichText::new(locale.text(Message::TeacherListPartial)).color(p.muted));
    }
    let columns = columns(ui, 300.0);
    let painter = ui.painter().clone();
    for (i, row) in teachers.chunks(columns).enumerate() {
        ui.columns(columns, |cols| {
            let mut surfaces = Vec::with_capacity(row.len());
            for (j, (ui, teacher)) in cols.iter_mut().zip(row).enumerate() {
                let background = ui.painter().add(egui::Shape::Noop);
                let card = egui::Frame::new()
                    .inner_margin(16)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().interact_size.y = 0.0;
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 12.0;
                            avatar(ui, teacher.name, i * columns + j + 1, 48.0, p);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                ui.add(
                                    egui::Label::new(appearance::display(teacher.name, 16.0))
                                        .wrap(),
                                );
                                if teacher.class_master {
                                    chip(
                                        ui,
                                        locale.text(Message::ClassMasterLabel),
                                        p.primary_container,
                                        p.on_primary_container,
                                    );
                                }
                            });
                        });
                        if !teacher.subjects.is_empty() {
                            teacher_subjects(ui, &teacher.subjects, p);
                        }
                    })
                    .response
                    .rect;
                surfaces.push((background, card));
            }
            let bottom = surfaces
                .iter()
                .map(|(_, rect)| rect.bottom())
                .fold(f32::NEG_INFINITY, f32::max);
            for (background, rect) in surfaces {
                painter.set(
                    background,
                    egui::epaint::RectShape::new(
                        rect.with_max_y(bottom),
                        24,
                        p.low,
                        p.control_border(),
                        egui::StrokeKind::Inside,
                    ),
                );
            }
        });
    }
}

fn teacher_subjects(ui: &mut egui::Ui, subjects: &BTreeSet<&str>, p: Palette) {
    // Measure each whole chip before placing it so the row wraps between chips.
    let padding = egui::vec2(9.0, 4.0);
    let max_width = (ui.available_width() - 2.0 * padding.x).max(1.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
        for &subject in subjects {
            let text = egui::WidgetText::from(appearance::display(subject, 12.0).color(p.muted))
                .into_galley(
                    ui,
                    Some(egui::TextWrapMode::Wrap),
                    max_width,
                    egui::TextStyle::Body,
                );
            let (rect, response) =
                ui.allocate_exact_size(text.size() + 2.0 * padding, egui::Sense::hover());
            response
                .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, subject));
            ui.painter().rect_filled(rect, 13, p.highest);
            ui.painter().galley(rect.min + padding, text, p.muted);
        }
    });
}

fn avatar(ui: &mut egui::Ui, name: &str, index: usize, size: f32, p: Palette) {
    let (fill, text) = [
        (p.primary, p.on_primary),
        (p.tertiary, p.on_tertiary),
        (p.success_container, p.on_success_container),
        (p.highest, p.text),
    ][index % 4];
    let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(size), egui::Sense::hover());
    appearance::scallop(ui.painter(), rect.center(), size * 0.46, fill);
    let initials = appearance::initials(name);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        initials,
        egui::FontId::new(
            if size > 48.0 { 36.0 } else { 16.0 },
            egui::FontFamily::Name("display".into()),
        ),
        text,
    );
}

fn title_case(name: &str) -> String {
    let mut capitalize = true;
    let mut result = String::new();
    for character in name.chars() {
        if capitalize {
            result.extend(character.to_uppercase());
        } else {
            result.extend(character.to_lowercase());
        }
        capitalize = character.is_whitespace() || character == '-';
    }
    result
}

fn columns(ui: &egui::Ui, min_width: f32) -> usize {
    ((ui.available_width() + 8.0) / (min_width + 8.0)).max(1.0) as usize
}

fn card<R>(
    ui: &mut egui::Ui,
    color: Color32,
    radius: u8,
    padding: impl Into<egui::Margin>,
    p: Palette,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    egui::Frame::new()
        .fill(color)
        .corner_radius(radius)
        .stroke(p.control_border())
        .inner_margin(padding)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().interact_size.y = 0.0;
            add(ui)
        })
        .inner
}

#[cfg(test)]
mod tests {
    use super::*;
    use open_sime_native::{
        StudentData,
        grades::Scale,
        portal::client::Gradebook,
        timetable::{CalendarRange, Lesson},
    };

    fn subject(name: &str, teacher: &str) -> Subject {
        Subject {
            label: name.into(),
            teacher: Some(teacher.into()),
            scale: Scale::Numeric,
            reported_average: None,
            marks: Vec::new(),
        }
    }

    #[test]
    fn profile_title_case_handles_diacritics_and_hyphens() {
        assert_eq!(title_case("ȘTEFAN-ANDREI DE ȚEST"), "Ștefan-Andrei De Țest");
    }

    #[test]
    fn combines_whole_names_and_keeps_abbreviated_teachers_separate() {
        let grades = Gradebook::new(
            Ok(vec![
                subject("Istorie", "Alex Test"),
                subject("Fizică", "A. Test"),
            ]),
            Ok(vec![subject("Istorie", " Alex  Test ")]),
        );
        let day = "2026-11-27".parse().unwrap();
        let timetable = Timetable::verify(
            CalendarRange::school_week(day).unwrap(),
            [Some(Lesson {
                day,
                start_minute: 500,
                end_minute: 545,
                subject: "Matematică".into(),
                teacher: Some("alex test".into()),
                room: None,
                topic: None,
            })],
        )
        .unwrap();
        let teachers = collect_teachers(
            Some("Alex Test"),
            grades.subjects_by_period(),
            Some(&timetable),
        );
        assert_eq!(teachers.len(), 2);
        assert!(teachers[0].class_master);
        assert_eq!(teachers[0].name, "Alex Test");
        assert_eq!(
            teachers[0].subjects,
            BTreeSet::from(["Istorie", "Matematică"])
        );
        assert_eq!(teachers[1].name, "A. Test");
        assert_eq!(teachers[1].subjects, BTreeSet::from(["Fizică"]));
    }

    #[test]
    fn profile_shows_teachers_from_a_verified_dashboard_report() {
        use open_sime_native::portal::{client::OverviewDocuments, documents::Documents};
        let overview = Documents
            .overview(include_str!(
                "../../../android/app/src/test/resources/fixtures/portal/dashboard_student_a_sanitized.html"
            ))
            .unwrap()
            .data;
        let full_report = PortalData::Grades(Gradebook::new(
            Ok(vec![subject("Matematica", "Profesor din raport")]),
            Ok(Vec::new()),
        ));
        for (use_full_report, expected, superseded) in [
            (false, "Profesor 2", "Profesor din raport"),
            (true, "Profesor din raport", "Profesor 2"),
        ] {
            let ctx = egui::Context::default();
            appearance::apply(&ctx);
            let output = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let grades = if use_full_report {
                        View::Ready(&full_report)
                    } else {
                        View::Unavailable {
                            previous: None,
                            error: LoadError::Network,
                        }
                    };
                    profile(ui, &overview, None, 0, grades, View::Idle);
                });
            });
            let visible = |name| {
                output.shapes.iter().any(|item| {
                    matches!(
                        &item.shape,
                        egui::Shape::Text(text) if text.galley.job.text == name
                    )
                })
            };
            assert!(visible(expected));
            assert!(!visible(superseded));
        }
    }

    #[test]
    fn birthday_follows_class_and_school_name_wraps_without_justification() {
        use open_sime_native::portal::{client::OverviewDocuments, documents::Documents};

        let mut overview = Documents
            .overview(include_str!(
                "../../../android/app/src/test/resources/fixtures/portal/dashboard_student_a_sanitized.html"
            ))
            .unwrap()
            .data;
        overview.profile.class_name = Some("8Z".into());
        overview.profile.birth_date = Some("2012-06-03".parse().unwrap());
        overview.profile.enrollment_status = Some("Enrollment pending confirmation".into());
        let school = "Synthetic Technical School of Sciences and Arts";
        overview.profile.school_name = Some(school.into());
        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(680.0, 680.0),
                )),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    profile(ui, &overview, None, 0, View::Idle, View::Idle);
                });
            },
        );
        let text = |label: &str| {
            output
                .shapes
                .iter()
                .find_map(|item| match &item.shape {
                    egui::Shape::Text(text) if text.galley.job.text.ends_with(label) => Some(text),
                    _ => None,
                })
                .unwrap()
        };
        let school = text(school);
        assert!(!school.galley.job.justify);
        assert!(school.galley.rows.len() > 1);
        assert_eq!(
            school.galley.job.sections[0].format.font_id.family,
            egui::FontFamily::Proportional
        );
        let birth = text("03.06.2012");
        assert_eq!(birth.galley.job.text, "03.06.2012");
        assert!(text("8Z").pos.y < birth.pos.y);
        assert!(birth.pos.y < text("Enrollment pending confirmation").pos.y);
        assert!(birth.pos.y < school.pos.y);
    }

    #[test]
    fn teacher_subjects_wrap_as_whole_chips() {
        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        let subjects = BTreeSet::from([
            "Applied Chemistry",
            "Classroom Management",
            "Interdisciplinary Studies in Environmental Science and Sustainable Communities",
        ]);
        let output = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(250.0, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| teacher_subjects(ui, &subjects, Palette::current(ctx)),
                );
            });
        });
        let chips: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|item| match &item.shape {
                egui::Shape::Text(text) if subjects.contains(text.galley.job.text.as_str()) => {
                    assert!(text.pos.x + text.galley.size().x <= 250.0);
                    Some((text.pos.y, text.galley.rows.len()))
                }
                _ => None,
            })
            .collect();
        assert_eq!(chips.len(), 3);
        assert_eq!(chips[0].1, 1);
        assert_eq!(chips[1].1, 1);
        assert!(chips[2].1 > 1);
        assert!(chips[2].0 > chips[1].0);
    }

    #[test]
    fn teacher_cards_share_row_height_with_a_teacher_who_has_many_subjects() {
        use open_sime_native::portal::{client::OverviewDocuments, documents::Documents};

        let mut overview = Documents
            .overview(include_str!(
                "../../../android/app/src/test/resources/fixtures/portal/dashboard_student_a_sanitized.html"
            ))
            .unwrap()
            .data;
        overview.profile.class_master = Some("Teacher A".into());
        let book = PortalData::Grades(Gradebook::new(
            Ok(vec![
                subject("Applied chemistry and chemical engineering", "Teacher A"),
                subject("Environmental sciences and conservation", "Teacher A"),
                subject("Management and administration", "Teacher A"),
                subject("History", "Teacher B"),
                subject("Arts", "Teacher C"),
                subject("Mathematics", "Teacher D"),
            ]),
            Ok(vec![]),
        ));
        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1040.0, 820.0),
                )),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    profile(ui, &overview, None, 0, View::Ready(&book), View::Idle);
                });
            },
        );
        let low = Palette::current(&ctx).low;
        let cards: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Rect(rect)
                    if rect.fill == low && rect.corner_radius == egui::CornerRadius::same(24) =>
                {
                    Some(rect.rect)
                }
                _ => None,
            })
            .collect();
        assert_eq!(cards.len(), 4);
        for card in &cards[1..3] {
            assert_eq!(card.y_range(), cards[0].y_range());
        }
        assert!(cards[0].bottom() < cards[3].top());
        assert!(cards[0].height() > cards[3].height());
    }

    #[test]
    fn late_grade_reports_do_not_populate_the_next_students_teacher_cards() {
        let book = |teacher| {
            PortalData::Grades(Gradebook::new(
                Ok(vec![subject("Istorie", teacher)]),
                Ok(Vec::new()),
            ))
        };
        let mut grades = StudentData::default();
        grades.select("student-a");
        let late = grades.begin().unwrap();
        grades.select("student-b");
        let current = grades.begin().unwrap();
        assert!(grades.finish(current, "student-b", Ok(book("Teacher B"))));
        assert!(!grades.finish(late, "student-a", Ok(book("Teacher A"))));
        let Some(PortalData::Grades(grades)) = verified(grades.view()) else {
            panic!("expected verified gradebook");
        };
        let teachers = collect_teachers(Some("Class Master B"), grades.subjects_by_period(), None);
        assert_eq!(
            teachers
                .iter()
                .map(|teacher| teacher.name)
                .collect::<Vec<_>>(),
            ["Class Master B", "Teacher B"]
        );
    }
}
