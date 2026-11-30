//! Local appearance preferences and the native Settings dialog.

use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use crate::locale::{Locale, Message};
use eframe::egui::{self, RichText};
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};

use crate::{
    appearance::{self, AppearanceOptions, Palette},
    motion::{self, ModalMotion},
};

#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Preferences {
    locale: Option<Locale>,
    dark: Option<bool>,
    high_contrast: bool,
}

pub struct Settings {
    preferences: Preferences,
    system_locale: Locale,
    system_dark: Option<bool>,
    #[cfg(target_os = "linux")]
    system_theme_updates: Option<std::sync::mpsc::Receiver<Option<bool>>>,
    file: Option<PathBuf>,
    save_failed: bool,
    trigger: Option<egui::Id>,
    restore_focus: Option<egui::Id>,
    motion: ModalMotion,
}

impl Settings {
    pub fn load(ctx: &egui::Context) -> Self {
        let system_locale = preferred_language(sys_locale::get_locales());
        let settings = Self::with_file(ctx, preferences_path(), system_locale);
        #[cfg(target_os = "linux")]
        if settings.preferences.dark.is_none() {
            return Self {
                system_theme_updates: Some(crate::desktop_theme::watch(ctx.clone())),
                ..settings
            };
        }
        settings
    }

    pub fn in_memory(ctx: &egui::Context) -> Self {
        Self::with_file(ctx, None, Locale::default())
    }

    fn with_file(ctx: &egui::Context, file: Option<PathBuf>, system_locale: Locale) -> Self {
        let preferences = file.as_deref().map(read_preferences).unwrap_or_default();
        let settings = Self {
            preferences,
            system_locale,
            system_dark: None,
            #[cfg(target_os = "linux")]
            system_theme_updates: None,
            file,
            save_failed: false,
            trigger: None,
            restore_focus: None,
            motion: ModalMotion::default(),
        };
        settings.apply(ctx);
        settings
    }

    pub fn open(&mut self, trigger: egui::Id) {
        self.trigger = Some(trigger);
        self.motion = ModalMotion::default();
    }

    pub fn toggle_theme(&mut self, ctx: &egui::Context) {
        self.preferences.dark = Some(ctx.theme() != egui::Theme::Dark);
        self.update(ctx);
    }

    fn apply(&self, ctx: &egui::Context) {
        let preferences = self.preferences;
        preferences.locale.unwrap_or(self.system_locale).apply(ctx);
        self.apply_theme(ctx);
        appearance::configure(
            ctx,
            AppearanceOptions {
                high_contrast: preferences.high_contrast,
            },
        );
    }

    fn apply_theme(&self, ctx: &egui::Context) {
        ctx.set_theme(match self.preferences.dark.or(self.system_dark) {
            Some(true) => egui::ThemePreference::Dark,
            Some(false) => egui::ThemePreference::Light,
            None => egui::ThemePreference::System,
        });
    }

    #[cfg(target_os = "linux")]
    pub fn poll_system_theme(&mut self, ctx: &egui::Context) {
        if let Some(dark) = self
            .system_theme_updates
            .as_ref()
            .and_then(|updates| updates.try_iter().last())
            && self.system_dark != dark
        {
            self.system_dark = dark;
            self.apply_theme(ctx);
        }
    }

    fn update(&mut self, ctx: &egui::Context) {
        self.apply(ctx);
        self.save();
    }

    fn save(&mut self) {
        self.save_failed = self
            .file
            .as_deref()
            .is_none_or(|file| write_preferences(file, &self.preferences).is_err());
    }

    fn finish_close(&mut self, ctx: &egui::Context) {
        self.restore_focus = self.trigger.take();
        ctx.request_repaint();
    }

    pub fn show(
        &mut self,
        ctx: &egui::Context,
        last_complete_sync: Option<Instant>,
        signed_in: bool,
    ) -> bool {
        let locale = Locale::current(ctx);
        if let Some(trigger) = self.restore_focus {
            // The underlying widgets remain blocked until the dialog layer is gone.
            if ctx.memory(|memory| memory.top_modal_layer().is_none()) {
                ctx.memory_mut(|memory| memory.request_focus(trigger));
                self.restore_focus = None;
            } else {
                ctx.request_repaint();
            }
        }
        if self.trigger.is_none() {
            return false;
        }
        let mut draft = self.preferences;
        let opening = self.motion.opening();
        let closing = self.motion.closing();
        let now = ctx.input(|input| input.time);
        let frame = self.motion.sample(now);
        if closing && frame.opacity < 0.002 {
            self.finish_close(ctx);
            return false;
        }
        if frame.moving {
            ctx.request_repaint();
        }
        let p = Palette::current(ctx);
        let max = ctx.content_rect().size();
        let id = egui::Id::new("settings");
        let width = (max.x - 76.0).clamp(180.0, 480.0);
        let content_height = (max.y - 120.0).max(120.0);
        let modal = egui::Modal::new(id)
            .area(
                egui::Modal::default_area(id)
                    .default_size(egui::vec2(width + 40.0, content_height + 80.0))
                    .anchor(
                        egui::Align2::CENTER_CENTER,
                        egui::vec2(0.0, 10.0 * (1.0 - frame.position).clamp(0.0, 1.0)),
                    )
                    .fade_in(false),
            )
            .backdrop_color(egui::Color32::from_black_alpha(115).gamma_multiply(frame.opacity))
            .frame(
                egui::Frame::new()
                    .fill(p.high.gamma_multiply(frame.opacity))
                    .corner_radius(32)
                    .stroke(egui::Stroke::new(
                        if draft.high_contrast {
                            2.0_f32
                        } else {
                            1.0_f32
                        },
                        p.divider.gamma_multiply(frame.opacity),
                    ))
                    .inner_margin(egui::Margin::symmetric(20, 16)),
            )
            .show(ctx, |ui| {
                let opacity = ui.opacity() * frame.opacity;
                if closing {
                    ui.disable();
                }
                ui.set_opacity(opacity);
                ui.set_width(width);
                ui.set_max_height(content_height + 64.0);
                let close = ui
                    .allocate_ui_with_layout(
                        egui::vec2(ui.available_width(), 48.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                ui.label(appearance::display(
                                    locale.text(Message::SettingsTitle),
                                    20.0,
                                ));
                                ui.label(
                                    RichText::new(crate::VERSION_LABEL)
                                        .size(13.0)
                                        .color(p.muted),
                                );
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let response = ui
                                    .add_sized(
                                        [48.0, 48.0],
                                        appearance::pill(
                                            RichText::new("×").size(24.0).color(p.muted),
                                            egui::Color32::TRANSPARENT,
                                            24,
                                        ),
                                    )
                                    .on_hover_text(locale.text(Message::CloseBtn));
                                response.widget_info(|| {
                                    egui::WidgetInfo::labeled(
                                        egui::WidgetType::Button,
                                        true,
                                        locale.text(Message::CloseBtn),
                                    )
                                });
                                if opening {
                                    response.request_focus();
                                }
                                response.clicked()
                            })
                            .inner
                        },
                    )
                    .inner;
                ui.separator();
                let footer_height = if signed_in { 60.0 } else { 0.0 };
                let mut body = egui::ScrollArea::vertical()
                    .max_height((content_height - footer_height).max(60.0));
                if opening {
                    body = body.vertical_scroll_offset(0.0);
                }
                body.show(ui, |ui| {
                    ui.add_space(6.0);
                    let language = locale.text(Message::SettingsLangTitle);
                    heading(ui, language, p);
                    choices(
                        ui,
                        language,
                        &mut draft.locale,
                        self.system_locale,
                        [
                            (Locale::Ro, "Română"),
                            (Locale::Ru, "Русский"),
                            (Locale::En, "English"),
                        ],
                        p,
                    );
                    ui.add_space(12.0);
                    let theme = locale.text(Message::SettingsThemeTitle);
                    heading(ui, theme, p);
                    choices(
                        ui,
                        theme,
                        &mut draft.dark,
                        ctx.theme() == egui::Theme::Dark,
                        [
                            (false, locale.text(Message::ThemeOptionLight)),
                            (true, locale.text(Message::ThemeOptionDark)),
                        ],
                        p,
                    );
                    ui.add_space(12.0);
                    heading(ui, locale.text(Message::SettingsA11yTitle), p);
                    toggle(
                        ui,
                        &mut draft.high_contrast,
                        locale.text(Message::ContrastTitle),
                        locale.text(Message::ContrastDesc),
                        p,
                    );
                    ui.add_space(12.0);
                    heading(ui, locale.text(Message::SettingsDeviceTitle), p);
                    ui.label(RichText::new(locale.text(Message::DeviceSession)).color(p.muted));
                    ui.add_space(8.0);
                    let age = last_complete_sync.map(|timestamp| timestamp.elapsed());
                    ui.label(
                        RichText::new(sync_caption(locale, age))
                            .size(13.0)
                            .color(p.muted),
                    );
                    if let Some(age) = age {
                        let seconds = age.as_secs();
                        let next = if seconds < 45 {
                            45 - seconds
                        } else {
                            60 - (seconds % 60 + 30) % 60
                        };
                        ctx.request_repaint_after(
                            Duration::from_secs(next).saturating_sub(Duration::from_nanos(
                                u64::from(age.subsec_nanos()),
                            )),
                        );
                    }
                    if self.save_failed {
                        ui.label(
                            RichText::new(locale.text(Message::PreferencesSaveFailed))
                                .color(p.error),
                        );
                    }
                });
                let logout = if signed_in {
                    ui.separator();
                    ui.add_sized(
                        [ui.available_width(), 48.0],
                        appearance::pill(
                            appearance::display(locale.text(Message::Logout), 15.0)
                                .color(p.on_error_container),
                            p.error_container,
                            24,
                        )
                        .stroke(p.control_border()),
                    )
                    .clicked()
                } else {
                    false
                };
                (close, logout)
            });
        let (close, logout) = modal.inner;
        if close || logout || modal.should_close() {
            self.motion.close(now);
            ctx.request_repaint();
        }
        if draft != self.preferences {
            self.preferences = draft;
            self.update(ctx);
        }
        logout
    }
}

fn preferred_language(languages: impl IntoIterator<Item = impl AsRef<str>>) -> Locale {
    languages
        .into_iter()
        .find_map(|tag| {
            match tag
                .as_ref()
                .split(['-', '_', '.', '@'])
                .next()?
                .to_ascii_lowercase()
                .as_str()
            {
                "ro" => Some(Locale::Ro),
                "ru" => Some(Locale::Ru),
                "en" => Some(Locale::En),
                _ => None,
            }
        })
        .unwrap_or_default()
}

fn sync_caption(locale: Locale, age: Option<Duration>) -> String {
    let Some(age) = age else {
        return locale.text(Message::SyncUnsynced).to_owned();
    };
    let elapsed = locale.sync_age(age.as_secs());
    locale.format(Message::SyncLastSynced, &[("time", elapsed)])
}

fn heading(ui: &mut egui::Ui, title: &str, p: Palette) {
    ui.label(appearance::display(title.to_uppercase(), 14.0).color(p.primary));
}

fn choices<T: Copy + PartialEq, const N: usize>(
    ui: &mut egui::Ui,
    group: &str,
    selection: &mut Option<T>,
    detected: T,
    choices: [(T, &str); N],
    p: Palette,
) {
    let width = ((ui.available_width() - 6.0 * (N - 1) as f32 - 1.0) / N as f32).floor();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.ctx().accesskit_node_builder(ui.unique_id(), |node| {
            node.set_role(egui::accesskit::Role::RadioGroup);
            node.set_label(group);
            node.set_orientation(egui::accesskit::Orientation::Horizontal);
        });
        let buttons = choices.map(|(value, label)| {
            let active = value == selection.unwrap_or(detected);
            let (fill, text) = if active {
                (p.primary, p.on_primary)
            } else {
                (p.highest, p.text)
            };
            let response = ui.add_sized(
                [width, 48.0],
                appearance::pill(appearance::display(label, 14.0).color(text), fill, 24)
                    .stroke(p.control_border())
                    .wrap()
                    .selected(active),
            );
            response.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::WidgetType::RadioButton,
                    response.enabled(),
                    active,
                    label,
                )
            });
            response
        });
        if let Some(index) = buttons.iter().position(egui::Response::clicked) {
            *selection = Some(choices[index].0);
        } else if let Some(index) = buttons
            .iter()
            .position(|button| button.enabled() && button.has_focus())
        {
            use egui::{Key, Modifiers};
            let next = ui.input_mut(|input| {
                if input.consume_key(Modifiers::NONE, Key::ArrowRight)
                    || input.consume_key(Modifiers::NONE, Key::ArrowDown)
                {
                    Some((index + 1) % N)
                } else if input.consume_key(Modifiers::NONE, Key::ArrowLeft)
                    || input.consume_key(Modifiers::NONE, Key::ArrowUp)
                {
                    Some((index + N - 1) % N)
                } else {
                    None
                }
            });
            if let Some(next) = next {
                *selection = Some(choices[next].0);
                ui.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
                buttons[next].request_focus();
                ui.ctx().request_repaint();
            }
        }
    });
}

fn toggle(ui: &mut egui::Ui, checked: &mut bool, title: &str, detail: &str, p: Palette) {
    const PADDING: f32 = 12.0;
    const TRACK: egui::Vec2 = egui::vec2(52.0, 32.0);
    let width = ui.available_width();
    let mut label = egui::text::LayoutJob::default();
    label.wrap.max_width = (width - 3.0 * PADDING - TRACK.x).max(1.0);
    let format = |size, color| egui::TextFormat {
        font_id: egui::FontId::proportional(size),
        color,
        ..Default::default()
    };
    label.append(
        title,
        0.0,
        egui::TextFormat {
            font_id: egui::FontId::new(15.0, egui::FontFamily::Name("display".into())),
            color: p.text,
            ..Default::default()
        },
    );
    label.append("\n", 0.0, format(4.0, p.muted));
    label.append(detail, 0.0, format(13.0, p.muted));
    let label = ui.painter().layout_job(label);
    let min_height = 48.0_f32;
    let size = egui::vec2(width, min_height.max(label.size().y + 16.0));
    let (rect, mut response) = ui.allocate_exact_size(size, egui::Sense::click());
    if response.clicked() {
        *checked = !*checked;
        response.mark_changed();
        response.request_focus();
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::Checkbox,
            response.enabled(),
            *checked,
            title,
        )
    });
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_role(egui::accesskit::Role::Switch);
        node.set_description(detail);
    });
    if !ui.is_rect_visible(rect) {
        return;
    }

    let radius = motion::press_radius(ui.ctx(), &response, 16.0, 12.0);
    let painter = ui.painter();
    let surface = if response.hovered() {
        p.highest
    } else {
        p.container
    };
    let border = if appearance::focus_visible(&response) {
        egui::Stroke::new(2.0_f32, p.primary)
    } else {
        p.control_border()
    };
    painter.rect(rect, radius, surface, border, egui::StrokeKind::Inside);
    let track = egui::Rect::from_center_size(
        rect.right_center() - egui::vec2(PADDING + TRACK.x / 2.0, 0.0),
        TRACK,
    );
    let position = motion::selection(
        ui.ctx(),
        response.id.with("thumb"),
        *checked,
        motion::FAST_SPATIAL,
    )
    .clamp(-0.1, 1.1);
    let color = motion::selection(
        ui.ctx(),
        response.id.with("track"),
        *checked,
        motion::EFFECTS,
    )
    .clamp(0.0, 1.0);
    painter.rect(
        track,
        16,
        p.input.lerp_to_gamma(p.primary, color),
        egui::Stroke::new(2.0_f32, p.outline.lerp_to_gamma(p.primary, color)),
        egui::StrokeKind::Inside,
    );
    painter.circle_filled(
        egui::pos2(track.left() + 16.0 + 20.0 * position, track.center().y),
        egui::lerp(8.0..=12.0, position),
        p.outline.lerp_to_gamma(p.on_primary, color),
    );
    painter.galley(
        rect.left_center() + egui::vec2(PADDING, -label.size().y / 2.0),
        label,
        egui::Color32::PLACEHOLDER,
    );
}

fn preferences_path() -> Option<PathBuf> {
    let home = || {
        env::var_os("HOME")
            .filter(|path| !path.is_empty())
            .map(PathBuf::from)
    };
    let root = if cfg!(target_os = "windows") {
        env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        home().map(|path| path.join("Library/Application Support"))
    } else {
        env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .or_else(|| home().map(|path| path.join(".config")))
    }?;
    root.is_absolute()
        .then(|| root.join("open-sime-native").join("preferences.json"))
}

pub fn saved_session_path() -> Option<PathBuf> {
    if cfg!(target_os = "windows") {
        let root = PathBuf::from(env::var_os("LOCALAPPDATA")?);
        root.is_absolute()
            .then(|| root.join("open-sime-native").join("session.enc"))
    } else {
        preferences_path().map(|path| path.with_file_name("session.enc"))
    }
}

fn read_preferences(path: &Path) -> Preferences {
    fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn write_preferences(path: &Path, preferences: &Preferences) -> io::Result<()> {
    let directory = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    fs::create_dir_all(directory)?;
    let serialized = serde_json::to_vec(preferences).map_err(io::Error::other)?;
    let mut nonce = [0; 8];
    SystemRandom::new()
        .fill(&mut nonce)
        .map_err(|_| io::Error::other("could not create a temporary preferences name"))?;
    let temporary = path.with_extension(format!("{:016x}.tmp", u64::from_ne_bytes(nonce)));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)?;
    let write_result = file.write_all(&serialized);
    drop(file);
    if let Err(error) = write_result.and_then(|()| fs::rename(&temporary, path)) {
        let _ = fs::remove_file(&temporary);
        return Err(error);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_the_first_supported_system_language() {
        assert_eq!(
            preferred_language(["de-DE", "ru_RU.UTF-8", "en-US"]),
            Locale::Ru
        );
        assert_eq!(preferred_language(["EN-gb", "ro-MD"]), Locale::En);
        assert_eq!(preferred_language(["ro_MD"]), Locale::Ro);
        assert_eq!(preferred_language(["C.UTF-8", "fr-CA"]), Locale::Ro);
    }

    #[test]
    fn explicit_language_and_theme_override_system_defaults() {
        let ctx = egui::Context::default();
        let mut settings = Settings::with_file(&ctx, None, Locale::En);
        let frame = |theme| {
            let _ = ctx.run(
                egui::RawInput {
                    system_theme: Some(theme),
                    ..Default::default()
                },
                |_| {},
            );
        };
        frame(egui::Theme::Light);
        assert_eq!(Locale::current(&ctx), Locale::En);
        assert_eq!(ctx.theme(), egui::Theme::Light);
        settings.preferences.locale = Some(Locale::Ro);
        settings.preferences.dark = Some(false);
        settings.apply(&ctx);
        frame(egui::Theme::Dark);
        assert_eq!(Locale::current(&ctx), Locale::Ro);
        assert_eq!(ctx.theme(), egui::Theme::Light);
        settings.preferences = Preferences::default();
        settings.apply(&ctx);
        assert_eq!(Locale::current(&ctx), Locale::En);
        assert_eq!(ctx.theme(), egui::Theme::Dark);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_portal_updates_do_not_override_a_manual_theme() {
        let ctx = egui::Context::default();
        let (tx, rx) = std::sync::mpsc::channel();
        let mut settings = Settings::in_memory(&ctx);
        settings.system_theme_updates = Some(rx);
        tx.send(Some(false)).unwrap();
        settings.poll_system_theme(&ctx);
        assert_eq!(ctx.theme(), egui::Theme::Light);
        settings.preferences.dark = Some(false);
        tx.send(Some(true)).unwrap();
        settings.poll_system_theme(&ctx);
        assert_eq!(ctx.theme(), egui::Theme::Light);
        settings.preferences.dark = None;
        settings.apply(&ctx);
        assert_eq!(ctx.theme(), egui::Theme::Dark);
    }

    #[test]
    fn detected_choices_are_selected_and_can_be_saved_explicitly() {
        use egui::accesskit::{Action, ActionRequest, Role, Toggled};

        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        ctx.enable_accesskit();
        let directory = env::temp_dir().join(format!(
            "sime-choices-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let path = directory.join("preferences.json");
        let mut settings = Settings::with_file(&ctx, Some(path.clone()), Locale::En);
        settings.open(egui::Id::new("synthetic-settings"));
        let mut frame = |time, events| {
            ctx.run(
                egui::RawInput {
                    time: Some(time),
                    system_theme: Some(egui::Theme::Light),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    settings.show(ctx, None, false);
                },
            )
            .platform_output
            .accesskit_update
            .unwrap()
        };
        frame(0.0, vec![]);
        let tree = frame(0.3, vec![]);
        for group in [Message::SettingsLangTitle, Message::SettingsThemeTitle] {
            assert!(tree.nodes.iter().any(|(_, node)| {
                node.role() == Role::RadioGroup && node.label() == Some(Locale::En.text(group))
            }));
        }
        let radios = tree
            .nodes
            .iter()
            .filter(|(_, node)| node.role() == Role::RadioButton);
        let mut choices = std::collections::HashMap::new();
        for (id, node) in radios {
            choices.insert(node.label().unwrap(), (*id, node.toggled()));
        }
        assert_eq!(choices.len(), 5);
        assert!(!choices.contains_key("System"));
        assert_eq!(choices["English"].1, Some(Toggled::True));
        assert_eq!(choices["Light"].1, Some(Toggled::True));
        assert!(!path.exists());

        for (time, label) in [(0.4, "English"), (0.5, "Light")] {
            frame(
                time,
                vec![egui::Event::AccessKitActionRequest(ActionRequest {
                    action: Action::Click,
                    target: choices[label].0,
                    data: None,
                })],
            );
        }
        let focused = frame(
            0.6,
            vec![egui::Event::AccessKitActionRequest(ActionRequest {
                action: Action::Focus,
                target: choices["Light"].0,
                data: None,
            })],
        );
        assert_eq!(focused.focus, choices["Light"].0);
        for (time, key, label, dark) in [
            (0.7, egui::Key::ArrowRight, "Dark", true),
            (0.8, egui::Key::ArrowLeft, "Light", false),
        ] {
            let tree = frame(
                time,
                vec![egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
            assert_eq!(tree.focus, choices[label].0);
            assert_eq!(read_preferences(&path).dark, Some(dark));
        }
        let restored_ctx = egui::Context::default();
        let restored = Settings::with_file(&restored_ctx, Some(path), Locale::Ru);
        let _ = restored_ctx.run(
            egui::RawInput {
                system_theme: Some(egui::Theme::Dark),
                ..Default::default()
            },
            |_| {},
        );
        assert_eq!(restored.preferences.locale, Some(Locale::En));
        assert_eq!(Locale::current(&restored_ctx), Locale::En);
        assert_eq!(restored.preferences.dark, Some(false));
        assert_eq!(restored_ctx.theme(), egui::Theme::Light);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn accessibility_setting_exposes_a_full_width_switch_with_keyboard_activation() {
        use egui::accesskit::{Role, Toggled};

        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        ctx.enable_accesskit();
        let mut enabled = false;
        let mut frame = |event| {
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(280.0, 400.0),
                    )),
                    events: Vec::from_iter(event),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        toggle(
                            ui,
                            &mut enabled,
                            "Reduced motion",
                            "Keep changes immediate.",
                            Palette::current(ctx),
                        );
                    });
                },
            );
            (enabled, output.platform_output.accesskit_update.unwrap())
        };
        let (_, initial) = frame(None);
        let (id, switch) = initial
            .nodes
            .iter()
            .find(|(_, node)| node.role() == Role::Switch)
            .unwrap();
        assert_eq!(switch.label(), Some("Reduced motion"));
        assert_eq!(switch.description(), Some("Keep changes immediate."));
        assert_eq!(switch.toggled(), Some(Toggled::False));
        let bounds = switch.bounds().unwrap();
        assert!(bounds.width() >= 250.0 && bounds.height() >= 48.0);
        let key = |key| {
            Some(egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            })
        };
        assert_eq!(frame(key(egui::Key::Tab)).1.focus, *id);
        let (enabled, updated) = frame(key(egui::Key::Space));
        assert!(enabled);
        assert_eq!(
            updated
                .nodes
                .iter()
                .find(|(node, _)| node == id)
                .unwrap()
                .1
                .toggled(),
            Some(Toggled::True)
        );
    }

    #[test]
    fn settings_exit_stays_modal_until_the_fade_finishes() {
        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        let mut settings = Settings::in_memory(&ctx);
        let frame = |settings: &mut Settings, time, escape| {
            let mut opener = None;
            let _ = ctx.run(
                egui::RawInput {
                    time: Some(time),
                    events: if escape {
                        vec![egui::Event::Key {
                            key: egui::Key::Escape,
                            physical_key: None,
                            pressed: true,
                            repeat: false,
                            modifiers: egui::Modifiers::NONE,
                        }]
                    } else {
                        Vec::new()
                    },
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default()
                        .show(ctx, |ui| opener = Some(ui.button("Settings").id));
                    settings.show(ctx, None, false);
                },
            );
            opener.unwrap()
        };
        let trigger = frame(&mut settings, 0.0, false);
        settings.open(trigger);
        frame(&mut settings, 0.01, false);
        frame(&mut settings, 0.5, false);
        frame(&mut settings, 0.55, true);
        assert_eq!(settings.trigger, Some(trigger));
        frame(&mut settings, 0.57, false);
        assert!(ctx.memory(|memory| memory.top_modal_layer().is_some()));
        frame(&mut settings, 1.1, false);
        assert_eq!(settings.trigger, None);
        frame(&mut settings, 1.2, false);
        frame(&mut settings, 1.3, false);
        assert_eq!(ctx.memory(|memory| memory.focused()), Some(trigger));
    }

    #[test]
    fn compact_settings_shows_the_build_without_text_size_controls() {
        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        let mut settings = Settings::in_memory(&ctx);
        settings.open(egui::Id::new("synthetic-settings-trigger"));
        let mut frame = || {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(380.0, 540.0),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    settings.show(ctx, None, false);
                },
            )
        };
        let _ = frame();
        let output = frame();
        let version = concat!("Open SIME Native ", env!("CARGO_PKG_VERSION"));
        assert!(output.shapes.iter().any(|item| matches!(
            &item.shape, egui::Shape::Text(text) if text.galley.job.text == version
        )));
        assert!(!output.shapes.iter().any(|item| matches!(
            &item.shape, egui::Shape::Text(text) if text.galley.job.text == "MĂRIME TEXT"
        )));
    }

    #[test]
    fn settings_logout_is_visible_and_actionable_only_when_signed_in() {
        use egui::accesskit::{Action, ActionRequest, Role};

        for signed_in in [false, true] {
            let ctx = egui::Context::default();
            appearance::apply(&ctx);
            ctx.enable_accesskit();
            let mut settings = Settings::in_memory(&ctx);
            settings.open(egui::Id::new("test-settings"));
            let mut frame = |time, events| {
                let mut logout = false;
                let output = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(380.0, 540.0),
                        )),
                        time: Some(time),
                        events,
                        ..Default::default()
                    },
                    |ctx| logout = settings.show(ctx, None, signed_in),
                );
                (logout, output.platform_output.accesskit_update.unwrap())
            };
            frame(0.0, Vec::new());
            let (logout, tree) = frame(0.3, Vec::new());
            assert!(!logout);
            let control = tree.nodes.iter().find(|(_, node)| {
                node.role() == Role::Button
                    && node.label() == Some(Locale::current(&ctx).text(Message::Logout))
            });
            assert_eq!(control.is_some(), signed_in);
            if let Some((target, node)) = control {
                assert!(!node.is_disabled());
                let (clicked, _) = frame(
                    0.4,
                    vec![egui::Event::AccessKitActionRequest(ActionRequest {
                        action: Action::Click,
                        target: *target,
                        data: None,
                    })],
                );
                assert!(clicked);
            }
        }
    }

    #[test]
    fn last_sync_caption_uses_web_time_thresholds_and_locale() {
        let caption = |locale, seconds| sync_caption(locale, Some(Duration::from_secs(seconds)));
        assert_eq!(sync_caption(Locale::Ro, None), "Nesincronizat");
        assert_eq!(caption(Locale::Ro, 44), "Ultima sincronizare: chiar acum");
        assert_eq!(caption(Locale::Ro, 45), "Ultima sincronizare: acum 1 min");
        assert_eq!(caption(Locale::En, 3570), "Last synced: 1 h ago");
        assert_eq!(
            caption(Locale::Ru, 22 * 86400),
            "Последняя синхронизация: 22 дня назад"
        );
    }

    #[test]
    fn legacy_navigation_is_ignored_while_other_preferences_load() {
        for section in ["timetable", "future_page"] {
            let preferences: Preferences = serde_json::from_value(serde_json::json!({
                "section": section,
                "locale": "ru",
                "reduce_motion": true,
            }))
            .unwrap();
            assert_eq!(preferences.locale, Some(Locale::Ru));
            let saved = serde_json::to_value(preferences).unwrap();
            assert!(saved.get("section").is_none());
            assert!(saved.get("reduce_motion").is_none());
        }
    }

    #[test]
    fn legacy_text_size_and_simplified_mode_are_ignored() {
        for simple in [false, true] {
            let ctx = egui::Context::default();
            let mut settings = Settings::in_memory(&ctx);
            settings.preferences = serde_json::from_value(serde_json::json!({
                "locale": "en",
                "high_contrast": true,
                "simple": simple,
                "text_size": "extra_large",
            }))
            .unwrap();
            settings.apply(&ctx);
            let _ = ctx.run(egui::RawInput::default(), |_| {});

            assert_eq!(ctx.zoom_factor(), 1.0);
            assert_eq!(Locale::current(&ctx), Locale::En);
            assert!(appearance::options(&ctx).high_contrast);
            let saved = serde_json::to_value(settings.preferences).unwrap();
            assert!(saved.get("text_size").is_none());
            assert!(saved.get("simple").is_none());
        }
    }

    #[test]
    fn preferences_round_trip_and_recover_from_corrupt_data() {
        let id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = env::temp_dir()
            .join(format!("sime-preferences-{}-{id}", std::process::id()))
            .join("preferences.json");
        assert!(read_preferences(&path) == Preferences::default());
        let preferences = Preferences {
            locale: Some(Locale::Ru),
            dark: Some(true),
            high_contrast: true,
        };
        let stale = path.with_extension(format!("{}.tmp", std::process::id()));
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&stale, b"interrupted preferences").unwrap();
        write_preferences(&path, &preferences).unwrap();
        assert!(read_preferences(&path) == preferences);
        assert_eq!(fs::read(&stale).unwrap(), b"interrupted preferences");
        write_preferences(
            &path,
            &Preferences {
                high_contrast: false,
                ..preferences
            },
        )
        .unwrap();
        assert!(!read_preferences(&path).high_contrast);
        fs::write(&path, b"{").unwrap();
        assert!(read_preferences(&path) == Preferences::default());
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn accessibility_changes_both_theme_styles_without_writing_preferences() {
        let ctx = egui::Context::default();
        appearance::configure(
            &ctx,
            AppearanceOptions {
                high_contrast: true,
            },
        );
        for mode in [egui::Theme::Light, egui::Theme::Dark] {
            ctx.set_theme(mode);
            let p = Palette::current(&ctx);
            assert_eq!(p.muted, p.text);
            assert_eq!(p.control_border().width, 2.0);
            let style = ctx.style();
            assert_eq!(style.spacing.interact_size.y, 40.0);
        }
    }
}
