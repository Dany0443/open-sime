//! Local appearance preferences and the native Settings dialog.

use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use crate::Section;
use crate::locale::{Locale, Message};
use eframe::egui::{self, RichText};
use serde::{Deserialize, Serialize};

use crate::appearance::{self, AppearanceOptions, Palette};

#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum TextSize {
    Small,
    #[default]
    Medium,
    Large,
    ExtraLarge,
}

impl TextSize {
    fn scale(self) -> f32 {
        match self {
            Self::Small => 0.875,
            Self::Medium => 1.0,
            Self::Large => 1.125,
            Self::ExtraLarge => 1.25,
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Preferences {
    section: Section,
    locale: Locale,
    dark: Option<bool>,
    text_size: TextSize,
    high_contrast: bool,
    reduce_motion: bool,
    simple: bool,
}

pub struct Settings {
    preferences: Preferences,
    file: Option<PathBuf>,
    save_failed: bool,
    trigger: Option<egui::Id>,
    restore_focus: Option<egui::Id>,
    opening: bool,
}

impl Settings {
    pub fn load(ctx: &egui::Context) -> Self {
        Self::with_file(ctx, preferences_path())
    }

    pub fn in_memory(ctx: &egui::Context) -> Self {
        Self::with_file(ctx, None)
    }

    fn with_file(ctx: &egui::Context, file: Option<PathBuf>) -> Self {
        let preferences = file.as_deref().map(read_preferences).unwrap_or_default();
        let settings = Self {
            preferences,
            file,
            save_failed: false,
            trigger: None,
            restore_focus: None,
            opening: false,
        };
        settings.apply(ctx);
        settings
    }

    pub fn open(&mut self, trigger: egui::Id) {
        self.trigger = Some(trigger);
        self.opening = true;
    }

    pub fn section(&self) -> Section {
        self.preferences.section
    }

    pub fn remember_section(&mut self, section: Section) {
        if self.preferences.section != section {
            self.preferences.section = section;
            self.save();
        }
    }

    pub fn toggle_theme(&mut self, ctx: &egui::Context) {
        self.preferences.dark = Some(ctx.theme() != egui::Theme::Dark);
        self.update(ctx);
    }

    fn apply(&self, ctx: &egui::Context) {
        let preferences = self.preferences;
        preferences.locale.apply(ctx);
        ctx.set_theme(match preferences.dark {
            Some(true) => egui::ThemePreference::Dark,
            Some(false) => egui::ThemePreference::Light,
            None => egui::ThemePreference::System,
        });
        ctx.set_zoom_factor(if preferences.simple {
            1.125
        } else {
            preferences.text_size.scale()
        });
        appearance::configure(
            ctx,
            AppearanceOptions {
                high_contrast: preferences.high_contrast,
                reduce_motion: preferences.reduce_motion,
                simple: preferences.simple,
            },
        );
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

    pub fn show(&mut self, ctx: &egui::Context, last_complete_sync: Option<Instant>) {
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
        let Some(trigger) = self.trigger else {
            return;
        };
        let mut draft = self.preferences;
        let opening = std::mem::take(&mut self.opening);
        let p = Palette::current(ctx);
        let max = ctx.content_rect().size();
        let id = egui::Id::new("settings");
        let width = (max.x - 76.0).clamp(180.0, 480.0);
        let content_height = (max.y - 120.0).max(120.0);
        let modal = egui::Modal::new(id)
            .area(
                egui::Modal::default_area(id)
                    .default_size(egui::vec2(width + 40.0, content_height + 80.0)),
            )
            .backdrop_color(egui::Color32::from_black_alpha(115))
            .frame(
                egui::Frame::new()
                    .fill(p.high)
                    .corner_radius(32)
                    .stroke(egui::Stroke::new(
                        if draft.high_contrast {
                            2.0_f32
                        } else {
                            1.0_f32
                        },
                        p.divider,
                    ))
                    .inner_margin(egui::Margin::symmetric(20, 16)),
            )
            .show(ctx, |ui| {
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
                                        egui::Button::new(
                                            RichText::new("×").size(24.0).color(p.muted),
                                        )
                                        .frame(false),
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
                let mut body = egui::ScrollArea::vertical().max_height(content_height);
                if opening {
                    body = body.vertical_scroll_offset(0.0);
                }
                body.show(ui, |ui| {
                    ui.add_space(6.0);
                    heading(ui, locale.text(Message::SettingsLangTitle), p);
                    choices(
                        ui,
                        &mut draft.locale,
                        [
                            (Locale::Ro, "Română"),
                            (Locale::Ru, "Русский"),
                            (Locale::En, "English"),
                        ],
                        p,
                    );
                    ui.add_space(12.0);
                    heading(ui, locale.text(Message::SettingsTextSizeTitle), p);
                    choices(
                        ui,
                        &mut draft.text_size,
                        [
                            (TextSize::Small, locale.text(Message::TextSizeS)),
                            (TextSize::Medium, locale.text(Message::TextSizeM)),
                            (TextSize::Large, locale.text(Message::TextSizeL)),
                            (TextSize::ExtraLarge, locale.text(Message::TextSizeXl)),
                        ],
                        p,
                    );
                    ui.add_space(12.0);
                    heading(ui, locale.text(Message::SettingsThemeTitle), p);
                    let mut dark = draft.dark.unwrap_or(ctx.theme() == egui::Theme::Dark);
                    let current = dark;
                    choices(
                        ui,
                        &mut dark,
                        [
                            (false, locale.text(Message::ThemeOptionLight)),
                            (true, locale.text(Message::ThemeOptionDark)),
                        ],
                        p,
                    );
                    if dark != current {
                        draft.dark = Some(dark);
                    }
                    ui.add_space(12.0);
                    heading(ui, locale.text(Message::SettingsA11yTitle), p);
                    toggle(
                        ui,
                        &mut draft.simple,
                        locale.text(Message::SimpleModeTitle),
                        locale.text(Message::SimpleModeDescription),
                        p,
                    );
                    ui.separator();
                    toggle(
                        ui,
                        &mut draft.high_contrast,
                        locale.text(Message::ContrastTitle),
                        locale.text(Message::ContrastDesc),
                        p,
                    );
                    ui.separator();
                    toggle(
                        ui,
                        &mut draft.reduce_motion,
                        locale.text(Message::ReduceMotionTitle),
                        locale.text(Message::ReduceMotionDesc),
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
                close
            });
        if modal.inner || modal.should_close() {
            self.trigger = None;
            self.restore_focus = Some(trigger);
            ctx.request_repaint();
        }
        if draft != self.preferences {
            self.preferences = draft;
            self.update(ctx);
        }
    }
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
    selection: &mut T,
    choices: [(T, &str); N],
    p: Palette,
) {
    let columns = if N == 4 && ui.available_width() < 400.0 {
        2
    } else {
        N
    };
    let width =
        ((ui.available_width() - 6.0 * (columns - 1) as f32 - 1.0) / columns as f32).floor();
    for row in choices.chunks(columns) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            for &(value, label) in row {
                let active = value == *selection;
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
                    egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, active, label)
                });
                if response.clicked() {
                    *selection = value;
                }
            }
        });
    }
}

fn toggle(ui: &mut egui::Ui, checked: &mut bool, title: &str, detail: &str, p: Palette) {
    let mut label = egui::text::LayoutJob::default();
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
    let height = if appearance::options(ui.ctx()).simple {
        56.0
    } else {
        48.0
    };
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = height;
        ui.add(egui::Checkbox::new(checked, label));
    });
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
    let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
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
    fn settings_identifies_the_running_build_in_a_compact_window() {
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
                |ctx| settings.show(ctx, None),
            )
        };
        let _ = frame();
        let output = frame();
        let version = concat!("Open SIME Native ", env!("CARGO_PKG_VERSION"));
        assert!(output.shapes.iter().any(|item| matches!(
            &item.shape, egui::Shape::Text(text) if text.galley.job.text == version
        )));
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
    fn saved_navigation_defaults_to_home_and_restores_the_last_page() {
        let legacy: Preferences = serde_json::from_str(r#"{"reduce_motion":true}"#).unwrap();
        assert!(legacy.reduce_motion);
        assert!(legacy.section == Section::Home);

        let mut prefs = legacy;
        prefs.section = Section::Timetable;
        let bytes = serde_json::to_vec(&prefs).unwrap();
        let restored: Preferences = serde_json::from_slice(&bytes).unwrap();
        assert!(restored.section == Section::Timetable);
        assert!(restored.reduce_motion);

        let future: Preferences =
            serde_json::from_str(r#"{"section":"future_page","reduce_motion":true}"#).unwrap();
        assert!(future.section == Section::Home);
        assert!(future.reduce_motion);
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
            section: Section::Attendance,
            locale: Locale::Ru,
            dark: Some(true),
            text_size: TextSize::ExtraLarge,
            high_contrast: true,
            reduce_motion: true,
            simple: true,
        };
        write_preferences(&path, &preferences).unwrap();
        assert!(read_preferences(&path) == preferences);
        write_preferences(
            &path,
            &Preferences {
                simple: false,
                ..preferences
            },
        )
        .unwrap();
        assert!(!read_preferences(&path).simple);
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
                reduce_motion: true,
                simple: true,
            },
        );
        for mode in [egui::Theme::Light, egui::Theme::Dark] {
            ctx.set_theme(mode);
            let p = Palette::current(&ctx);
            assert_eq!(p.muted, p.text);
            assert_eq!(p.control_border().width, 2.0);
            let style = ctx.style();
            assert_eq!(style.animation_time, 0.0);
            assert_eq!(style.scroll_animation, egui::style::ScrollAnimation::none());
            assert_eq!(style.spacing.interact_size.y, 48.0);
        }
    }
}
