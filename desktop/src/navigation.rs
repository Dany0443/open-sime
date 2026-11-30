use eframe::egui::{
    self, Align, Align2, FontId, Key, KeyboardShortcut, Modifiers, Stroke, StrokeKind, vec2,
};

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
    fn shortcut(self) -> KeyboardShortcut {
        let key = match self {
            Self::Page(Section::Home) => Key::Num1,
            Self::Page(Section::Grades) => Key::Num2,
            Self::Page(Section::Timetable) => Key::Num3,
            Self::Page(Section::Attendance) => Key::Num4,
            Self::Page(Section::Homework) => Key::Num5,
            Self::Page(Section::Profile) => Key::Num6,
            Self::Settings => Key::Comma,
        };
        KeyboardShortcut::new(Modifiers::COMMAND, key)
    }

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

pub fn show(
    ctx: &egui::Context,
    section: &mut Section,
    settings: &mut Settings,
    interactive: bool,
) -> bool {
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
            if !interactive {
                ui.disable();
            }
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
    let can_navigate = ui.is_enabled()
        && !egui::Popup::is_any_open(ui.ctx())
        && ui.memory(|memory| memory.allows_interaction(ui.layer_id()));
    let shortcut = if can_navigate {
        ui.input_mut(|input| {
            if !input.focused {
                return None;
            }
            let (event, index) = input.events.iter().enumerate().find_map(|(event, input)| {
                let egui::Event::Key {
                    key,
                    modifiers,
                    pressed: true,
                    repeat: false,
                    ..
                } = input
                else {
                    return None;
                };
                items
                    .iter()
                    .position(|item| {
                        let shortcut = item.shortcut();
                        *key == shortcut.logical_key
                            && !(modifiers.ctrl && modifiers.mac_cmd)
                            && modifiers.matches_exact(shortcut.modifiers)
                    })
                    .map(|index| (event, index))
            })?;
            input.events.remove(event);
            Some(index)
        })
    } else {
        None
    };
    let focus = ui.memory(|memory| memory.focused());
    if let Some(index) = shortcut {
        focus_item(ui, id(items[index]));
    } else if can_navigate
        && let Some(index) = items.iter().position(|item| Some(id(*item)) == focus)
    {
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
            focus_item(ui, id(items[(index + offset) % items.len()]));
        }
    }
    ui.spacing_mut().item_spacing.y = STEP - HEIGHT;
    let width = ui.available_width();
    let buttons: Vec<_> = items
        .iter()
        .map(|&item| {
            let (_, rect) = ui.allocate_space(vec2(width, HEIGHT));
            ui.interact(rect, id(item), egui::Sense::click())
        })
        .collect();
    let mut selected_page = false;
    if let Some(index) = shortcut.or_else(|| buttons.iter().position(egui::Response::clicked)) {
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
    let locale = Locale::current(ui.ctx());
    for (index, (&item, response)) in items.iter().zip(&buttons).enumerate() {
        paint_button(ui, item, response, active == Some(index), locale, p);
    }
    selected_page
}

fn focus_item(ui: &egui::Ui, target: egui::Id) {
    ui.memory_mut(|memory| {
        memory.move_focus(egui::FocusDirection::None);
        memory.request_focus(target);
    });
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
    let shortcut = ui.ctx().format_shortcut(&item.shortcut());
    response.widget_info(|| {
        if matches!(item, Item::Settings) {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, response.enabled(), label)
        } else {
            egui::WidgetInfo::selected(egui::WidgetType::Button, response.enabled(), active, label)
        }
    });
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_keyboard_shortcut(shortcut.as_str());
    });
    response
        .clone()
        .on_hover_text(format!("{label} ({shortcut})"));
    let rect = response.rect;
    let paint = ui.painter().with_clip_rect(rect);
    let radius = motion::press_radius(ui.ctx(), response, 28.0, 16.0);
    let emphasis = motion::selection(
        ui.ctx(),
        response.id.with("selection"),
        active,
        motion::EFFECTS,
    )
    .clamp(0.0, 1.0);
    if emphasis > 0.0 {
        paint.rect_filled(
            rect.shrink2(vec2(8.0 * (1.0 - emphasis), 0.0)),
            radius,
            p.secondary_container.gamma_multiply(emphasis),
        );
    } else if response.hovered() {
        paint.rect_filled(rect, radius, p.text.gamma_multiply(0.08));
    }
    if appearance::focus_visible(response) {
        paint.rect_stroke(
            rect.shrink(1.0),
            radius,
            Stroke::new(2.0_f32, p.primary),
            StrokeKind::Inside,
        );
    }
    let color = p.muted.lerp_to_gamma(p.on_secondary_container, emphasis);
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
    fn desktop_selection_crossfades_only_within_the_old_and_new_rows() {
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
                    show(ctx, &mut section, &mut settings, true);
                },
            );
            let indicators: Vec<_> = output
                .shapes
                .iter()
                .filter_map(|item| match &item.shape {
                    egui::Shape::Rect(rect)
                        if rect.corner_radius == egui::CornerRadius::same(28)
                            && rect.rect.height() == 56.0
                            && rect.fill != egui::Color32::TRANSPARENT =>
                    {
                        Some(rect.rect)
                    }
                    _ => None,
                })
                .collect();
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
            (indicators, grades)
        };
        let (initial, grades) = frame(0.0, 960.0, Section::Home);
        let (start, _) = frame(0.1, 960.0, Section::Grades);
        let (moving, moving_grades) = frame(0.16, 960.0, Section::Grades);
        let (settled, _) = frame(0.6, 960.0, Section::Grades);
        assert_eq!(start, initial);
        assert_eq!(moving.len(), 2);
        assert_eq!(moving[0].top(), initial[0].top());
        assert_eq!(moving[1].top(), settled[0].top());
        assert!(moving[1].width() < settled[0].width());
        assert_eq!(moving_grades, grades);
        assert_eq!(f64::from(settled[0].top()), grades.y0);
        let (wide, wide_grades) = frame(0.7, 1400.0, Section::Grades);
        assert_eq!(wide_grades.y0, grades.y0);
        assert!(wide[0].width() > settled[0].width());
    }

    #[test]
    fn shortcuts_select_pages_and_do_not_navigate_behind_settings() {
        use egui::{Modifiers, accesskit::Role};

        let ctx = egui::Context::default();
        ctx.set_os(egui::os::OperatingSystem::Nix);
        appearance::apply(&ctx);
        ctx.enable_accesskit();
        let mut section = Section::Home;
        let mut settings = Settings::in_memory(&ctx);
        Locale::En.apply(&ctx);
        let mut frame = |time, events| {
            let mut activated = false;
            let output = ctx.run(
                egui::RawInput {
                    time: Some(time),
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1100.0, 680.0))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    activated = show(ctx, &mut section, &mut settings, true);
                    settings.show(ctx, None, false);
                },
            );
            (
                section,
                activated,
                output.platform_output.accesskit_update.unwrap(),
            )
        };
        let press = |key, modifiers, repeat| {
            let event = |pressed| egui::Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            };
            if repeat {
                vec![event(true)]
            } else {
                vec![event(false), event(true)]
            }
        };
        let command = Modifiers::COMMAND | Modifiers::CTRL;
        frame(0.0, vec![]);
        let (page, activated, tree) = frame(0.1, press(Key::Num2, command, false));
        assert!(page == Section::Grades && activated);
        let (grades, node) = tree
            .nodes
            .iter()
            .find(|(_, node)| node.role() == Role::Button && node.label() == Some("Grades"))
            .unwrap();
        assert_eq!(tree.focus, *grades);
        assert!(
            node.keyboard_shortcut()
                .is_some_and(|value| value.ends_with('2'))
        );

        for (time, modifiers, repeat) in [
            (0.2, command | Modifiers::SHIFT, false),
            (0.3, command | Modifiers::ALT, false),
            (0.4, command, true),
        ] {
            let (page, activated, _) = frame(time, press(Key::Num1, modifiers, repeat));
            assert!(page == Section::Grades && !activated);
        }
        let (page, activated, _) = frame(0.5, press(Key::Num6, command, false));
        assert!(page == Section::Profile && activated);

        let popup = egui::Id::new("keyboard-test-popup");
        egui::Popup::open_id(&ctx, popup);
        let (page, activated, _) = frame(0.55, press(Key::Num1, command, false));
        assert!(page == Section::Profile && !activated);
        egui::Popup::close_id(&ctx, popup);

        let (_, _, open) = frame(0.6, press(Key::Comma, command, false));
        let settings_button = open
            .nodes
            .iter()
            .find(|(_, node)| node.role() == Role::Button && node.label() == Some("Settings"))
            .unwrap()
            .0;
        frame(0.9, vec![]);
        let (page, activated, tree) = frame(1.0, press(Key::Num1, command, false));
        assert!(page == Section::Profile && !activated);
        assert!(
            tree.nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Close"))
        );
        frame(1.1, press(Key::Escape, Modifiers::NONE, false));
        frame(1.5, vec![]);
        frame(1.65, vec![]);
        assert_eq!(frame(1.8, vec![]).2.focus, settings_button);

        ctx.set_os(egui::os::OperatingSystem::Mac);
        let (page, activated, _) = frame(1.9, press(Key::Num1, Modifiers::CTRL, false));
        assert!(page == Section::Profile && !activated);
        let mac_command = Modifiers::COMMAND | Modifiers::MAC_CMD;
        let (page, activated, _) =
            frame(2.0, press(Key::Num1, mac_command | Modifiers::CTRL, false));
        assert!(page == Section::Profile && !activated);
        let (page, activated, _) = frame(2.1, press(Key::Num1, mac_command, false));
        assert!(page == Section::Home && activated);
    }

    #[test]
    fn arrow_focus_wraps_without_activating_until_enter() {
        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        let p = Palette::at(false);
        let mut settings = Settings::in_memory(&ctx);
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
