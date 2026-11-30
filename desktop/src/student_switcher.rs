//! Student controls for parent accounts. The app owns selection and portal reads.

use std::{borrow::Cow, collections::HashMap};

use eframe::egui::accesskit::{HasPopup, Orientation, Role};
use eframe::egui::{self, Color32, FontId};
use open_sime_desktop::portal::login::Student;

use crate::{
    appearance::{self, Palette},
    locale::{Locale, Message},
    motion,
};

#[derive(Default)]
pub struct StudentLabels {
    name: Option<String>,
    class_name: Option<String>,
}

impl StudentLabels {
    pub fn update(&mut self, name: Option<&str>, class_name: Option<&str>) {
        if self.name.as_deref() != name {
            self.name = name.map(str::to_owned);
        }
        if self.class_name.as_deref() != class_name {
            self.class_name = class_name.map(str::to_owned);
        }
    }

    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    pub fn class_name(&self) -> Option<&str> {
        self.class_name.as_deref()
    }
}

pub fn strip(
    ui: &mut egui::Ui,
    students: &[Student],
    labels: &HashMap<String, StudentLabels>,
    selected: &str,
    loading: bool,
) -> Option<String> {
    let locale = Locale::current(ui.ctx());
    let p = Palette::current(ui.ctx());
    if let [only] = students {
        if only.id == selected {
            let details = labels.get(&only.id);
            let name = student_name(only, details, 0, locale);
            egui::Frame::new()
                .fill(p.high)
                .stroke(p.control_border())
                .corner_radius(16)
                .inner_margin(egui::Margin::symmetric(14, 8))
                .show(ui, |ui| {
                    ui.label(
                        appearance::display(locale.text(Message::ActiveStudent), 12.0)
                            .color(p.muted),
                    );
                    ui.horizontal_wrapped(|ui| {
                        ui.label(appearance::display(name.as_ref(), 14.0));
                        if let Some(class) = details.and_then(StudentLabels::class_name) {
                            ui.label(
                                egui::RichText::new(format!(
                                    "{}{class}",
                                    locale.text(Message::ClassPrefix)
                                ))
                                .color(p.muted),
                            );
                        }
                    });
                });
        }
        return None;
    }
    if students.is_empty() {
        return None;
    }
    let width = ui.available_width();
    let gaps = (students.len() - 1) as f32 * ui.spacing().item_spacing.x;
    let width_per_child = (width - gaps) / students.len() as f32;
    if width < 480.0 || width_per_child < 144.0 {
        return compact(ui, students, labels, selected, loading, locale, p);
    }
    let max_width = width_per_child.min(340.0);
    egui::ScrollArea::horizontal()
        .id_salt("student-strip")
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.ctx().accesskit_node_builder(ui.unique_id(), |node| {
                    node.set_role(Role::ListBox);
                    node.set_label(locale.text(Message::ActiveStudent));
                    node.set_orientation(Orientation::Horizontal);
                });
                let options: Vec<_> = students
                    .iter()
                    .enumerate()
                    .map(|(index, student)| {
                        let details = labels.get(&student.id);
                        let name = student_name(student, details, index, locale);
                        let active = student.id == selected;
                        let class = details.and_then(StudentLabels::class_name);
                        ui.push_id(&student.id, |ui| {
                            button(ui, &name, class, active, loading && active, max_width, p)
                        })
                        .inner
                    })
                    .collect();
                focus_option(
                    ui,
                    &options,
                    None,
                    [egui::Key::ArrowLeft, egui::Key::ArrowRight],
                );
                options
                    .iter()
                    .zip(students)
                    .find(|(response, student)| response.clicked() && student.id != selected)
                    .map(|(_, student)| student.id.clone())
            })
            .inner
        })
        .inner
}

fn student_name<'a>(
    student: &'a Student,
    details: Option<&'a StudentLabels>,
    index: usize,
    locale: Locale,
) -> Cow<'a, str> {
    details
        .and_then(StudentLabels::name)
        .or(student.name.as_deref())
        .map_or_else(
            || {
                Cow::Owned(locale.format(
                    Message::StudentNumber,
                    &[("count", (index + 1).to_string())],
                ))
            },
            Cow::Borrowed,
        )
}

fn compact(
    ui: &mut egui::Ui,
    students: &[Student],
    labels: &HashMap<String, StudentLabels>,
    selected: &str,
    loading: bool,
    locale: Locale,
    p: Palette,
) -> Option<String> {
    let caption = |index, student: &Student| {
        let details = labels.get(&student.id);
        let name = student_name(student, details, index, locale);
        match details.and_then(StudentLabels::class_name) {
            Some(class) => format!("{name} · {class}"),
            None => name.into_owned(),
        }
    };
    let (index, current) = students
        .iter()
        .enumerate()
        .find(|(_, student)| student.id == selected)?;
    let heading = locale.text(Message::ActiveStudent);
    let label = ui.label(appearance::display(heading, 13.0).color(p.muted));
    let width = ui.available_width();
    ui.scope(|ui| {
        ui.spacing_mut().button_padding = egui::vec2(12.0, 16.0);
        let open = &mut ui.visuals_mut().widgets.open;
        open.corner_radius = 16.into();
        open.bg_fill = p.highest;
        open.weak_bg_fill = p.highest;
        open.fg_stroke.color = p.text;
        let salt = "active-student";
        let id = ui.make_persistent_id(egui::Id::new(salt));
        let was_open = egui::ComboBox::is_open(ui.ctx(), id);
        let chooser = egui::ComboBox::from_id_salt(salt)
            .width(width)
            .height(250.0)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .wrap_mode(egui::TextWrapMode::Truncate)
            .popup_style(egui::style::StyleModifier::new(|style| {
                style.visuals.menu_corner_radius = 16.into();
            }))
            .selected_text(appearance::display(caption(index, current), 14.0))
            .show_ui(ui, |ui| {
                ui.ctx().accesskit_node_builder(ui.unique_id(), |node| {
                    node.set_role(Role::ListBox);
                    node.set_label(heading);
                });
                let rows: Vec<_> = students
                    .iter()
                    .enumerate()
                    .map(|(i, student)| {
                        let active = i == index;
                        let title = caption(i, student);
                        let response = ui
                            .push_id(&student.id, |ui| {
                                ui.add(
                                    egui::Button::selectable(active, title.as_str())
                                        .wrap_mode(egui::TextWrapMode::Truncate)
                                        .min_size(egui::vec2(ui.available_width(), 48.0)),
                                )
                            })
                            .inner;
                        response.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::WidgetType::Button,
                                response.enabled(),
                                title.as_str(),
                            )
                        });
                        list_option(ui, response.id, active);
                        response.on_hover_text(title)
                    })
                    .collect();
                focus_option(
                    ui,
                    &rows,
                    (!was_open).then_some(index),
                    [egui::Key::ArrowUp, egui::Key::ArrowDown],
                );
                let picked = rows.iter().position(egui::Response::clicked);
                if picked.is_some() {
                    ui.close();
                }
                picked
            });
        let open = egui::ComboBox::is_open(ui.ctx(), id);
        ui.ctx().accesskit_node_builder(id, |node| {
            node.set_has_popup(HasPopup::Listbox);
            node.set_expanded(open);
            if loading {
                node.set_busy();
                node.set_description(locale.text(Message::SyncSyncing));
            }
        });
        let picked = chooser.inner.flatten();
        let escape = ui.input(|input| input.key_pressed(egui::Key::Escape));
        if picked.is_some() || (was_open && !open && escape) {
            chooser.response.request_focus();
        }
        let _ = chooser.response.labelled_by(label.id);
        picked
            .filter(|&i| i != index)
            .map(|i| students[i].id.clone())
    })
    .inner
}

fn list_option(ui: &egui::Ui, id: egui::Id, selected: bool) {
    ui.ctx().accesskit_node_builder(id, |node| {
        node.set_role(Role::ListBoxOption);
        node.clear_toggled();
        node.set_selected(selected);
    });
}

fn focus_option(
    ui: &egui::Ui,
    rows: &[egui::Response],
    opening: Option<usize>,
    [previous, next]: [egui::Key; 2],
) {
    use egui::{Key, Modifiers};

    if !ui.memory(|memory| memory.allows_interaction(ui.layer_id())) {
        return;
    }
    let target = opening.or_else(|| {
        let index = rows.iter().position(egui::Response::has_focus)?;
        ui.input_mut(|input| {
            if input.consume_key(Modifiers::NONE, next) {
                Some((index + 1) % rows.len())
            } else if input.consume_key(Modifiers::NONE, previous) {
                Some((index + rows.len() - 1) % rows.len())
            } else if input.consume_key(Modifiers::NONE, Key::Home) {
                Some(0)
            } else if input.consume_key(Modifiers::NONE, Key::End) {
                Some(rows.len() - 1)
            } else {
                None
            }
        })
    });
    if let Some(index) = target {
        ui.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
        rows[index].request_focus();
        rows[index].scroll_to_me(None);
        ui.ctx().request_repaint();
    }
}

fn button(
    ui: &mut egui::Ui,
    name: &str,
    class: Option<&str>,
    active: bool,
    loading: bool,
    max_width: f32,
    p: Palette,
) -> egui::Response {
    let max_text_width = max_width - 62.0;
    let text_galley = |label: &str, font: FontId| {
        let mut job =
            egui::text::LayoutJob::simple_singleline(label.to_owned(), font, Color32::PLACEHOLDER);
        job.wrap.max_width = max_text_width;
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        ui.painter().layout_job(job)
    };
    let name_text = text_galley(
        name,
        FontId::new(14.0, egui::FontFamily::Name("display".into())),
    );
    let class_text = class.map(|class| text_galley(class, FontId::proportional(12.0)));
    let text_width = class_text.as_ref().map_or(name_text.size().x, |class| {
        class.size().x.max(name_text.size().x)
    });
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2((text_width + 62.0).clamp(116.0, max_width), 48.0),
        egui::Sense::click(),
    );
    let label = class.map_or_else(|| name.to_owned(), |class| format!("{name}, {class}"));
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, active, &label));
    list_option(ui, response.id, active);
    if loading {
        let description = Locale::current(ui.ctx()).text(Message::SyncSyncing);
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_busy();
            node.set_description(description);
        });
    }
    if response.clicked() {
        response.request_focus();
    }
    let selected_shape = motion::selection(
        ui.ctx(),
        response.id.with("selected-shape"),
        active,
        motion::FAST_SPATIAL,
    );
    let radius = motion::press_radius(ui.ctx(), &response, 24.0 - 8.0 * selected_shape, 8.0);
    let emphasis = motion::selection(
        ui.ctx(),
        response.id.with("selection-color"),
        active,
        motion::EFFECTS,
    )
    .clamp(0.0, 1.0);
    let inactive = if response.hovered() {
        p.highest
    } else {
        p.high
    };
    let background = inactive.lerp_to_gamma(p.primary_container, emphasis);
    let text = p.muted.lerp_to_gamma(p.on_primary_container, emphasis);
    ui.painter().rect_filled(rect, radius, background);
    if response.is_pointer_button_down_on() {
        ui.painter()
            .rect_filled(rect, radius, text.gamma_multiply(0.12));
    }
    let outline = if appearance::focus_visible(&response) {
        egui::Stroke::new(2.0_f32, p.primary)
    } else {
        p.control_border()
    };
    ui.painter()
        .rect_stroke(rect, radius, outline, egui::StrokeKind::Inside);
    let avatar_center = rect.left_center() + egui::vec2(24.0, 0.0);
    let (avatar_fill, avatar_text) = if active {
        (p.primary, p.on_primary)
    } else {
        (p.secondary_container, p.text)
    };
    appearance::scallop(ui.painter(), avatar_center, 16.0, avatar_fill);
    ui.painter().text(
        avatar_center,
        egui::Align2::CENTER_CENTER,
        appearance::initials(name),
        FontId::proportional(14.0),
        avatar_text,
    );
    let text_height = name_text.size().y + class_text.as_ref().map_or(0.0, |class| class.size().y);
    let text_top = egui::pos2(rect.left() + 48.0, rect.center().y - 0.5 * text_height);
    let next_line = text_top + egui::vec2(0.0, name_text.size().y);
    ui.painter().galley(text_top, name_text, text);
    if let Some(class) = class_text {
        ui.painter().galley(next_line, class, text);
    }
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::accesskit::{Action, ActionRequest};

    #[test]
    fn a_parent_with_one_child_can_see_the_active_child() {
        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        Locale::En.apply(&ctx);
        ctx.enable_accesskit();
        let child = Student {
            id: "synthetic-a".into(),
            name: Some("Synthetic Learner".into()),
        };
        let output = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                assert_eq!(
                    strip(
                        ui,
                        std::slice::from_ref(&child),
                        &HashMap::new(),
                        &child.id,
                        false
                    ),
                    None
                );
            });
        });
        let tree = output.platform_output.accesskit_update.unwrap();
        assert!(tree.nodes.iter().any(|(_, node)| {
            node.role() == Role::Label && node.value() == Some("Synthetic Learner")
        }));
        assert!(
            !tree
                .nodes
                .iter()
                .any(|(_, node)| node.role() == Role::ListBoxOption)
        );
    }

    #[test]
    fn selection_animates_the_surface_and_keeps_the_busy_child_identifiable() {
        for dark in [false, true] {
            let ctx = egui::Context::default();
            appearance::apply(&ctx);
            let p = Palette::at(dark);
            let frame = |time, active, loading| {
                let output = ctx.run(
                    egui::RawInput {
                        time: Some(time),
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            button(ui, "Synthetic Learner", None, active, loading, 260.0, p);
                        });
                    },
                );
                assert!(output.shapes.iter().any(|clipped| {
                    matches!(&clipped.shape, egui::Shape::Text(text) if text.galley.job.text == "SL")
                }));
                output
                    .shapes
                    .iter()
                    .find_map(|clipped| match &clipped.shape {
                        egui::Shape::Rect(rect)
                            if rect.rect.height() == 48.0 && rect.fill != Color32::TRANSPARENT =>
                        {
                            Some(rect.fill)
                        }
                        _ => None,
                    })
                    .unwrap()
            };
            assert_eq!(frame(0.0, false, false), p.high);
            assert_eq!(frame(0.1, true, true), p.high);
            let color = frame(0.14, true, true);
            assert_ne!(color, p.high);
            assert_ne!(color, p.primary_container);
            assert_eq!(frame(0.8, true, false), p.primary_container);
        }
    }

    #[test]
    fn wide_selector_browses_children_and_activates_only_on_enter() {
        use egui::Key;

        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        ctx.enable_accesskit();
        let students: [Student; 3] = std::array::from_fn(|i| Student {
            id: format!("id-{i}"),
            name: Some(format!("Synthetic child {i}")),
        });
        let frame = |key: Option<Key>, selected: &str| {
            let mut chosen = None;
            let mut labels = HashMap::new();
            if selected == "id-2" {
                let mut child = StudentLabels::default();
                child.update(None, Some("7Z"));
                labels.insert(selected.to_owned(), child);
            }
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(820.0, 460.0),
                    )),
                    events: Vec::from_iter(key.map(|key| egui::Event::Key {
                        key,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: egui::Modifiers::NONE,
                    })),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        chosen = strip(ui, &students, &labels, selected, selected != "id-2");
                    });
                },
            );
            (chosen, output.platform_output.accesskit_update.unwrap())
        };
        let (_, initial) = frame(None, "id-0");
        let options: [_; 3] = std::array::from_fn(|i| {
            initial
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.role() == Role::ListBoxOption
                        && node.label() == students[i].name.as_deref()
                })
                .unwrap()
        });
        assert!(initial.nodes.iter().any(|(_, node)| {
            node.role() == Role::ListBox
                && node.label() == Some(Locale::Ro.text(Message::ActiveStudent))
                && node.orientation() == Some(Orientation::Horizontal)
        }));
        assert_eq!(options[0].1.is_selected(), Some(true));
        assert!(options[0].1.is_busy());
        assert!(!options[1].1.is_busy());
        assert_eq!(frame(Some(Key::Tab), "id-0").1.focus, options[0].0);
        let (chosen, moved) = frame(Some(Key::ArrowRight), "id-0");
        assert!(chosen.is_none());
        assert_eq!(moved.focus, options[1].0);
        let (chosen, moved) = frame(Some(Key::End), "id-0");
        assert!(chosen.is_none());
        assert_eq!(moved.focus, options[2].0);
        let (chosen, picked) = frame(Some(Key::Enter), "id-0");
        assert_eq!(chosen.as_deref(), Some("id-2"));
        assert_eq!(picked.focus, options[2].0);
        let (_, switched) = frame(None, "id-2");
        assert_eq!(switched.focus, options[2].0);
        assert!(switched.nodes.iter().any(|(id, node)| {
            *id == options[2].0
                && node.label() == Some("Synthetic child 2, 7Z")
                && node.is_selected() == Some(true)
                && !node.is_busy()
        }));
    }

    #[test]
    fn compact_selector_browses_children_without_switching_until_enter() {
        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        ctx.enable_accesskit();
        let students: [Student; 8] = std::array::from_fn(|i| Student {
            id: format!("id-{i}"),
            name: Some(format!("Synthetic child {i}")),
        });
        let labels = HashMap::new();
        let frame = |key: Option<egui::Key>| {
            let mut chosen = None;
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(380.0, 540.0),
                    )),
                    events: Vec::from_iter(key.map(|key| egui::Event::Key {
                        key,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: egui::Modifiers::NONE,
                    })),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        chosen = strip(ui, &students, &labels, "id-2", true);
                    });
                },
            );
            (chosen, output.platform_output.accesskit_update.unwrap())
        };
        use egui::Key;
        let (_, root) = frame(None::<Key>);
        let (chooser, button) = root
            .nodes
            .iter()
            .find(|(_, node)| node.role() == Role::ComboBox)
            .unwrap();
        assert_eq!(frame(Some(Key::Tab)).1.focus, *chooser);
        let (chosen, opened) = frame(Some(Key::Enter));
        assert!(chosen.is_none());
        let option = |n: usize| {
            let label = students[n].name.as_deref();
            opened
                .nodes
                .iter()
                .find(|(_, node)| node.label() == label)
                .unwrap()
        };
        assert_eq!(opened.focus, option(2).0);
        assert!(button.is_busy());
        assert_eq!(option(2).1.role(), Role::ListBoxOption);
        assert_eq!(option(2).1.is_selected(), Some(true));
        assert_eq!(option(7).1.is_selected(), Some(false));

        let (chosen, down) = frame(Some(Key::ArrowDown));
        assert!(chosen.is_none());
        assert_eq!(down.focus, option(3).0);
        let (chosen, last) = frame(Some(Key::End));
        assert!(chosen.is_none());
        assert_eq!(last.focus, option(7).0);
        assert_eq!(frame(Some(Key::ArrowDown)).1.focus, option(0).0);
        let (chosen, closed) = frame(Some(Key::Escape));
        assert!(chosen.is_none());
        assert_eq!(closed.focus, *chooser);
        assert_eq!(frame(Some(Key::Enter)).1.focus, option(2).0);
        frame(Some(Key::End));
        let (chosen, picked) = frame(Some(Key::Enter));
        assert_eq!(chosen.as_deref(), Some("id-7"));
        assert_eq!(picked.focus, *chooser);
    }

    #[test]
    fn compact_selector_exposes_and_selects_a_child_outside_the_visible_strip() {
        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        ctx.enable_accesskit();
        let students = [
            Student {
                id: "id-a".into(),
                name: Some("Synthetic child A".into()),
            },
            Student {
                id: "id-b".into(),
                name: Some("Synthetic child B".into()),
            },
            Student {
                id: "id-c".into(),
                name: Some("Synthetic child C".into()),
            },
        ];
        let labels = HashMap::new();
        let frame = |events| {
            let mut chosen = None;
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(380.0, 540.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        chosen = strip(ui, &students, &labels, "id-a", false);
                    });
                },
            );
            (chosen, output.platform_output.accesskit_update.unwrap())
        };
        let click = |target| {
            vec![egui::Event::AccessKitActionRequest(ActionRequest {
                action: Action::Click,
                target,
                data: None,
            })]
        };
        let (_, root) = frame(Vec::new());
        let (chooser, button) = root
            .nodes
            .iter()
            .find(|(_, node)| node.role() == Role::ComboBox)
            .unwrap();
        assert!(button.bounds().unwrap().height() >= 48.0);
        let (_, menu) = frame(click(*chooser));
        let (third, _) = menu
            .nodes
            .iter()
            .find(|(_, node)| node.label() == Some("Synthetic child C"))
            .unwrap();
        assert_eq!(frame(click(*third)).0.as_deref(), Some("id-c"));
    }
}
