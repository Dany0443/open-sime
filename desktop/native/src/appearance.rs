//! Native rendering of the desktop web client's Material 3 tokens.

use eframe::egui::{self, Color32, Stroke, epaint::RectShape};

use crate::{
    locale::{Locale, Message},
    motion,
};

#[derive(Clone, Copy)]
pub struct Palette {
    pub surface: Color32,
    pub low: Color32,
    pub container: Color32,
    pub high: Color32,
    pub highest: Color32,
    pub input: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub primary: Color32,
    pub on_primary: Color32,
    pub primary_container: Color32,
    pub on_primary_container: Color32,
    pub tertiary: Color32,
    pub on_tertiary: Color32,
    pub tertiary_container: Color32,
    pub on_tertiary_container: Color32,
    pub outline: Color32,
    pub divider: Color32,
    pub success: Color32,
    pub success_container: Color32,
    pub on_success_container: Color32,
    pub warning_container: Color32,
    pub on_warning_container: Color32,
    pub error: Color32,
    pub error_container: Color32,
    pub on_error_container: Color32,
    pub secondary_container: Color32,
    pub on_secondary_container: Color32,
    high_contrast: bool,
}

impl Palette {
    pub fn at(dark: bool) -> Self {
        let rgb = |hex: u32| Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8);
        let color = |light, night| rgb(if dark { night } else { light });
        Self {
            surface: color(0xfbf8ff, 0x121318),
            low: color(0xf5f2fa, 0x1b1b21),
            container: color(0xefedf4, 0x1f1f25),
            high: color(0xe9e7ef, 0x292a2f),
            highest: color(0xe3e1e9, 0x34343a),
            input: color(0xffffff, 0x0d0e13),
            text: color(0x1b1b1f, 0xe4e1e9),
            muted: color(0x46464f, 0xc7c5d0),
            primary: color(0x4355b9, 0xbac3ff),
            on_primary: color(0xffffff, 0x08218a),
            primary_container: color(0xdee0ff, 0x293ca0),
            on_primary_container: color(0x00105c, 0xdee0ff),
            tertiary: color(0x9a4521, 0xffb596),
            on_tertiary: color(0xffffff, 0x581e00),
            tertiary_container: color(0xffdbcd, 0x7b2f0a),
            on_tertiary_container: color(0x380d00, 0xffdbcd),
            outline: color(0x777680, 0x918f9a),
            divider: color(0xc7c5d0, 0x46464f),
            success: color(0x1b6b3a, 0x8fd9a5),
            success_container: color(0xb4f1c3, 0x00522a),
            on_success_container: color(0x002110, 0xaef2c0),
            warning_container: color(0xffddb5, 0x693c00),
            on_warning_container: color(0x2c1600, 0xffddb5),
            error: color(0xba1a1a, 0xffb4ab),
            error_container: color(0xffdad6, 0x93000a),
            on_error_container: color(0x410002, 0xffdad6),
            secondary_container: color(0xdfe1f9, 0x424659),
            on_secondary_container: color(0x161b2c, 0xdfe1f9),
            high_contrast: false,
        }
    }

    pub fn current(ctx: &egui::Context) -> Self {
        Self::at(ctx.theme() == egui::Theme::Dark).with_contrast(options(ctx).high_contrast)
    }

    fn with_contrast(mut self, high_contrast: bool) -> Self {
        if high_contrast {
            self.outline = self.text;
            self.divider = self.text;
            self.muted = self.text;
        }
        self.high_contrast = high_contrast;
        self
    }

    pub fn control_border(self) -> Stroke {
        if self.high_contrast {
            Stroke::new(2.0_f32, self.outline)
        } else {
            Stroke::NONE
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct AppearanceOptions {
    pub high_contrast: bool,
    pub reduce_motion: bool,
    pub simple: bool,
}

pub fn options(ctx: &egui::Context) -> AppearanceOptions {
    ctx.data_mut(|data| {
        data.get_temp(egui::Id::new("appearance"))
            .unwrap_or_default()
    })
}

pub fn apply(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let display = egui::FontFamily::Name("display".into());
    fonts.families.insert(
        display.clone(),
        fonts.families[&egui::FontFamily::Proportional].clone(),
    );
    // Roboto 2.138 from openSUSE's google-roboto-fonts package.
    for (name, bytes, family) in [
        (
            "Roboto Regular",
            include_bytes!("../fonts/Roboto-Regular.ttf").as_slice(),
            egui::FontFamily::Proportional,
        ),
        (
            "Roboto Bold",
            include_bytes!("../fonts/Roboto-Bold.ttf").as_slice(),
            display.clone(),
        ),
    ] {
        add_typeface(&mut fonts, family, name, egui::FontData::from_static(bytes));
    }
    #[cfg(target_os = "windows")]
    if let Some(root) = std::env::var_os("WINDIR") {
        let directory = std::path::PathBuf::from(root).join("Fonts");
        for (filename, family) in [
            ("segoeui.ttf", egui::FontFamily::Proportional),
            ("segoeuib.ttf", display),
        ] {
            if let Ok(bytes) = std::fs::read(directory.join(filename)) {
                add_typeface(
                    &mut fonts,
                    family,
                    filename,
                    egui::FontData::from_owned(bytes),
                );
            }
        }
    }
    ctx.set_fonts(fonts);
    configure(ctx, AppearanceOptions::default());
}

fn add_typeface(
    fonts: &mut egui::FontDefinitions,
    family: egui::FontFamily,
    name: &str,
    face: egui::FontData,
) {
    fonts.font_data.insert(name.into(), face.into());
    fonts
        .families
        .entry(family)
        .or_default()
        .insert(0, name.into());
}

pub fn configure(ctx: &egui::Context, options: AppearanceOptions) {
    ctx.data_mut(|data| data.insert_temp(egui::Id::new("appearance"), options));
    for mode in [egui::Theme::Light, egui::Theme::Dark] {
        let dark = mode == egui::Theme::Dark;
        let p = Palette::at(dark).with_contrast(options.high_contrast);
        let mut style = if dark {
            egui::Style {
                visuals: egui::Visuals::dark(),
                ..Default::default()
            }
        } else {
            egui::Style::default()
        };
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.interact_size.y = if options.simple { 48.0 } else { 40.0 };
        if options.reduce_motion {
            style.animation_time = 0.0;
            style.scroll_animation = egui::style::ScrollAnimation::none();
        }
        for (style_key, size) in [
            (egui::TextStyle::Body, 15.0),
            (egui::TextStyle::Button, 14.0),
            (egui::TextStyle::Heading, 26.0),
        ] {
            style
                .text_styles
                .insert(style_key, egui::FontId::proportional(size));
        }
        let v = &mut style.visuals;
        v.panel_fill = p.surface;
        v.window_fill = p.low;
        v.override_text_color = Some(p.text);
        v.extreme_bg_color = p.input;
        v.faint_bg_color = p.low;
        v.selection.bg_fill = p.secondary_container;
        v.selection.stroke = Stroke::new(
            if options.high_contrast {
                4.0_f32
            } else {
                2.0_f32
            },
            p.primary,
        );
        v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.outline);
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.divider);
        for (state, fill) in [
            (&mut v.widgets.inactive, p.high),
            (&mut v.widgets.hovered, p.highest),
            (&mut v.widgets.active, p.secondary_container),
        ] {
            if options.high_contrast {
                state.bg_stroke = p.control_border();
            }
            state.bg_fill = fill;
            state.weak_bg_fill = fill;
            state.fg_stroke = Stroke::new(1.0_f32, p.text);
            state.corner_radius = 16.into();
        }
        ctx.set_style_of(mode, style);
    }
}

/// The same two-tone graduation cap as web/public/assets/favicon.svg.
pub fn brand_icon(ui: &mut egui::Ui, side: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(side), egui::Sense::hover());
    let paint = ui.painter();
    paint.rect_filled(rect, side * 18.0 / 64.0, Color32::from_rgb(58, 91, 169));
    let points = |points: &[(f32, f32)]| {
        points
            .iter()
            .map(|&(x, y)| rect.min + egui::vec2(x, y) * side / 64.0)
            .collect()
    };
    paint.add(egui::Shape::convex_polygon(
        points(&[(14.0, 24.0), (32.0, 15.0), (50.0, 24.0), (32.0, 33.0)]),
        Color32::from_rgb(217, 226, 255),
        Stroke::NONE,
    ));
    paint.add(egui::Shape::convex_polygon(
        points(&[
            (22.0, 31.0),
            (32.0, 36.0),
            (42.0, 31.0),
            (42.0, 41.0),
            (39.0, 45.0),
            (32.0, 47.0),
            (25.0, 45.0),
            (22.0, 41.0),
        ]),
        Color32::from_rgb(176, 198, 255),
        Stroke::NONE,
    ));
}

pub fn scallop(painter: &egui::Painter, center: egui::Pos2, radius: f32, color: Color32) {
    const STEPS: u32 = 120;
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(center, color);
    for index in 0..STEPS {
        let angle = index as f32 * std::f32::consts::TAU / STEPS as f32;
        let size = radius * (1.0 + 0.07 * (10.0 * angle).cos()) / 1.07;
        mesh.colored_vertex(center + egui::Vec2::angled(angle) * size, color);
        mesh.add_triangle(0, index + 1, (index + 1) % STEPS + 1);
    }
    painter.add(egui::Shape::mesh(mesh));
}

pub fn pill(title: impl Into<egui::WidgetText>, fill: Color32, radius: u8) -> Pill {
    Pill {
        button: egui::Button::new(title)
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::NONE),
        fill,
        border: Stroke::NONE,
        radius,
        selected: None,
    }
}

#[must_use]
pub struct Pill {
    button: egui::Button<'static>,
    fill: Color32,
    border: Stroke,
    radius: u8,
    selected: Option<bool>,
}

impl Pill {
    pub fn stroke(mut self, border: Stroke) -> Self {
        self.border = border;
        self
    }

    pub fn min_size(mut self, size: egui::Vec2) -> Self {
        self.button = self.button.min_size(size);
        self
    }

    pub fn wrap(mut self) -> Self {
        self.button = self.button.wrap();
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = Some(selected);
        self
    }
}

impl egui::Widget for Pill {
    fn ui(self, ui: &mut egui::Ui) -> egui::Response {
        // Keep egui's button layout, text and activation, and paint the animated
        // surface behind them using the real response and its stable hit area.
        let surface = ui.painter().add(egui::Shape::Noop);
        let state_layer = ui.painter().add(egui::Shape::Noop);
        let response = self.button.ui(ui);
        if ui.is_rect_visible(response.rect) {
            let p = Palette::current(ui.ctx());
            let reduced = options(ui.ctx()).reduce_motion;
            let resting = f32::from(self.radius);
            let resting = self.selected.map_or(resting, |selected| {
                let progress = motion::selection(
                    ui.ctx(),
                    response.id.with("pill-selection"),
                    selected,
                    motion::FAST_SPATIAL,
                    reduced,
                );
                egui::lerp(resting..=16.0, progress)
            });
            let radius = motion::press_radius(ui.ctx(), &response, resting, 8.0, reduced);
            let primary = self.fill == p.primary;
            let border = if response.has_focus() {
                Stroke::new(2.0_f32, if primary { p.on_primary } else { p.primary })
            } else {
                self.border
            };
            let painter = ui.painter();
            painter.set(
                surface,
                RectShape::new(
                    response.rect,
                    radius,
                    self.fill,
                    border,
                    egui::StrokeKind::Inside,
                ),
            );
            let hovered = motion::selection(
                ui.ctx(),
                response.id.with("pill-hover"),
                response.enabled() && response.hovered(),
                motion::EFFECTS,
                reduced,
            )
            .clamp(0.0, 1.0);
            let opacity = if response.is_pointer_button_down_on() {
                0.12
            } else {
                0.08 * hovered
            };
            if opacity > 0.0 {
                let ink = if primary { p.on_primary } else { p.text };
                painter.set(
                    state_layer,
                    RectShape::filled(response.rect, radius, ink.gamma_multiply(opacity)),
                );
            }
        }
        response
    }
}

pub fn initials(name: &str) -> String {
    name.split_whitespace()
        .take(2)
        .filter_map(|word| word.chars().next())
        .flat_map(char::to_uppercase)
        .collect()
}

pub fn display(text: impl Into<String>, size: f32) -> egui::RichText {
    egui::RichText::new(text).font(egui::FontId::new(
        size,
        egui::FontFamily::Name("display".into()),
    ))
}

pub fn spinner(ui: &mut egui::Ui) {
    let size = ui.spacing().interact_size.y;
    let (rect, response) = ui.allocate_exact_size(egui::Vec2::splat(size), egui::Sense::hover());
    let label = Locale::current(ui.ctx()).text(Message::Loading);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::ProgressIndicator, true, label)
    });
    if !ui.is_rect_visible(rect) {
        return;
    }

    let reduced = options(ui.ctx()).reduce_motion;
    let phase = if reduced {
        0.0
    } else {
        motion::repaint_loading(ui.ctx());
        ui.input(|input| input.time.rem_euclid(1.3) as f32 / 1.3)
    };
    let turn = phase * std::f32::consts::TAU;
    let start = turn - std::f32::consts::FRAC_PI_2;
    let sweep = (0.65 - 0.29 * turn.cos()) * std::f32::consts::TAU;
    let radius = (size / 2.0 - 2.0).max(1.0);
    let points = (0..=16)
        .map(|step| {
            let angle = start + sweep * step as f32 / 16.0;
            let (sin, cos) = angle.sin_cos();
            rect.center() + radius * egui::vec2(cos, sin)
        })
        .collect();
    let palette = Palette::current(ui.ctx());
    ui.painter()
        .circle_stroke(rect.center(), radius, Stroke::new(2.0_f32, palette.highest));
    ui.painter().add(egui::Shape::line(
        points,
        Stroke::new(2.5_f32, palette.primary),
    ));
}

pub fn loading_surface(ui: &mut egui::Ui, height: f32) {
    let p = Palette::current(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), height),
        egui::Sense::hover(),
    );
    ui.painter().rect(
        rect,
        24,
        p.container,
        p.control_border(),
        egui::StrokeKind::Inside,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pill_morphs_while_pressed_without_changing_its_hit_area() {
        let ctx = egui::Context::default();
        apply(&ctx);
        let fill = Palette::at(false).primary;
        let frame = |time, events| {
            let mut bounds = egui::Rect::NOTHING;
            let mut clicked = false;
            let output = ctx.run(
                egui::RawInput {
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let response =
                            ui.add(pill("Apply", fill, 24).min_size(egui::vec2(112.0, 48.0)));
                        bounds = response.rect;
                        clicked = response.clicked();
                    });
                },
            );
            let radius = output
                .shapes
                .iter()
                .find_map(|item| match &item.shape {
                    egui::Shape::Rect(rect) if rect.fill == fill => Some(rect.corner_radius.nw),
                    _ => None,
                })
                .unwrap();
            (bounds, radius, clicked)
        };
        let (target, resting, _) = frame(0.0, Vec::new());
        let pos = target.center();
        let pointer = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let (_, start, _) = frame(0.016, vec![egui::Event::PointerMoved(pos), pointer(true)]);
        let (held_bounds, held, _) = frame(0.08, Vec::new());
        assert_eq!(resting, 24);
        assert_eq!(start, resting);
        assert!(held < resting);
        assert_eq!(held_bounds, target);
        assert!(frame(0.096, vec![pointer(false)]).2);
        assert_eq!(frame(0.8, Vec::new()).1, resting);

        configure(
            &ctx,
            AppearanceOptions {
                reduce_motion: true,
                ..Default::default()
            },
        );
        let (bounds, reduced, _) = frame(0.9, vec![pointer(true)]);
        assert_eq!(bounds, target);
        assert_eq!(reduced, 8);
    }
}
