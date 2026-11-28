//! The parent account's student strip. The app owns selection and portal reads.

use std::collections::HashMap;

use eframe::egui::{self, Color32, FontId};
use open_sime_native::portal::login::Student;

use crate::{
    appearance::{self, Palette},
    locale::{Locale, Message},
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
    let max_width = (ui.available_width() * 0.78).clamp(120.0, 340.0);
    egui::ScrollArea::horizontal()
        .id_salt("student-strip")
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let mut next = None;
                for (index, student) in students.iter().enumerate() {
                    let details = labels.get(&student.id);
                    let fallback;
                    let name = if let Some(name) = details
                        .and_then(StudentLabels::name)
                        .or(student.name.as_deref())
                    {
                        name
                    } else {
                        fallback = locale.format(
                            Message::StudentNumber,
                            &[("count", (index + 1).to_string())],
                        );
                        &fallback
                    };
                    let active = student.id == selected;
                    let class = details.and_then(StudentLabels::class_name);
                    if button(ui, name, class, active, loading && active, max_width, p).clicked() {
                        next = Some(student.id.clone());
                    }
                }
                next
            })
            .inner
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
    let (color, text, radius) = if active {
        (p.primary, p.on_primary, 16)
    } else {
        (p.high, p.muted, 24)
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
    let background = if response.hovered() && !active {
        p.highest
    } else {
        color
    };
    ui.painter().rect_filled(rect, radius, background);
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
