use eframe::egui::{self, Align, Align2, Color32, FontId, Key, Rect, Stroke, StrokeKind, vec2};

use crate::{
    Section,
    appearance::{self, Palette},
    locale::{Locale, Message},
    settings::Settings,
};

#[derive(Clone, Copy, PartialEq)]
enum Layout {
    Bottom,
    Rail,
    Drawer,
}

impl Layout {
    fn for_width(width: f32) -> Self {
        if width < 600.0 {
            Self::Bottom
        } else if width < 840.0 {
            Self::Rail
        } else {
            Self::Drawer
        }
    }
}

#[derive(Clone, Copy, Hash)]
enum Item {
    Page(Section),
    Settings,
}

const PRIMARY: [Item; 5] = [
    Item::Page(Section::Home),
    Item::Page(Section::Grades),
    Item::Page(Section::Timetable),
    Item::Page(Section::Attendance),
    Item::Page(Section::Homework),
];
const PINNED: [Item; 2] = [Item::Page(Section::Profile), Item::Settings];

impl Item {
    fn label(self, locale: Locale, simple: bool) -> &'static str {
        match self {
            Self::Page(Section::Profile) if !simple => locale.text(Message::TabProfileShort),
            Self::Page(section) => section.title(locale, simple),
            Self::Settings => locale.text(Message::SettingsTitle),
        }
    }

    fn icon_index(self) -> u8 {
        match self {
            Self::Page(Section::Home) => 0,
            Self::Page(Section::Grades) => 1,
            Self::Page(Section::Timetable) => 2,
            Self::Page(Section::Attendance) => 3,
            Self::Page(Section::Homework) => 4,
            Self::Page(Section::Profile) => 5,
            Self::Settings => 6,
        }
    }
}

pub fn show(ctx: &egui::Context, section: &mut Section, settings: &mut Settings) {
    let p = Palette::current(ctx);
    let layout = Layout::for_width(ctx.content_rect().width());
    if layout == Layout::Bottom {
        egui::TopBottomPanel::bottom("primary-navigation")
            .exact_height(71.0)
            .frame(
                egui::Frame::new()
                    .fill(p.container)
                    .inner_margin(egui::Margin {
                        left: 6,
                        right: 6,
                        top: 11,
                        bottom: 12,
                    }),
            )
            .show(ctx, |ui| {
                let divider = ui.max_rect().left_top() - vec2(6.0, 11.0);
                ui.painter().hline(
                    divider.x..=ui.max_rect().right() + 6.0,
                    divider.y,
                    Stroke::new(1.0_f32, p.divider.gamma_multiply(0.5)),
                );
                group(ui, &PRIMARY, layout, p, section, settings);
            });
        return;
    }

    let wide = layout == Layout::Drawer;
    let (width, inset, top, gap) = if wide {
        (280.0, 12, 20, 8.0)
    } else {
        (80.0, 8, 16, 10.0)
    };
    egui::SidePanel::left("primary-navigation")
        .exact_width(width)
        .resizable(false)
        .frame(
            egui::Frame::new()
                .fill(p.surface)
                .inner_margin(egui::Margin::symmetric(inset, top)),
        )
        .show(ctx, |ui| {
            let bounds = ui.max_rect();
            ui.painter().vline(
                bounds.right() + f32::from(inset) - 0.5,
                bounds.top() - f32::from(top)..=bounds.bottom() + f32::from(top),
                Stroke::new(1.0_f32, p.divider),
            );
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                ui.add_space(if wide { 12.0 } else { 14.0 });
                appearance::brand_icon(ui, if wide { 40.0 } else { 36.0 });
                if wide {
                    ui.label(appearance::display("Open SIME", 22.0));
                }
            });
            ui.add_space(if wide { 16.0 } else { 32.0 });
            if wide {
                ui.painter().hline(
                    ui.max_rect().x_range(),
                    ui.cursor().top(),
                    Stroke::new(1.0_f32, p.divider),
                );
                ui.add_space(9.0);
            }
            group(ui, &PRIMARY, layout, p, section, settings);
            ui.with_layout(egui::Layout::bottom_up(Align::Min), |ui| {
                ui.allocate_ui_with_layout(
                    vec2(ui.available_width(), 125.0 + gap),
                    egui::Layout::top_down(Align::Min),
                    |ui| {
                        ui.painter().hline(
                            ui.max_rect().x_range(),
                            ui.cursor().top(),
                            Stroke::new(1.0_f32, p.divider),
                        );
                        ui.add_space(13.0);
                        group(ui, &PINNED, layout, p, section, settings);
                    },
                );
            });
        });
}

fn group(
    ui: &mut egui::Ui,
    items: &[Item],
    layout: Layout,
    p: Palette,
    section: &mut Section,
    settings: &mut Settings,
) {
    let horizontal = layout == Layout::Bottom;
    let group_id = ui.id();
    let id = |item| group_id.with(item);
    let (previous, next) = if horizontal {
        (Key::ArrowLeft, Key::ArrowRight)
    } else {
        (Key::ArrowUp, Key::ArrowDown)
    };
    let focus = ui.memory(|memory| memory.focused());
    if let Some(index) = items.iter().position(|item| Some(id(*item)) == focus) {
        let offset = ui.input_mut(|input| {
            if input.consume_key(egui::Modifiers::NONE, previous) {
                Some(items.len() - 1)
            } else if input.consume_key(egui::Modifiers::NONE, next) {
                Some(1)
            } else {
                None
            }
        });
        if let Some(offset) = offset {
            let target = id(items[(index + offset) % items.len()]);
            ui.memory_mut(|memory| {
                memory.move_focus(egui::FocusDirection::None);
                memory.request_focus(target);
            });
        }
    }
    let mut draw = |ui: &mut egui::Ui| {
        let gap = match layout {
            Layout::Bottom => 2.0,
            Layout::Rail => 10.0,
            Layout::Drawer => 8.0,
        };
        let width = if horizontal {
            ui.spacing_mut().item_spacing.x = gap;
            (ui.available_width() - gap * (items.len() - 1) as f32) / items.len() as f32
        } else {
            ui.spacing_mut().item_spacing.y = gap;
            ui.available_width()
        };
        for &item in items {
            let response = button(ui, item, id(item), layout, p, width, *section);
            if response.clicked() {
                match item {
                    Item::Page(page) => *section = page,
                    Item::Settings => settings.open(response.id),
                }
            }
        }
    };
    if horizontal {
        ui.horizontal(draw);
    } else {
        draw(ui);
    }
}

fn button(
    ui: &mut egui::Ui,
    item: Item,
    id: egui::Id,
    layout: Layout,
    p: Palette,
    width: f32,
    section: Section,
) -> egui::Response {
    let wide = layout == Layout::Drawer;
    let active = matches!(item, Item::Page(page) if page == section);
    let locale = Locale::current(ui.ctx());
    let options = appearance::options(ui.ctx());
    let full_label = item.label(locale, options.simple);
    let label = match (layout, locale, item, options.simple) {
        (Layout::Bottom | Layout::Rail, Locale::Ru, Item::Page(Section::Grades), false) => {
            locale.text(Message::TabGradesCompact)
        }
        (Layout::Bottom | Layout::Rail, Locale::Ru, Item::Page(Section::Homework), false) => {
            locale.text(Message::TabHomeworkCompact)
        }
        _ => full_label,
    };
    let height = if layout == Layout::Bottom { 48.0 } else { 56.0 };
    let (_, rect) = ui.allocate_space(vec2(width, height));
    let response = ui.interact(rect, id, egui::Sense::click());
    response.widget_info(|| {
        if matches!(item, Item::Settings) {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, full_label)
        } else {
            egui::WidgetInfo::selected(egui::WidgetType::Button, true, active, full_label)
        }
    });
    let paint = ui.painter().with_clip_rect(rect);
    let pressed = response.is_pointer_button_down_on();
    let radius = if wide && !pressed {
        28
    } else if pressed && !wide {
        4
    } else {
        16
    };
    if wide && active {
        paint.rect_filled(rect, radius, p.secondary_container);
    } else if layout != Layout::Bottom && response.hovered() {
        paint.rect_filled(rect, radius, p.highest);
    }
    if response.has_focus() {
        paint.rect_stroke(
            rect.shrink(1.0),
            radius,
            Stroke::new(2.0_f32, p.primary),
            StrokeKind::Inside,
        );
    }
    let (center, label_rect) = if wide {
        let center = rect.left_center() + vec2(28.0, 0.0);
        (
            center,
            rect.shrink2(vec2(16.0, 0.0)).with_min_x(rect.left() + 56.0),
        )
    } else {
        let center =
            rect.center_top() + vec2(0.0, if layout == Layout::Bottom { 16.0 } else { 20.0 });
        let animate = |key, seconds, easing| {
            ui.ctx().animate_bool_with_time_and_easing(
                response.id.with(key),
                active,
                if options.reduce_motion { 0.0 } else { seconds },
                easing,
            )
        };
        let pill_width = if layout == Layout::Rail {
            56.0
        } else {
            egui::lerp(
                36.0..=64.0,
                animate("width", 0.36, |value| crate::cubic_ease(value, 0.16, 0.3)),
            )
        };
        let highlight = animate("highlight", 0.28, |value| {
            crate::cubic_ease(value, 0.22, 0.36)
        });
        if layout == Layout::Bottom && response.hovered() && !active {
            paint.rect_filled(
                Rect::from_center_size(center, vec2(pill_width.min(width), 32.0)),
                if pressed { 4 } else { 16 },
                p.text.gamma_multiply(0.08),
            );
        }
        if highlight > 0.0 {
            paint.rect_filled(
                Rect::from_center_size(center, vec2(pill_width.min(width), 32.0)),
                if pressed { 4 } else { 16 },
                p.secondary_container.gamma_multiply(highlight),
            );
        }
        (
            center,
            rect.shrink2(vec2(2.0, 0.0)).with_min_y(center.y + 17.0),
        )
    };
    let color = if active {
        p.on_secondary_container
    } else {
        p.muted
    };
    icon(ui.ctx(), &paint, item, center, color);
    let font_size = match layout {
        Layout::Drawer => 14.0,
        Layout::Rail => 11.0,
        Layout::Bottom => 12.0,
    };
    let mut job = egui::text::LayoutJob::simple_singleline(
        label.to_owned(),
        if active && !wide {
            FontId::new(font_size, egui::FontFamily::Name("display".into()))
        } else {
            FontId::proportional(font_size)
        },
        if active && !wide { p.text } else { color },
    );
    job.wrap.max_width = label_rect.width();
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = paint.layout_job(job);
    let anchor = if wide {
        Align2::LEFT_CENTER
    } else {
        Align2::CENTER_CENTER
    };
    paint.galley(
        anchor
            .anchor_size(anchor.pos_in_rect(&label_rect), galley.size())
            .min,
        galley,
        color,
    );
    response
}

fn icon(
    ctx: &egui::Context,
    paint: &egui::Painter,
    item: Item,
    center: egui::Pos2,
    color: Color32,
) {
    // White alpha masks of the seven original Material paths in web/public/app.js.
    let key = egui::Id::new("navigation-icons");
    let cached = ctx.data_mut(|data| data.get_temp::<egui::TextureHandle>(key));
    let atlas = cached.unwrap_or_else(|| {
        let png = eframe::icon_data::from_png_bytes(include_bytes!("navigation-icons.png"))
            .expect("embedded navigation icon atlas");
        let image = egui::ColorImage::from_rgba_unmultiplied(
            [png.width as usize, png.height as usize],
            &png.rgba,
        );
        let atlas = ctx.load_texture("navigation-icons", image, egui::TextureOptions::LINEAR);
        ctx.data_mut(|data| data.insert_temp(key, atlas.clone()));
        atlas
    });
    let index = f32::from(item.icon_index());
    let uv = Rect::from_min_max(
        egui::pos2(index / 7.0, 0.0),
        egui::pos2((index + 1.0) / 7.0, 1.0),
    );
    paint.image(
        atlas.id(),
        Rect::from_center_size(center, vec2(24.0, 24.0)),
        uv,
        color,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrow_focus_wraps_without_activating_until_enter() {
        for (layout, arrow) in [
            (Layout::Bottom, Key::ArrowLeft),
            (Layout::Rail, Key::ArrowUp),
        ] {
            let ctx = egui::Context::default();
            appearance::apply(&ctx);
            let p = Palette::at(false);
            let mut settings = Settings::load(&ctx);
            let mut section = Section::Home;
            let key = |key| egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            };
            let mut frame = |events| {
                let mut ids = [egui::Id::NULL; 2];
                let _ = ctx.run(
                    egui::RawInput {
                        events,
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            ids = [ui.id().with(PRIMARY[0]), ui.id().with(PRIMARY[4])];
                            group(ui, &PRIMARY, layout, p, &mut section, &mut settings);
                        });
                    },
                );
                (ids, section)
            };
            let ([first, last], _) = frame(Vec::new());
            ctx.memory_mut(|memory| memory.request_focus(first));
            let (_, active) = frame(vec![key(arrow)]);
            assert!(active == Section::Home);
            assert_eq!(ctx.memory(|memory| memory.focused()), Some(last));
            let (_, active) = frame(vec![key(Key::Enter)]);
            assert!(active == Section::Homework);
        }
    }
}
