//! Student controls for parent accounts. The app owns selection and portal reads.

use std::{borrow::Cow, collections::HashMap};

use eframe::egui::{self, Color32, FontId};
use open_sime_native::portal::login::Student;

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
    if students.len() < 2 {
        return None;
    }
    let locale = Locale::current(ui.ctx());
    let p = Palette::current(ui.ctx());
    let width = ui.available_width();
    let gaps = (students.len() - 1) as f32 * ui.spacing().item_spacing.x;
    let width_per_child = (width - gaps) / students.len() as f32;
    if width < 480.0 || width_per_child < 144.0 {
        return compact(ui, students, labels, selected, locale, p);
    }
    let max_width = width_per_child.min(340.0);
    egui::ScrollArea::horizontal()
        .id_salt("student-strip")
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let mut next = None;
                for (index, student) in students.iter().enumerate() {
                    let details = labels.get(&student.id);
                    let name = student_name(student, details, index, locale);
                    let active = student.id == selected;
                    let class = details.and_then(StudentLabels::class_name);
                    if button(ui, &name, class, active, loading && active, max_width, p).clicked()
                        && !active
                    {
                        next = Some(student.id.clone());
                    }
                }
                next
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
    let label =
        ui.label(appearance::display(locale.text(Message::ActiveStudent), 13.0).color(p.muted));
    let width = ui.available_width();
    ui.scope(|ui| {
        ui.spacing_mut().button_padding = egui::vec2(12.0, 16.0);
        let open = &mut ui.visuals_mut().widgets.open;
        open.corner_radius = 16.into();
        open.bg_fill = p.highest;
        open.weak_bg_fill = p.highest;
        let chooser = egui::ComboBox::from_id_salt("active-student")
            .width(width)
            .height(250.0)
            .wrap_mode(egui::TextWrapMode::Truncate)
            .popup_style(egui::style::StyleModifier::new(|style| {
                style.visuals.menu_corner_radius = 16.into();
            }))
            .selected_text(appearance::display(caption(index, current), 14.0))
            .show_ui(ui, |ui| {
                students.iter().enumerate().find_map(|(index, student)| {
                    let active = student.id == selected;
                    let row = egui::Button::selectable(active, caption(index, student))
                        .wrap_mode(egui::TextWrapMode::Truncate)
                        .min_size(egui::vec2(ui.available_width(), 48.0));
                    (ui.add(row).clicked() && !active).then(|| student.id.clone())
                })
            });
        let _ = chooser.response.labelled_by(label.id);
        chooser.inner.flatten()
    })
    .inner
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
    let (color, text) = if active {
        (p.primary, p.on_primary)
    } else {
        (p.high, p.muted)
    };
    let max_text_width = max_width - 62.0;
    let text_galley = |label: &str, font: FontId| {
        let mut job = egui::text::LayoutJob::simple_singleline(label.to_owned(), font, text);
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
    let height = if appearance::options(ui.ctx()).simple {
        56.0
    } else {
        48.0
    };
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2((text_width + 62.0).clamp(116.0, max_width), height),
        egui::Sense::click(),
    );
    let label = class.map_or_else(|| name.to_owned(), |class| format!("{name}, {class}"));
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, active, &label));
    if response.clicked() {
        response.request_focus();
    }
    let reduced = appearance::options(ui.ctx()).reduce_motion;
    let selected_shape = motion::selection(
        ui.ctx(),
        response.id.with("selected-shape"),
        active,
        motion::FAST_SPATIAL,
        reduced,
    );
    let radius = motion::press_radius(
        ui.ctx(),
        &response,
        24.0 - 8.0 * selected_shape,
        8.0,
        reduced,
    );
    let background = if response.hovered() && !active {
        p.highest
    } else {
        color
    };
    ui.painter().rect_filled(rect, radius, background);
    if response.is_pointer_button_down_on() {
        ui.painter()
            .rect_filled(rect, radius, text.gamma_multiply(0.12));
    }
    let outline = if response.has_focus() {
        egui::Stroke::new(2.0_f32, if active { p.on_primary } else { p.primary })
    } else {
        p.control_border()
    };
    ui.painter()
        .rect_stroke(rect, radius, outline, egui::StrokeKind::Inside);
    let avatar_center = rect.left_center() + egui::vec2(24.0, 0.0);
    let (avatar_fill, avatar_text) = if active {
        (p.primary_container, p.on_primary_container)
    } else {
        (p.secondary_container, p.text)
    };
    appearance::scallop(ui.painter(), avatar_center, 16.0, avatar_fill);
    let initials = if loading {
        "…".into()
    } else {
        appearance::initials(name)
    };
    ui.painter().text(
        avatar_center,
        egui::Align2::CENTER_CENTER,
        initials,
        FontId::proportional(14.0),
        avatar_text,
    );
    let text_height = name_text.size().y + class_text.as_ref().map_or(0.0, |class| class.size().y);
    let text_top = egui::pos2(rect.left() + 48.0, rect.center().y - 0.5 * text_height);
    let next_line = text_top + egui::vec2(0.0, name_text.size().y);
    ui.painter()
        .galley(text_top, name_text, Color32::PLACEHOLDER);
    if let Some(class) = class_text {
        ui.painter().galley(next_line, class, Color32::PLACEHOLDER);
    }
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::accesskit::{Action, ActionRequest, Role};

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
