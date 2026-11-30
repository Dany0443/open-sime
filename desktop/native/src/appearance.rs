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
        Self::blend(if dark { 1.0 } else { 0.0 })
    }

    fn blend(darkness: f32) -> Self {
        let rgb = |hex: u32| Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8);
        let color = |light, dark| rgb(light).lerp_to_gamma(rgb(dark), darkness);
        let mut palette = Self {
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
        };
        if darkness > 0.0 && darkness < 1.0 {
            // Light and dark ink cross in the middle of the transition.
            // Keep text readable as its background moves through that range.
            palette.text = readable(palette.text, palette.high);
            palette.muted = readable(palette.muted, palette.high);
            palette.primary = readable(palette.primary, palette.surface);
            palette.on_primary = readable(palette.on_primary, palette.primary);
            palette.on_primary_container =
                readable(palette.on_primary_container, palette.primary_container);
            palette.on_secondary_container =
                readable(palette.on_secondary_container, palette.secondary_container);
            palette.on_tertiary = readable(palette.on_tertiary, palette.tertiary);
            palette.on_tertiary_container =
                readable(palette.on_tertiary_container, palette.tertiary_container);
            palette.on_success_container =
                readable(palette.on_success_container, palette.success_container);
            palette.on_warning_container =
                readable(palette.on_warning_container, palette.warning_container);
            palette.on_error_container =
                readable(palette.on_error_container, palette.error_container);
        }
        palette
    }

    pub fn current(ctx: &egui::Context) -> Self {
        let options = options(ctx);
        if !options.high_contrast
            && let Some(palette) = ctx.data(|data| data.get_temp(egui::Id::new("theme-paint")))
        {
            return palette;
        }
        Self::at(ctx.theme() == egui::Theme::Dark).with_contrast(options.high_contrast)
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

fn luminance(color: Color32) -> f32 {
    let [r, g, b, _] = color.to_array();
    let linear = |channel| {
        let srgb = f32::from(channel) / 255.0;
        if srgb <= 0.04045 {
            srgb / 12.92
        } else {
            ((srgb + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
}

fn readable(ink: Color32, surface: Color32) -> Color32 {
    let paper = luminance(surface);
    let ink_luminance = luminance(ink);
    let contrast = (paper.max(ink_luminance) + 0.05) / (paper.min(ink_luminance) + 0.05);
    if contrast >= 4.5 {
        ink
    } else if paper >= 0.179 {
        Color32::BLACK
    } else {
        Color32::WHITE
    }
}

#[derive(Clone, Copy, Default)]
pub struct AppearanceOptions {
    pub high_contrast: bool,
}

pub fn options(ctx: &egui::Context) -> AppearanceOptions {
    ctx.data_mut(|data| {
        data.get_temp(egui::Id::new("appearance"))
            .unwrap_or_default()
    })
}

const KEYBOARD_FOCUS: &str = "show-keyboard-focus";

pub fn focus_visible(response: &egui::Response) -> bool {
    response.has_focus()
        && response.enabled()
        && response.ctx.data(|data| {
            data.get_temp::<bool>(egui::Id::new(KEYBOARD_FOCUS))
                .unwrap_or(true)
        })
}

fn paint_focus_underline(painter: &egui::Painter, response: &egui::Response, color: Color32) {
    if focus_visible(response) {
        let center = response.rect.center_bottom() - egui::vec2(0.0, 6.0);
        let half_width = egui::vec2(8.0, 0.0);
        painter.line_segment(
            [center - half_width, center + half_width],
            Stroke::new(2.0_f32, color),
        );
    }
}

pub fn apply(ctx: &egui::Context) {
    ctx.on_begin_pass("theme transition", std::sync::Arc::new(paint_theme_frame));
    ctx.on_end_pass(
        "theme transition",
        std::sync::Arc::new(|ctx| {
            ctx.data_mut(|data| data.remove::<Palette>(egui::Id::new("theme-paint")));
        }),
    );
    ctx.on_begin_pass(
        "focus visibility",
        std::sync::Arc::new(|ctx| {
            let keyboard = ctx.input(|input| {
                input.events.iter().rev().find_map(|event| match event {
                    egui::Event::PointerButton { pressed: true, .. } => Some(false),
                    egui::Event::Key { pressed: true, .. }
                    | egui::Event::AccessKitActionRequest(_) => Some(true),
                    _ => None,
                })
            });
            if let Some(keyboard) = keyboard {
                ctx.data_mut(|data| data.insert_temp(egui::Id::new(KEYBOARD_FOCUS), keyboard));
            }
        }),
    );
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
        style.spacing.interact_size.y = 40.0;
        for (style_key, size) in [
            (egui::TextStyle::Body, 15.0),
            (egui::TextStyle::Button, 14.0),
            (egui::TextStyle::Heading, 26.0),
        ] {
            style
                .text_styles
                .insert(style_key, egui::FontId::proportional(size));
        }
        apply_visuals(&mut style, p);
        ctx.set_style_of(mode, style);
    }
}

fn paint_theme_frame(ctx: &egui::Context) {
    let dark = ctx.theme() == egui::Theme::Dark;
    let high_contrast = options(ctx).high_contrast;
    let progress = motion::selection(
        ctx,
        egui::Id::new("theme-transition"),
        dark,
        motion::EFFECTS,
    );
    let target = if dark { 1.0 } else { 0.0 };
    let in_transition = !high_contrast && progress != target;
    let palette = if in_transition {
        Palette::blend(progress)
    } else {
        Palette::at(dark).with_contrast(high_contrast)
    };
    let was_in_transition = ctx.data_mut(|data| {
        let active = data.get_temp_mut_or_default::<bool>(egui::Id::new("theme-transition-active"));
        let previous = std::mem::replace(active, in_transition);
        data.insert_temp(egui::Id::new("theme-paint"), palette);
        previous
    });
    if in_transition || was_in_transition {
        ctx.style_mut(|style| apply_visuals(style, palette));
    }
}

fn apply_visuals(style: &mut egui::Style, p: Palette) {
    let v = &mut style.visuals;
    v.panel_fill = p.surface;
    v.window_fill = p.low;
    v.override_text_color = Some(p.text);
    v.extreme_bg_color = p.input;
    v.faint_bg_color = p.low;
    v.selection.bg_fill = p.secondary_container;
    v.selection.stroke = Stroke::new(if p.high_contrast { 4.0_f32 } else { 2.0_f32 }, p.primary);
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.outline);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.divider);
    for (state, fill) in [
        (&mut v.widgets.inactive, p.high),
        (&mut v.widgets.hovered, p.highest),
        (&mut v.widgets.active, p.secondary_container),
    ] {
        if p.high_contrast {
            state.bg_stroke = p.control_border();
        }
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.fg_stroke = Stroke::new(1.0_f32, p.text);
        state.corner_radius = 16.into();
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
    painter.add(egui::Shape::mesh(scallop_mesh(center, radius, 0.0, color)));
}

pub fn scallop_mesh(center: egui::Pos2, radius: f32, rotation: f32, color: Color32) -> egui::Mesh {
    const STEPS: u32 = 120;
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(center, color);
    for index in 0..STEPS {
        let angle = index as f32 * std::f32::consts::TAU / STEPS as f32;
        let size = radius * (1.0 + 0.07 * (10.0 * angle).cos()) / 1.07;
        mesh.colored_vertex(center + egui::Vec2::angled(angle + rotation) * size, color);
        mesh.add_triangle(0, index + 1, (index + 1) % STEPS + 1);
    }
    mesh
}

/// Returns the newly activated segment, including an explicit re-selection.
pub fn segmented_pair(
    ui: &mut egui::Ui,
    width: f32,
    second_selected: bool,
    labels: [&str; 2],
) -> Option<bool> {
    let (track, group) = ui.allocate_exact_size(egui::vec2(width, 56.0), egui::Sense::hover());
    let inner = track.shrink(4.0);
    let size = egui::vec2(inner.width() / 2.0, inner.height());
    let buttons = [0, 1].map(|index| {
        let min = inner.min + egui::vec2(size.x * index as f32, 0.0);
        ui.interact(
            egui::Rect::from_min_size(min, size),
            group.id.with(index),
            egui::Sense::click(),
        )
    });
    let keyboard = if ui.is_enabled()
        && ui.memory(|memory| {
            memory.allows_interaction(ui.layer_id())
                && buttons
                    .iter()
                    .any(|button| memory.focused() == Some(button.id))
        }) {
        ui.input_mut(|input| {
            if input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft) {
                Some(0)
            } else if input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight) {
                Some(1)
            } else {
                None
            }
        })
    } else {
        None
    };
    if keyboard.is_some() {
        ui.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
    }
    let activated = keyboard.or_else(|| buttons.iter().position(egui::Response::clicked));
    if let Some(index) = activated {
        buttons[index].request_focus();
        ui.ctx().request_repaint();
    }
    let selected = activated.unwrap_or(usize::from(second_selected));
    let p = Palette::current(ui.ctx());
    let options = options(ui.ctx());
    let slide = motion::selection(
        ui.ctx(),
        group.id.with("indicator"),
        selected == 1,
        motion::SPATIAL,
    )
    .clamp(0.0, 1.0);
    let painter = ui.painter();
    painter.rect(
        track,
        28,
        p.high,
        p.control_border(),
        egui::StrokeKind::Inside,
    );
    painter.rect(
        egui::Rect::from_min_size(inner.min + egui::vec2(size.x * slide, 0.0), size),
        24,
        p.primary_container,
        if options.high_contrast {
            Stroke::new(2.0_f32, p.primary)
        } else {
            Stroke::NONE
        },
        egui::StrokeKind::Inside,
    );

    for (index, (button, title)) in buttons.iter().zip(labels).enumerate() {
        let active = index == selected;
        button.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::RadioButton,
                button.enabled(),
                active,
                title,
            )
        });
        let radius = motion::press_radius(ui.ctx(), button, 24.0, 12.0);
        if button.hovered() || button.is_pointer_button_down_on() {
            let strength = if button.is_pointer_button_down_on() {
                0.12
            } else {
                0.08
            };
            painter.rect_filled(button.rect, radius, p.text.gamma_multiply(strength));
        }
        paint_focus_underline(painter, button, p.primary);
        let font = if active {
            egui::FontId::new(14.0, egui::FontFamily::Name("display".into()))
        } else {
            egui::FontId::proportional(14.0)
        };
        painter.text(
            button.rect.center(),
            egui::Align2::CENTER_CENTER,
            title,
            font,
            p.text,
        );
    }
    activated.map(|index| index == 1)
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
            let resting = f32::from(self.radius);
            let resting = self.selected.map_or(resting, |selected| {
                let progress = motion::selection(
                    ui.ctx(),
                    response.id.with("pill-selection"),
                    selected,
                    motion::FAST_SPATIAL,
                );
                egui::lerp(resting..=16.0, progress)
            });
            let radius = motion::press_radius(ui.ctx(), &response, resting, 8.0);
            let primary = self.fill == p.primary;
            let painter = ui.painter();
            painter.set(
                surface,
                RectShape::new(
                    response.rect,
                    radius,
                    self.fill,
                    self.border,
                    egui::StrokeKind::Inside,
                ),
            );
            let hovered = motion::selection(
                ui.ctx(),
                response.id.with("pill-hover"),
                response.enabled() && response.hovered(),
                motion::EFFECTS,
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
            paint_focus_underline(
                painter,
                &response,
                if primary { p.on_primary } else { p.primary },
            );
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

pub fn heading(ui: &mut egui::Ui, title: &str, size: f32, level: usize) {
    let label = ui.add(egui::Label::new(display(title, size)).wrap());
    ui.ctx().accesskit_node_builder(label.id, |node| {
        node.set_role(egui::accesskit::Role::Heading);
        node.clear_value();
        node.set_label(title);
        node.set_level(level);
    });
}

pub fn content_scroll_style() -> egui::style::ScrollStyle {
    egui::style::ScrollStyle {
        bar_width: 8.0,
        bar_inner_margin: 10.0,
        bar_outer_margin: 2.0,
        handle_min_length: 30.0,
        foreground_color: true,
        ..egui::style::ScrollStyle::solid()
    }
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

    motion::repaint_loading(ui.ctx());
    let phase = ui.input(|input| input.time.rem_euclid(1.3) as f32 / 1.3);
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
    fn theme_transition_preserves_the_start_color_and_reaches_both_palettes() {
        let ctx = egui::Context::default();
        apply(&ctx);
        let frame = |time| {
            let mut palette = Palette::at(false);
            let _ = ctx.run(
                egui::RawInput {
                    time: Some(time),
                    ..Default::default()
                },
                |ctx| palette = Palette::current(ctx),
            );
            palette
        };
        ctx.set_theme(egui::Theme::Light);
        let light = frame(0.0).surface;
        ctx.set_theme(egui::Theme::Dark);
        assert_eq!(frame(0.1).surface, light);
        let middle = frame(0.12);
        let dark = Palette::at(true).surface;
        assert!(light.r() > middle.surface.r() && middle.surface.r() > dark.r());
        assert_eq!(frame(0.8).surface, dark);
        ctx.set_theme(egui::Theme::Light);
        assert_eq!(frame(0.9).surface, dark);
        assert_eq!(frame(1.5).surface, light);
    }

    #[test]
    fn mouse_focus_stays_clear_and_keyboard_focus_uses_an_underline() {
        let ctx = egui::Context::default();
        apply(&ctx);
        let frame = |events| {
            let mut button = None;
            let output = ctx.run(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        button = Some(
                            ui.add(
                                pill("Close", Color32::TRANSPARENT, 24)
                                    .min_size(egui::Vec2::splat(48.0)),
                            ),
                        );
                    });
                },
            );
            let button = button.unwrap();
            let y = button.rect.bottom() - 6.0;
            let underlined = output.shapes.iter().any(|item| {
                matches!(&item.shape, egui::Shape::LineSegment { points, stroke }
                    if points.iter().all(|point| (point.y - y).abs() < 0.5)
                        && stroke.color == Palette::current(&ctx).primary)
            });
            assert!(!output.shapes.iter().any(|item| {
                matches!(&item.shape, egui::Shape::Rect(rect)
                    if rect.rect == button.rect && rect.stroke.color == Palette::current(&ctx).primary)
            }));
            (button, underlined)
        };
        let (button, _) = frame(vec![]);
        let pos = button.rect.center();
        let click = [true, false].map(|pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        assert!(!frame(click.to_vec()).1);
        ctx.memory_mut(|memory| memory.request_focus(button.id));
        let (focused, underlined) = frame(vec![egui::Event::PointerMoved(pos)]);
        assert!(focused.has_focus());
        assert!(!underlined);
        let (_, underlined) = frame(vec![egui::Event::Key {
            key: egui::Key::ArrowRight,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }]);
        assert!(underlined);
        assert!(!frame(click.to_vec()).1);
    }

    #[test]
    fn segmented_selection_slides_to_the_new_choice() {
        let ctx = egui::Context::default();
        apply(&ctx);
        let fill = Palette::current(&ctx).primary_container;
        let frame = |time, selected| {
            let output = ctx.run(
                egui::RawInput {
                    time: Some(time),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        segmented_pair(ui, 288.0, selected, ["First", "Second"]);
                    });
                },
            );
            output
                .shapes
                .iter()
                .find_map(|item| match &item.shape {
                    egui::Shape::Rect(rect) if rect.fill == fill => Some(rect.rect.left()),
                    _ => None,
                })
                .unwrap()
        };
        let left = frame(0.0, false);
        let start = frame(0.016, true);
        let middle = frame(0.08, true);
        let right = frame(0.8, true);
        assert!(right > left);
        assert_eq!(start, left);
        assert!(left < middle && middle < right);
    }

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
    }
}
