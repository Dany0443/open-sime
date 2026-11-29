use eframe::egui::{self, Align, Align2, FontId, Key, Stroke, StrokeKind, vec2};

use crate::{
    Section,
    appearance::{self, Palette},
    icons::Icon,
    locale::{Locale, Message},
    motion,
    settings::Settings,
};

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
    fn label(self, locale: Locale) -> &'static str {
        match self {
            Self::Page(Section::Profile) => locale.text(Message::TabProfileShort),
            Self::Page(section) => section.title(locale),
            Self::Settings => locale.text(Message::SettingsTitle),
        }
    }

    fn icon(self) -> Icon {
        match self {
            Self::Page(Section::Home) => Icon::Home,
            Self::Page(Section::Grades) => Icon::Grades,
            Self::Page(Section::Timetable) => Icon::Timetable,
            Self::Page(Section::Attendance) => Icon::Attendance,
            Self::Page(Section::Homework) => Icon::Homework,
            Self::Page(Section::Profile) => Icon::Person,
            Self::Settings => Icon::Settings,
        }
    }
}

pub fn show(ctx: &egui::Context, section: &mut Section, settings: &mut Settings) -> bool {
    let p = Palette::current(ctx);
    let width = (ctx.content_rect().width() * 0.23).clamp(216.0, 280.0);
    let (inset, top) = (12, 20);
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
                ui.add_space(12.0);
                appearance::brand_icon(ui, 40.0);
                ui.label(appearance::display("Open SIME", 22.0));
            });
            ui.add_space(16.0);
            {
                ui.painter().hline(
                    ui.max_rect().x_range(),
                    ui.cursor().top(),
                    Stroke::new(1.0_f32, p.divider),
                );
                ui.add_space(9.0);
            }
            let primary = group(ui, &PRIMARY, p, section, settings);
            let pinned = ui
                .with_layout(egui::Layout::bottom_up(Align::Min), |ui| {
                    ui.allocate_ui_with_layout(
                        vec2(ui.available_width(), 133.0),
                        egui::Layout::top_down(Align::Min),
                        |ui| {
                            ui.painter().hline(
                                ui.max_rect().x_range(),
                                ui.cursor().top(),
                                Stroke::new(1.0_f32, p.divider),
                            );
                            ui.add_space(13.0);
                            group(ui, &PINNED, p, section, settings)
                        },
                    )
                    .inner
                })
                .inner;
            primary || pinned
        })
        .inner
}

fn group(
    ui: &mut egui::Ui,
    items: &[Item],
    p: Palette,
    section: &mut Section,
    settings: &mut Settings,
) -> bool {
    const STEP: f32 = 64.0;
    const HEIGHT: f32 = 56.0;
    let group_id = ui.id();
    let id = |item| group_id.with(item);
    let focus = ui.memory(|memory| memory.focused());
    if let Some(index) = items.iter().position(|item| Some(id(*item)) == focus) {
        let offset = ui.input_mut(|input| {
            if input.consume_key(egui::Modifiers::NONE, Key::ArrowUp) {
                Some(items.len() - 1)
            } else if input.consume_key(egui::Modifiers::NONE, Key::ArrowDown) {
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
    ui.spacing_mut().item_spacing.y = STEP - HEIGHT;
    let indicator = ui.painter().add(egui::Shape::Noop);
    let width = ui.available_width();
    let buttons: Vec<_> = items
        .iter()
        .map(|&item| {
            let (_, rect) = ui.allocate_space(vec2(width, HEIGHT));
            ui.interact(rect, id(item), egui::Sense::click())
        })
        .collect();
    let mut selected_page = false;
    if let Some(index) = buttons.iter().position(egui::Response::clicked) {
        match items[index] {
            Item::Page(page) => {
                *section = page;
                selected_page = true;
            }
            Item::Settings => settings.open(buttons[index].id),
        }
    }
    let active = items
        .iter()
        .position(|item| matches!(item, Item::Page(page) if *page == *section));
    let position = motion::position(
        ui.ctx(),
        group_id.with("indicator-position"),
        active.map(|index| index as f32),
        motion::SPATIAL,
    )
    .clamp(0.0, (items.len() - 1) as f32);
    let opacity = motion::selection(
        ui.ctx(),
        group_id.with("indicator-opacity"),
        active.is_some(),
        motion::EFFECTS,
    )
    .clamp(0.0, 1.0);
    if opacity > 0.0 {
        let radius = active.map_or(28, |index| {
            motion::press_radius(ui.ctx(), &buttons[index], 28.0, 16.0)
        });
        ui.painter().set(
            indicator,
            egui::epaint::RectShape::filled(
                buttons[0].rect.translate(vec2(0.0, STEP * position)),
                radius,
                p.secondary_container.gamma_multiply(opacity),
            ),
        );
    }
    let locale = Locale::current(ui.ctx());
    for (index, (&item, response)) in items.iter().zip(&buttons).enumerate() {
        paint_button(ui, item, response, active == Some(index), locale, p);
    }
    selected_page
}

fn paint_button(
    ui: &egui::Ui,
    item: Item,
    response: &egui::Response,
    active: bool,
    locale: Locale,
    p: Palette,
) {
    let label = item.label(locale);
    response.widget_info(|| {
        if matches!(item, Item::Settings) {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label)
        } else {
            egui::WidgetInfo::selected(egui::WidgetType::Button, true, active, label)
        }
    });
    let rect = response.rect;
    let paint = ui.painter().with_clip_rect(rect);
    let radius = motion::press_radius(ui.ctx(), response, 28.0, 16.0);
    if !active && response.hovered() {
        paint.rect_filled(rect, radius, p.text.gamma_multiply(0.08));
    }
    if response.has_focus() {
        paint.rect_stroke(
            rect.shrink(1.0),
            radius,
            Stroke::new(2.0_f32, p.primary),
            StrokeKind::Inside,
        );
    }
    let emphasis = motion::selection(
        ui.ctx(),
        response.id.with("label-emphasis"),
        active,
        motion::EFFECTS,
    );
    let color = p
        .muted
        .lerp_to_gamma(p.on_secondary_container, emphasis.clamp(0.0, 1.0));
    item.icon()
        .paint(&paint, rect.left_center() + vec2(28.0, 0.0), color);
    paint.text(
        rect.left_center() + vec2(56.0, 0.0),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(14.0),
        color,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Rect;

    #[test]
    fn desktop_indicator_slides_between_sections_without_moving_buttons() {
        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        ctx.enable_accesskit();
        let mut settings = Settings::in_memory(&ctx);
        let mut frame = |time, width, mut section| {
            let output = ctx.run(
                egui::RawInput {
                    time: Some(time),
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 620.0))),
                    ..Default::default()
                },
                |ctx| {
                    show(ctx, &mut section, &mut settings);
                },
            );
            let indicator = output
                .shapes
                .iter()
                .find_map(|item| match &item.shape {
                    egui::Shape::Rect(rect)
                        if rect.fill == Palette::current(&ctx).secondary_container =>
                    {
                        Some(rect.rect)
                    }
                    _ => None,
                })
                .unwrap();
            let grades = output
                .platform_output
                .accesskit_update
                .unwrap()
                .nodes
                .into_iter()
                .find_map(|(_, node)| {
                    (node.role() == egui::accesskit::Role::Button
                        && node.label() == Some(Locale::Ro.text(Message::TabMarks)))
                    .then(|| node.bounds().unwrap())
                })
                .unwrap();
            (indicator, grades)
        };
        let (initial, grades) = frame(0.0, 960.0, Section::Home);
        let (start, _) = frame(0.1, 960.0, Section::Grades);
        let (moving, moving_grades) = frame(0.18, 960.0, Section::Grades);
        let (settled, _) = frame(0.6, 960.0, Section::Grades);
        assert_eq!(start, initial);
        assert!(initial.top() < moving.top() && moving.top() < settled.top());
        assert_eq!(moving_grades, grades);
        assert_eq!(f64::from(settled.top()), grades.y0);
        let (wide, wide_grades) = frame(0.7, 1400.0, Section::Grades);
        assert_eq!(wide_grades.y0, grades.y0);
        assert!(wide.width() > settled.width());
    }

    #[test]
    fn arrow_focus_wraps_without_activating_until_enter() {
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
            let mut activated = false;
            let _ = ctx.run(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        ids = [ui.id().with(PRIMARY[0]), ui.id().with(PRIMARY[4])];
                        activated = group(ui, &PRIMARY, p, &mut section, &mut settings);
                    });
                },
            );
            (ids, section, activated)
        };
        let ([first, last], _, _) = frame(Vec::new());
        ctx.memory_mut(|memory| memory.request_focus(first));
        let (_, active, activated) = frame(vec![key(Key::ArrowUp)]);
        assert!(active == Section::Home);
        assert!(!activated);
        assert_eq!(ctx.memory(|memory| memory.focused()), Some(last));
        let (_, active, activated) = frame(vec![key(Key::Enter)]);
        assert!(active == Section::Homework);
        assert!(activated);
        let (_, active, reselected) = frame(vec![key(Key::Space)]);
        assert!(active == Section::Homework);
        assert!(reselected);
    }
}
