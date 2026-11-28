use eframe::egui::{self, Align, Align2, Color32, Rect, Response, Sense, Stroke, StrokeKind, vec2};

use crate::{
    appearance::{self, Palette},
    icons::Icon,
    locale::{Locale, Message},
    motion,
    settings::Settings,
};

#[derive(Clone, Copy)]
pub enum AccountAction {
    Profile,
    Logout,
}

pub fn sync_progress(ui: &mut egui::Ui, running: bool) {
    let id = ui.make_persistent_id("sync-progress-start");
    if !running {
        ui.ctx().data_mut(|data| data.remove::<f64>(id));
        return;
    }

    let palette = Palette::current(ui.ctx());
    let track = Rect::from_min_size(
        ui.available_rect_before_wrap().min,
        vec2(ui.available_width(), 3.0),
    );
    let response = ui.interact(track, id.with("indicator"), Sense::hover());
    let label = Locale::current(ui.ctx()).text(Message::SyncSyncing);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, label));
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_role(egui::accesskit::Role::ProgressIndicator);
    });
    let painter = ui.painter().with_clip_rect(track);
    painter.rect_filled(track, 0, palette.highest);
    if appearance::options(ui.ctx()).reduce_motion {
        painter.rect_filled(track, 0, palette.primary.gamma_multiply(0.40));
        return;
    }

    let now = ui.input(|input| input.time);
    let started = ui
        .ctx()
        .data_mut(|data| *data.get_temp_mut_or_insert_with(id, || now));
    let phase = ((now - started) / 1.4).rem_euclid(1.0) as f32;
    let fraction = 0.2 + 0.3 * (1.0 - (2.0 * phase - 1.0).abs());
    let start_x = track.left() + (2.0 * phase - 1.0) * track.width();
    let band = Rect::from_min_size(
        egui::pos2(start_x, track.top()),
        vec2(fraction * track.width(), 3.0),
    );
    painter.rect_filled(band, 1, palette.primary);
    motion::repaint_loading(ui.ctx());
}

pub fn show(
    ui: &mut egui::Ui,
    title: &str,
    subtitle: Option<&str>,
    avatar: &str,
    offline: bool,
    settings: &mut Settings,
) -> Option<AccountAction> {
    let p = Palette::current(ui.ctx());
    let locale = Locale::current(ui.ctx());
    let body_width = ui.available_width() - (3.0 * 48.0 + 2.0 * 8.0 + 16.0);
    ui.add_space(4.0);
    let action = ui
        .horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 2.0);
            ui.allocate_ui_with_layout(
                vec2(body_width, 0.0),
                egui::Layout::top_down(Align::Min),
                |ui| {
                    ui.set_width(body_width);
                    ui.spacing_mut().interact_size.y = 30.0;
                    ui.horizontal_wrapped(|ui| {
                        ui.add(egui::Label::new(appearance::display(title, 26.0)).wrap());
                        if offline {
                            offline_badge(ui, locale, p);
                        }
                    });
                    if let Some(subtitle) = subtitle {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(subtitle).size(14.0).color(p.muted),
                            )
                            .truncate(),
                        );
                    }
                },
            );
            // The title and the action group have 16 points between them.
            ui.add_space(8.0);

            let dark = ui.ctx().theme() == egui::Theme::Dark;
            let (icon, message) = if dark {
                (Icon::Light, Message::ThemeToLight)
            } else {
                (Icon::Dark, Message::ThemeToDark)
            };
            if icon_button(ui, icon, locale.text(message)).clicked() {
                settings.toggle_theme(ui.ctx());
            }
            let settings_button =
                icon_button(ui, Icon::Settings, locale.text(Message::SettingsTitle));
            if settings_button.clicked() {
                settings.open(settings_button.id);
            }
            account(ui, avatar, locale, p)
        })
        .inner;
    ui.add_space(4.0);
    action
}

fn offline_badge(ui: &mut egui::Ui, locale: Locale, p: Palette) {
    let text = locale.text(Message::OfflineBadge);
    let galley = ui.painter().layout_no_wrap(
        text.to_uppercase(),
        egui::FontId::new(12.0, egui::FontFamily::Name("display".into())),
        p.on_error_container,
    );
    let (rect, response) = ui.allocate_exact_size(galley.size() + vec2(16.0, 4.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 12, p.error_container);
    painter.galley(
        rect.center() - galley.size() / 2.0,
        galley,
        p.on_error_container,
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, text));
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_role(egui::accesskit::Role::Status)
    });
}

pub fn icon_button(ui: &mut egui::Ui, icon: Icon, label: &str) -> Response {
    let p = Palette::current(ui.ctx());
    let response = control(ui, label, false, p);
    icon.paint(ui.painter(), response.rect.center(), p.muted);
    response
}

fn control(ui: &mut egui::Ui, label: &str, tonal: bool, p: Palette) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(48.0, 48.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    let fill = if tonal {
        p.secondary_container
    } else {
        Color32::TRANSPARENT
    };
    let reduced = appearance::options(ui.ctx()).reduce_motion;
    let hover = motion::selection(
        ui.ctx(),
        response.id.with("hover"),
        response.hovered(),
        motion::EFFECTS,
        reduced,
    );
    let radius = motion::press_radius(ui.ctx(), &response, 24.0, 8.0, reduced);
    let border = if response.has_focus() {
        Stroke::new(2.0_f32, p.primary)
    } else {
        p.control_border()
    };
    let painter = ui.painter();
    painter.rect(
        rect,
        radius,
        fill.lerp_to_gamma(p.highest, hover.clamp(0.0, 1.0)),
        border,
        StrokeKind::Inside,
    );
    response.on_hover_text(label)
}

fn account(ui: &mut egui::Ui, avatar: &str, locale: Locale, p: Palette) -> Option<AccountAction> {
    let button = control(ui, locale.text(Message::AccountMenuAria), true, p);
    let label = ui.painter().layout_no_wrap(
        avatar
            .chars()
            .take(1)
            .flat_map(char::to_uppercase)
            .collect(),
        egui::FontId::new(16.0, egui::FontFamily::Name("display".into())),
        p.on_secondary_container,
    );
    ui.painter().galley(
        button.rect.center() - label.size() / 2.0,
        label,
        p.on_secondary_container,
    );
    let popup_id = egui::Popup::default_response_id(&button);
    let opened = egui::Popup::is_id_open(ui.ctx(), popup_id);
    let opening = button.clicked() && !opened;
    let motion_id = popup_id.with("entrance");
    if opening {
        let now = ui.input(|input| input.time);
        ui.ctx()
            .data_mut(|data| data.insert_temp(motion_id, motion::Spring::new(now, false)));
    }
    let gap = if opening || opened {
        6.0 * motion::selection(
            ui.ctx(),
            motion_id,
            true,
            motion::FAST_SPATIAL,
            appearance::options(ui.ctx()).reduce_motion,
        )
        .clamp(0.0, 1.0)
    } else {
        6.0
    };
    let result = egui::Popup::menu(&button)
        .align(egui::RectAlign::BOTTOM_END)
        .gap(gap)
        .width(220.0)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .frame(
            egui::Frame::new()
                .fill(p.high)
                .stroke(Stroke::new(p.control_border().width.max(1.0), p.divider))
                .corner_radius(16)
                .shadow(egui::epaint::Shadow {
                    offset: [0, 4],
                    blur: 20,
                    spread: 0,
                    color: Color32::from_black_alpha(41),
                })
                .inner_margin(egui::Margin::symmetric(0, 8)),
        )
        .show(|ui| {
            ui.ctx().accesskit_node_builder(ui.unique_id(), |node| {
                node.set_role(egui::accesskit::Role::Menu);
                node.set_label(locale.text(Message::AccountMenuAria));
            });
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.set_min_width(220.0);
            let profile = menu_item(ui, locale.text(Message::TabProfile), Icon::Person, p);
            if opening {
                profile.request_focus();
            }
            ui.add_space(6.0);
            ui.painter().hline(
                ui.max_rect().x_range(),
                ui.cursor().top(),
                Stroke::new(1.0_f32, p.divider),
            );
            ui.add_space(7.0);
            let logout = menu_item(ui, locale.text(Message::Logout), Icon::Logout, p);
            account_menu_focus(ui, [&profile, &logout]);
            if profile.clicked() {
                ui.close();
                Some(AccountAction::Profile)
            } else if logout.clicked() {
                ui.close();
                Some(AccountAction::Logout)
            } else {
                None
            }
        });
    let opened = egui::Popup::is_id_open(ui.ctx(), popup_id);
    ui.ctx().accesskit_node_builder(button.id, |node| {
        node.set_has_popup(egui::accesskit::HasPopup::Menu);
        node.set_expanded(opened);
    });
    let dismissed_with_escape = result
        .as_ref()
        .is_some_and(|popup| popup.response.should_close())
        && ui.input(|input| input.key_pressed(egui::Key::Escape));
    let action = result.and_then(|popup| popup.inner);
    if dismissed_with_escape || matches!(action, Some(AccountAction::Profile)) {
        button.request_focus();
    }
    action
}

fn account_menu_focus(ui: &egui::Ui, [first, last]: [&Response; 2]) {
    use egui::{Key, Modifiers};

    let first_focused = first.has_focus();
    if !first_focused && !last.has_focus() {
        return;
    }
    let target = ui.input_mut(|input| {
        if input.consume_key(Modifiers::NONE, Key::Home) {
            Some(first)
        } else if input.consume_key(Modifiers::NONE, Key::End) {
            Some(last)
        } else if input.consume_key(Modifiers::NONE, Key::ArrowUp)
            || input.consume_key(Modifiers::NONE, Key::ArrowDown)
        {
            Some(if first_focused { last } else { first })
        } else {
            None
        }
    });
    if let Some(target) = target {
        ui.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
        target.request_focus();
        ui.ctx().request_repaint();
    }
}

fn menu_item(ui: &mut egui::Ui, label: &str, icon: Icon, p: Palette) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_role(egui::accesskit::Role::MenuItem)
    });
    let painter = ui.painter().with_clip_rect(rect);
    let highlight = motion::selection(
        ui.ctx(),
        response.id.with("highlight"),
        response.hovered() || response.has_focus(),
        motion::EFFECTS,
        appearance::options(ui.ctx()).reduce_motion,
    )
    .clamp(0.0, 1.0);
    painter.rect(
        rect.shrink2(vec2(8.0, 1.0)),
        12,
        p.high.lerp_to_gamma(p.highest, highlight),
        if response.has_focus() {
            Stroke::new(2.0_f32, p.primary)
        } else {
            Stroke::NONE
        },
        StrokeKind::Inside,
    );
    icon.paint(&painter, rect.left_center() + vec2(28.0, 0.0), p.text);
    painter.text(
        rect.left_center() + vec2(52.0, 0.0),
        Align2::LEFT_CENTER,
        label,
        egui::FontId::new(14.0, egui::FontFamily::Name("display".into())),
        p.text,
    );
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn account_menu_wraps_arrow_focus_and_returns_it_on_dismissal() {
        use egui::{Event, Key, Modifiers, accesskit::Role};

        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        Locale::En.apply(&ctx);
        ctx.enable_accesskit();
        let frame = |key: Option<Key>| {
            let events = key
                .map(|key| Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                })
                .into_iter()
                .collect();
            let mut action = None;
            let output = ctx.run(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        action = account(ui, "A", Locale::En, Palette::current(ctx));
                        ui.button("Outside the menu").clicked();
                    });
                },
            );
            (action, output.platform_output.accesskit_update.unwrap())
        };
        let (_, initial) = frame(None);
        let (opener, _) = initial
            .nodes
            .iter()
            .find(|(_, node)| node.has_popup() == Some(egui::accesskit::HasPopup::Menu))
            .unwrap();
        assert_eq!(frame(Some(Key::Tab)).1.focus, *opener);

        let (action, opened) = frame(Some(Key::Enter));
        assert!(action.is_none());
        assert_eq!(
            opened
                .nodes
                .iter()
                .find(|(id, _)| id == opener)
                .unwrap()
                .1
                .is_expanded(),
            Some(true),
        );
        let (_, menu) = opened
            .nodes
            .iter()
            .find(|(_, node)| node.role() == Role::Menu)
            .unwrap();
        let item = |message| {
            let (id, _) = opened
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.role() == Role::MenuItem && node.label() == Some(Locale::En.text(message))
                })
                .unwrap();
            assert!(menu.children().contains(id));
            *id
        };
        let first = item(Message::TabProfile);
        let last = item(Message::Logout);
        assert_eq!(opened.focus, first);
        let (action, wrapped) = frame(Some(Key::ArrowUp));
        assert!(action.is_none());
        assert_eq!(wrapped.focus, last);
        assert_eq!(frame(Some(Key::ArrowDown)).1.focus, first);
        assert_eq!(frame(Some(Key::End)).1.focus, last);
        assert_eq!(frame(Some(Key::Home)).1.focus, first);
        let (_, dismissed) = frame(Some(Key::Escape));
        assert_eq!(dismissed.focus, *opener);
        assert_eq!(
            dismissed
                .nodes
                .iter()
                .find(|(id, _)| id == opener)
                .unwrap()
                .1
                .is_expanded(),
            Some(false),
        );
        assert_eq!(frame(Some(Key::Enter)).1.focus, first);
        assert!(matches!(
            frame(Some(Key::Space)).0,
            Some(AccountAction::Profile)
        ));
        assert_eq!(frame(None).1.focus, *opener);
    }

    #[test]
    fn loading_progress_uses_timed_repaints_without_delaying_input() {
        use std::time::Duration;

        let ctx = egui::Context::default();
        let frame = |index, urgent| {
            ctx.run(
                egui::RawInput {
                    time: Some(f64::from(index) / 60.0),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        sync_progress(ui, true);
                        appearance::spinner(ui);
                    });
                    if urgent {
                        ctx.request_repaint();
                    }
                },
            )
            .viewport_output[&egui::ViewportId::ROOT]
                .repaint_delay
        };
        for index in 0..4 {
            frame(index, false);
        }
        assert!((Duration::from_millis(16)..Duration::from_millis(20)).contains(&frame(4, false)));
        assert_eq!(frame(5, true), Duration::ZERO);
    }

    #[test]
    fn sync_indicator_is_indeterminate_and_respects_reduced_motion() {
        for reduce_motion in [false, true] {
            let ctx = egui::Context::default();
            appearance::configure(
                &ctx,
                appearance::AppearanceOptions {
                    reduce_motion,
                    ..Default::default()
                },
            );
            ctx.enable_accesskit();
            let frame = |time, running| {
                let mut track = None;
                let output = ctx.run(
                    egui::RawInput {
                        time: Some(time),
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            let before = ui.cursor();
                            if running {
                                track = Some(Rect::from_min_size(
                                    ui.available_rect_before_wrap().min,
                                    vec2(ui.available_width(), 3.0),
                                ));
                            }
                            sync_progress(ui, running);
                            assert_eq!(ui.cursor(), before);
                        });
                    },
                );
                let node = output
                    .platform_output
                    .accesskit_update
                    .unwrap()
                    .nodes
                    .into_iter()
                    .find(|(_, node)| node.role() == egui::accesskit::Role::ProgressIndicator);
                assert_eq!(node.is_some(), running);
                if let Some((_, node)) = node {
                    assert_eq!(node.numeric_value(), None);
                }
                output
                    .shapes
                    .into_iter()
                    .filter_map(|item| match item.shape {
                        egui::Shape::Rect(shape) if Some(item.clip_rect) == track => {
                            Some(shape.rect)
                        }
                        _ => None,
                    })
                    .collect::<Vec<_>>()
            };
            let initial = frame(1.0, true);
            let next = frame(1.7, true);
            assert!(!initial.is_empty());
            assert_eq!(initial == next, reduce_motion);
            assert!(frame(2.0, false).is_empty());
        }
    }
}
