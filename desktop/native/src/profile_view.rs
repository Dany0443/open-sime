//! Profile and teacher cards from the selected student's verified data.

use std::collections::{BTreeMap, BTreeSet};

use eframe::egui::{self, Color32, RichText};
use open_sime_native::{
    View,
    overview::Profile,
    portal::client::{Gradebook, PortalData},
    timetable::Timetable,
};

use crate::{
    appearance::{self, Palette},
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
    grades: Option<&'a Gradebook>,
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
    if let Some(grades) = grades {
        for report in [&grades.first, &grades.second]
            .into_iter()
            .filter_map(|report| report.as_ref().ok())
        {
            for subject in report {
                if let Some(name) = &subject.teacher {
                    add(name, Some(&subject.label), false);
                }
            }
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
    profile: &Profile,
    roster_name: Option<&str>,
    student_index: usize,
    grade_view: View<'_, PortalData>,
    schedule_view: View<'_, PortalData>,
) {
    let locale = Locale::current(ui.ctx());
    let p = Palette::current(ui.ctx());
    let name = profile
        .name
        .as_deref()
        .or(roster_name)
        .unwrap_or_else(|| locale.text(Message::RoleStudent));
    card(ui, p.primary_container, 44, 28, p, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 24.0;
            avatar(ui, name, student_index, 80.0, p);
            ui.vertical(|ui| {
                let title_size = (ui.ctx().content_rect().width() * 0.06).clamp(28.0, 40.0);
                ui.label(appearance::display(name, title_size).color(p.on_primary_container));
                if profile.class_name.is_some() || profile.enrollment_status.is_some() {
                    ui.horizontal_wrapped(|ui| {
                        if let Some(class) = &profile.class_name {
                            chip(
                                ui,
                                format!("{}{class}", locale.text(Message::ClassPrefix)),
                                p.highest,
                                p.text,
                            );
                        }
                        if let Some(status) = &profile.enrollment_status {
                            chip(ui, status, p.success_container, p.on_success_container);
                        }
                    });
                }
            });
        });
    });

    let birth = profile.birth_date.map(|date| {
        let (month, day) = date.month_and_day();
        format!("{day:02}.{month:02}.{:04}", date.year())
    });
    let fields: Vec<_> = [
        (Message::SchoolLabel, profile.school_name.as_deref()),
        (Message::ClassMasterLabel, profile.class_master.as_deref()),
        (Message::StudyYearLabel, profile.study_year.as_deref()),
        (Message::BirthDateLabel, birth.as_deref()),
    ]
    .into_iter()
    .filter_map(|(label, value)| Some((label, value?)))
    .collect();
    if !fields.is_empty() {
        let columns = columns(ui, 200.0).min(fields.len());
        for row in fields.chunks(columns) {
            ui.columns(columns, |cols| {
                for (ui, &(label, value)) in cols.iter_mut().zip(row) {
                    card(ui, p.low, 16, 16, p, |ui| {
                        ui.label(appearance::display(locale.text(label), 13.0).color(p.muted));
                        ui.label(appearance::display(value, 15.0));
                    });
                }
            });
        }
    }

    ui.add_space(16.0);
    ui.label(appearance::display(
        locale.text(Message::TeachersSection),
        24.0,
    ));
    let grade_fresh = matches!(&grade_view, View::Ready(PortalData::Grades(book)) if book.first.is_ok() && book.second.is_ok());
    let schedule_fresh = matches!(&schedule_view, View::Ready(PortalData::Timetable(_)));
    let loading = matches!(&grade_view, View::Idle | View::Loading { .. })
        || matches!(&schedule_view, View::Loading { .. });
    let grades = match verified(grade_view) {
        Some(PortalData::Grades(grades)) => Some(grades),
        _ => None,
    };
    let timetable = match verified(schedule_view) {
        Some(PortalData::Timetable(timetable)) => Some(timetable),
        _ => None,
    };
    let teachers = collect_teachers(profile.class_master.as_deref(), grades, timetable);
    if loading {
        ui.horizontal(|ui| {
            appearance::spinner(ui);
            ui.label(RichText::new(locale.text(Message::SyncSyncing)).color(p.muted));
        });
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
    for (i, row) in teachers.chunks(columns).enumerate() {
        ui.columns(columns, |cols| {
            for (j, (ui, teacher)) in cols.iter_mut().zip(row).enumerate() {
                card(ui, p.low, 24, 16, p, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        avatar(ui, teacher.name, i * columns + j + 1, 42.0, p);
                        ui.label(appearance::display(teacher.name, 16.0));
                        if teacher.class_master {
                            chip(
                                ui,
                                locale.text(Message::ClassMasterLabel),
                                p.primary_container,
                                p.on_primary_container,
                            );
                        }
                    });
                    if !teacher.subjects.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            for &subject in &teacher.subjects {
                                chip(ui, subject, p.highest, p.muted);
                            }
                        });
                    }
                });
            }
        });
    }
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
    let initials: String = name
        .split_whitespace()
        .take(2)
        .filter_map(|word| word.chars().next())
        .flat_map(char::to_uppercase)
        .collect();
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        initials,
        egui::FontId::proportional(size * 0.32),
        text,
    );
}

fn columns(ui: &egui::Ui, min_width: f32) -> usize {
    ((ui.available_width() + 8.0) / (min_width + 8.0)).max(1.0) as usize
}

fn card<R>(
    ui: &mut egui::Ui,
    color: Color32,
    radius: u8,
    padding: i8,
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
        subject::Subject,
        timetable::{CalendarRange, Lesson},
    };

    fn subject(name: &str, teacher: &str) -> Subject {
        Subject {
            label: name.into(),
            teacher: Some(teacher.into()),
            scale: Scale::Numeric,
            marks: Vec::new(),
        }
    }

    #[test]
    fn combines_whole_names_and_keeps_abbreviated_teachers_separate() {
        let grades = Gradebook {
            first: Ok(vec![
                subject("Istorie", "Alex Test"),
                subject("Fizică", "A. Test"),
            ]),
            second: Ok(vec![subject("Istorie", " Alex  Test ")]),
        };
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
            })],
        )
        .unwrap();
        let teachers = collect_teachers(Some("Alex Test"), Some(&grades), Some(&timetable));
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
    fn late_grade_reports_do_not_populate_the_next_students_teacher_cards() {
        let book = |teacher| {
            PortalData::Grades(Gradebook {
                first: Ok(vec![subject("Istorie", teacher)]),
                second: Ok(Vec::new()),
            })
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
        let teachers = collect_teachers(Some("Class Master B"), Some(grades), None);
        assert_eq!(
            teachers
                .iter()
                .map(|teacher| teacher.name)
                .collect::<Vec<_>>(),
            ["Class Master B", "Teacher B"]
        );
    }
}
