//! The settings overlay, like Discord's: it covers the window, lists the
//! categories on the left and shows one section on the right. `Esc` or the
//! round close button closes it.

use crate::app_config::AppConfig;
use crate::autostart::{self, Autostart};
use crate::notices::NoticeKind;
use crate::os::open_in_file_manager;
use crate::pages::AppContext;
use crate::pages::profile::{profile_section, subheading};
use crate::pages::settings::{appearance, theme_editor};
use crate::shell::logo;
use crate::shell::title_bar::TITLE_BAR_HEIGHT;
use crate::shell::widgets::{icon_text, kbd, tint, toggle_switch, view_row};
use crate::theme::apply::{icon_font, semibold};
use crate::theme::store::ThemeEntry;
use crate::theme::{Theme, mix};
use eframe::egui::{self, Align2, Rect, Sense, Stroke, emath::TSTransform, pos2, vec2};
use egui_phosphor::regular as icon;
use std::path::Path;

/// Width of the category list (Discord's is 218).
const NAV_WIDTH: f32 = 218.0;
/// The content column never gets wider than this.
const CONTENT_MAX: f32 = 740.0;
/// Space above the category list and the content.
const TOP: f32 = 60.0;
/// How long the open animation takes, in seconds.
const ANIM: f64 = 0.15;

/// A section of the settings overlay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsSection {
    Profile,
    Appearance,
    ThemeEditor,
    Window,
    Vault,
    About,
}

impl SettingsSection {
    /// Every section, in the order the overlay lists them.
    pub const ALL: [SettingsSection; 6] = [
        SettingsSection::Profile,
        SettingsSection::Appearance,
        SettingsSection::ThemeEditor,
        SettingsSection::Window,
        SettingsSection::Vault,
        SettingsSection::About,
    ];

    /// Name shown in the overlay's list.
    pub fn title(self) -> &'static str {
        match self {
            SettingsSection::Profile => "My profile",
            SettingsSection::Appearance => "Appearance",
            SettingsSection::ThemeEditor => "Theme editor",
            SettingsSection::Window => "Window",
            SettingsSection::Vault => "Vault",
            SettingsSection::About => "About",
        }
    }

    /// The group the section is listed under in the overlay ("" = none).
    pub fn group(self) -> &'static str {
        match self {
            SettingsSection::Profile => "USER SETTINGS",
            SettingsSection::About => "",
            _ => "APP SETTINGS",
        }
    }

    /// Phosphor icon for the section.
    pub fn icon(self) -> &'static str {
        match self {
            SettingsSection::Profile => icon::USER_CIRCLE,
            SettingsSection::Appearance => icon::PALETTE,
            SettingsSection::ThemeEditor => icon::PAINT_BRUSH_BROAD,
            SettingsSection::Window => icon::APP_WINDOW,
            SettingsSection::Vault => icon::VAULT,
            SettingsSection::About => icon::INFO,
        }
    }
}

/// What the Window section needs beyond the vault: the app config, the
/// OS start-up list and the running exe.
pub struct WindowPrefs<'a> {
    pub config: &'a mut AppConfig,
    pub autostart: &'a mut dyn Autostart,
    /// The running exe (`None` if the OS can't tell; autostart is then
    /// unavailable).
    pub exe: Option<&'a Path>,
    /// Set when the config changed and must be saved.
    pub changed: &'a mut bool,
}

/// The overlay's state.
pub struct SettingsOverlay {
    /// The section shown on the right.
    pub section: SettingsSection,
    /// Theme folders with their themes loaded, for the Appearance
    /// previews. `None` = read again (on open, after "Reload list" or
    /// "Save as new").
    themes: Option<Vec<(ThemeEntry, Theme)>>,
    /// Name typed into "Save as new theme".
    new_name: String,
    /// What the OS said about autostart when the overlay opened (or after
    /// the last change).
    autostart_on: Option<Result<bool, String>>,
    /// When it opened (egui time), for the fade-in.
    opened_at: f64,
}

impl Default for SettingsOverlay {
    fn default() -> Self {
        Self {
            section: SettingsSection::Profile,
            themes: None,
            new_name: String::new(),
            autostart_on: None,
            opened_at: f64::NEG_INFINITY,
        }
    }
}

impl SettingsOverlay {
    /// Prepares to open: shows `section` (or the one shown last), re-reads
    /// the themes and the autostart state, and restarts the fade-in.
    pub fn open_at(&mut self, section: Option<SettingsSection>, now: f64) {
        if let Some(section) = section {
            self.section = section;
        }
        self.themes = None;
        self.autostart_on = None;
        self.opened_at = now;
    }

    /// Draws the overlay over the window (below Pecchi's title bar).
    /// Returns `false` when the close button was clicked.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        cx: &mut AppContext,
        window: &mut WindowPrefs,
    ) -> bool {
        let mut rect = ctx.content_rect();
        if !window.config.system_title_bar {
            rect.min.y += TITLE_BAR_HEIGHT;
        }
        // Fade and grow in (ease-out); repaint only while it runs.
        let t = ((ctx.input(|i| i.time) - self.opened_at) / ANIM).clamp(0.0, 1.0) as f32;
        let ease = 1.0 - (1.0 - t) * (1.0 - t);
        if t < 1.0 {
            ctx.request_repaint();
        }
        let theme = cx.theme.clone();
        let mut keep_open = true;
        let area = egui::Area::new(egui::Id::unique("settings-overlay"))
            .order(egui::Order::Foreground)
            .fixed_pos(rect.min)
            .show(ctx, |ui| {
                ui.set_opacity(ease);
                // Take every click, so nothing under the overlay reacts.
                ui.allocate_rect(rect, Sense::click());
                let painter = ui.painter();
                painter.rect_filled(rect, 0.0, theme.main_color());
                // Like Discord: the sidebar colour fills everything left of
                // the content, with the categories at its right edge.
                let side_width = NAV_WIDTH + ((rect.width() - NAV_WIDTH - 800.0) / 2.0).max(0.0);
                let side = Rect::from_min_size(rect.min, vec2(side_width, rect.height()));
                painter.rect_filled(side, 0.0, theme.sidebar_color());

                let nav = Rect::from_min_max(
                    pos2(side.right() - NAV_WIDTH + 20.0, rect.top()),
                    pos2(side.right() - 6.0, rect.bottom()),
                );
                ui.scope_builder(egui::UiBuilder::new().max_rect(nav), |ui| {
                    self.nav(ui, &theme);
                });

                let close_column = 76.0;
                let content_left = side.right() + 40.0;
                let width = (rect.right() - content_left - close_column).clamp(240.0, CONTENT_MAX);
                let content = Rect::from_min_max(
                    pos2(content_left, rect.top()),
                    pos2(content_left + width, rect.bottom()),
                );
                ui.scope_builder(egui::UiBuilder::new().max_rect(content), |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("settings-content")
                        .auto_shrink(false)
                        .show(ui, |ui| {
                            ui.add_space(TOP);
                            ui.label(
                                egui::RichText::new(self.section.title())
                                    .font(semibold(20.0))
                                    .color(theme.text.0),
                            );
                            ui.add_space(20.0);
                            self.section_ui(ui, cx, window);
                            ui.add_space(80.0);
                        });
                });

                let close_center = pos2(content.right() + 21.0 + 18.0, rect.top() + TOP + 18.0);
                if close_button(ui, &theme, close_center) {
                    keep_open = false;
                }
            });
        // Grow from 97 % to 100 % around the overlay's centre.
        let scale = 0.97 + 0.03 * ease;
        let center = rect.center().to_vec2();
        ctx.set_transform_layer(
            area.response.layer_id,
            TSTransform::new(center * (1.0 - scale), scale),
        );
        keep_open
    }

    /// The category list, grouped under small headings.
    fn nav(&mut self, ui: &mut egui::Ui, theme: &Theme) {
        ui.add_space(TOP);
        ui.spacing_mut().item_spacing.y = 2.0;
        let mut group = None;
        for section in SettingsSection::ALL {
            if group != Some(section.group()) {
                if group.is_some() {
                    ui.add_space(8.0);
                    let (line, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
                    ui.painter().rect_filled(
                        line.shrink2(vec2(10.0, 0.0)),
                        0.0,
                        tint(theme.text.0, 0.08),
                    );
                    ui.add_space(8.0);
                }
                if !section.group().is_empty() {
                    ui.horizontal(|ui| {
                        ui.add_space(10.0);
                        ui.label(
                            egui::RichText::new(section.group())
                                .font(semibold(theme.font_size - 3.0))
                                .color(theme.text_muted.0),
                        );
                    });
                    ui.add_space(2.0);
                }
                group = Some(section.group());
            }
            if view_row(
                ui,
                theme,
                section.icon(),
                section.title(),
                section == self.section,
            )
            .clicked()
            {
                self.section = section;
            }
        }
    }

    /// The content of the current section.
    fn section_ui(&mut self, ui: &mut egui::Ui, cx: &mut AppContext, window: &mut WindowPrefs) {
        match self.section {
            SettingsSection::Profile => profile_section(ui, cx),
            SettingsSection::Appearance => {
                let themes = self.themes.get_or_insert_with(|| {
                    cx.store
                        .list()
                        .into_iter()
                        .map(|entry| {
                            let theme = cx.store.load(&entry.id).into_value();
                            (entry, theme)
                        })
                        .collect()
                });
                appearance(ui, cx, themes);
            }
            SettingsSection::ThemeEditor => {
                if theme_editor(ui, cx, &mut self.new_name) {
                    self.themes = None;
                }
            }
            SettingsSection::Window => self.window_section(ui, cx, window),
            SettingsSection::Vault => vault_section(ui, cx),
            SettingsSection::About => about_section(ui, cx.theme),
        }
    }

    /// Title bar, start with the computer, start minimised.
    fn window_section(&mut self, ui: &mut egui::Ui, cx: &mut AppContext, window: &mut WindowPrefs) {
        let theme = cx.theme.clone();
        subheading(ui, &theme, "WINDOW FRAME");
        let mut system = window.config.system_title_bar;
        if toggle_row(
            ui,
            &theme,
            "Use the system title bar",
            "Show your operating system's window frame instead of Pecchi's own title bar.",
            &mut system,
            true,
        ) {
            window.config.system_title_bar = system;
            *window.changed = true;
        }

        ui.add_space(24.0);
        subheading(ui, &theme, "STARTING UP");
        let state = self
            .autostart_on
            .get_or_insert_with(|| match window.exe {
                Some(_) => window.autostart.is_enabled(),
                None => Err("Pecchi couldn't find its own program file".into()),
            })
            .clone();
        let mut on = *state.as_ref().unwrap_or(&false);
        if toggle_row(
            ui,
            &theme,
            "Start Pecchi when my computer starts",
            "Pecchi opens by itself when you log in.",
            &mut on,
            state.is_ok(),
        ) && let Some(exe) = window.exe
        {
            match autostart::set(window.autostart, window.config, on, exe) {
                Ok(()) => {
                    self.autostart_on = Some(Ok(on));
                    *window.changed = true;
                }
                Err(e) => {
                    cx.notices.push(
                        NoticeKind::Error,
                        format!("Couldn't change starting with your computer: {e}"),
                    );
                    self.autostart_on = None; // ask the OS again
                }
            }
        }
        if let Err(e) = &state {
            ui.label(
                egui::RichText::new(format!("Not available: {e}"))
                    .small()
                    .color(theme.danger_color()),
            );
        }
        let mut minimized = window.config.start_minimized;
        if toggle_row(
            ui,
            &theme,
            "Start minimised",
            "When Pecchi starts with your computer, keep it in the taskbar instead of opening the window.",
            &mut minimized,
            on,
        ) {
            window.config.start_minimized = minimized;
            *window.changed = true;
        }
    }
}

/// A setting with a title, a muted description and a switch on the right,
/// with a divider under it. Returns `true` when switched.
fn toggle_row(
    ui: &mut egui::Ui,
    theme: &Theme,
    title: &str,
    description: &str,
    on: &mut bool,
    enabled: bool,
) -> bool {
    let mut changed = false;
    ui.add_enabled_ui(enabled, |ui| {
        ui.horizontal(|ui| {
            let text_width = (ui.available_width() - 56.0).max(100.0);
            ui.vertical(|ui| {
                ui.set_width(text_width);
                ui.label(
                    egui::RichText::new(title)
                        .font(semibold(theme.font_size + 1.0))
                        .color(theme.text.0),
                );
                ui.add(
                    egui::Label::new(egui::RichText::new(description).color(theme.text_muted.0))
                        .wrap(),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                changed = toggle_switch(ui, theme, on).changed();
            });
        });
    });
    ui.add_space(12.0);
    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter()
        .rect_filled(line, 0.0, tint(theme.text.0, 0.08));
    ui.add_space(12.0);
    changed
}

/// The round close button with "ESC" under it. Returns `true` when clicked.
fn close_button(ui: &mut egui::Ui, theme: &Theme, center: egui::Pos2) -> bool {
    let rect = Rect::from_center_size(center, vec2(36.0, 36.0));
    let response = ui
        .interact(rect, ui.scope_id().with("settings-close"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Close settings"));
    let hovered = response.hovered();
    let painter = ui.painter();
    let color = if hovered {
        theme.text.0
    } else {
        theme.text_muted.0
    };
    if hovered {
        painter.circle_filled(center, 18.0, tint(theme.text.0, 0.08));
    }
    painter.circle_stroke(center, 17.0, Stroke::new(2.0, color));
    painter.text(
        center,
        Align2::CENTER_CENTER,
        icon::X,
        icon_font(18.0),
        color,
    );
    painter.text(
        center + vec2(0.0, 30.0),
        Align2::CENTER_CENTER,
        "ESC",
        semibold(12.0),
        theme.text_muted.0,
    );
    response.clicked()
}

/// Where the vault is, and a button to open it.
fn vault_section(ui: &mut egui::Ui, cx: &mut AppContext) {
    let theme = cx.theme.clone();
    subheading(ui, &theme, "YOUR VAULT");
    ui.label(
        egui::RichText::new(
            "Everything Pecchi saves is plain files in this folder: settings, your profile and themes.",
        )
        .color(theme.text_muted.0),
    );
    ui.add_space(8.0);
    egui::Frame::new()
        .fill(theme.rail_color())
        .corner_radius(6)
        .inner_margin(egui::Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                egui::RichText::new(cx.vault.root().display().to_string())
                    .monospace()
                    .color(theme.text.0),
            );
        });
    ui.add_space(8.0);
    if ui
        .button(icon_text(icon::FOLDER_OPEN, "Open folder", theme.font_size))
        .clicked()
        && let Err(e) = open_in_file_manager(cx.vault.root())
    {
        cx.notices.push(
            NoticeKind::Error,
            format!("Couldn't open {}: {e}", cx.vault.root().display()),
        );
    }
}

/// The mark, the version, a promise and the keyboard shortcuts.
fn about_section(ui: &mut egui::Ui, theme: &Theme) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::hover());
        logo::paint_mark(ui.painter(), rect, theme.accent.0, theme.accent_text.0);
        ui.add_space(8.0);
        ui.vertical(|ui| {
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new("Pecchi")
                    .font(semibold(24.0))
                    .color(theme.text.0),
            );
            ui.label(
                egui::RichText::new(format!("Version {}", crate::update::display_version()))
                    .color(theme.text_muted.0),
            );
        });
    });
    ui.add_space(16.0);
    ui.label(
        egui::RichText::new("Your files stay on this PC. No account, no cloud, open source.")
            .color(theme.text.0),
    );
    ui.add_space(24.0);
    subheading(ui, theme, "KEYBOARD SHORTCUTS");
    let rows: [(&[&str], &str); 3] = [
        (&["Ctrl", "K"], "Jump anywhere (quick switcher)"),
        (&["Ctrl", ","], "Open Settings"),
        (&["Esc"], "Close what is on top"),
    ];
    egui::Grid::new("about-shortcuts")
        .num_columns(2)
        .spacing([16.0, 8.0])
        .show(ui, |ui| {
            for (keys, what) in rows {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for key in keys {
                        kbd(ui, theme, key);
                    }
                });
                ui.label(egui::RichText::new(what).color(mix(
                    theme.text.0,
                    theme.text_muted.0,
                    0.3,
                )));
                ui.end_row();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_sections_grouped_in_order() {
        let grouped: Vec<(&str, &str)> = SettingsSection::ALL
            .iter()
            .map(|s| (s.group(), s.title()))
            .collect();
        assert_eq!(
            grouped,
            [
                ("USER SETTINGS", "My profile"),
                ("APP SETTINGS", "Appearance"),
                ("APP SETTINGS", "Theme editor"),
                ("APP SETTINGS", "Window"),
                ("APP SETTINGS", "Vault"),
                ("", "About"),
            ]
        );
    }
}
