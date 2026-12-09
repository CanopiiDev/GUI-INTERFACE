//! "Settings & themes": choose which theme dark and light mode use, edit the
//! active theme live, and manage theme folders.
//!
//! Every edit changes `cx.theme` directly, so the window updates while you
//! drag a slider; the app saves the theme ~0.5 s after the last change.

use crate::notices::NoticeKind;
use crate::os::open_in_file_manager;
use crate::pages::{Action, AppContext, Page, PageId};
use crate::settings::ThemeMode;
use crate::shell::widgets::{card_frame, icon_text};
use crate::theme::HexColor;
use crate::theme::apply::semibold;
use crate::theme::store::ThemeEntry;
use eframe::egui::{self, RichText, color_picker::Alpha};
use egui_phosphor::regular as icon;

/// The Settings & themes page.
#[derive(Default)]
pub struct SettingsPage {
    /// Theme folders found on disk; `None` = read them again next frame.
    themes: Option<Vec<ThemeEntry>>,
    /// Name typed into "Save as new theme".
    new_name: String,
}

impl Page for SettingsPage {
    fn id(&self) -> PageId {
        PageId::Settings
    }
    fn title(&self) -> &str {
        "Settings & themes"
    }
    fn icon(&self) -> &'static str {
        icon::GEAR
    }
    fn in_sidebar(&self) -> bool {
        false
    }

    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut AppContext) {
        let themes = self.themes.get_or_insert_with(|| cx.store.list()).clone();
        let heading = semibold(cx.theme.font_size * 1.8);
        ui.label(RichText::new("Settings & themes").font(heading));
        ui.add_space(cx.theme.spacing);

        section(ui, cx, "Which theme to use", |ui, cx| {
            theme_choice(ui, cx, &themes)
        });
        let title = format!("Edit \"{}\"", cx.theme.name);
        section(ui, cx, &title, theme_editor);
        let refresh = section(ui, cx, "Theme files", |ui, cx| {
            theme_files(ui, cx, &mut self.new_name)
        });
        if refresh {
            self.themes = None; // a theme was added: re-read the list
        }
        section(ui, cx, "Vault", |ui, cx| {
            ui.label(format!(
                "Your files are kept in {}",
                cx.vault.root().display()
            ));
            if ui
                .button(icon_text(
                    icon::FOLDER_OPEN,
                    "Open vault folder",
                    cx.theme.font_size,
                ))
                .clicked()
            {
                open_folder(cx, cx.vault.root().to_path_buf());
            }
            false
        });
    }
}

/// A titled card. Returns what `body` returns.
fn section(
    ui: &mut egui::Ui,
    cx: &mut AppContext,
    title: &str,
    body: impl FnOnce(&mut egui::Ui, &mut AppContext) -> bool,
) -> bool {
    let theme = cx.theme.clone();
    let result = card_frame(&theme)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.vertical(|ui| {
                ui.label(RichText::new(title).font(semibold(theme.font_size + 2.0)));
                ui.add_space(theme.spacing * 0.5);
                body(ui, cx)
            })
            .inner
        })
        .inner;
    ui.add_space(theme.spacing * 2.0);
    result
}

/// Pickers for the dark-mode and light-mode theme, plus the current mode.
fn theme_choice(ui: &mut egui::Ui, cx: &mut AppContext, themes: &[ThemeEntry]) -> bool {
    egui::Grid::new("theme-choice")
        .num_columns(2)
        .spacing([16.0, 8.0])
        .show(ui, |ui| {
            ui.label("Mode");
            ui.horizontal(|ui| {
                for (mode, label) in [(ThemeMode::Dark, "Dark"), (ThemeMode::Light, "Light")] {
                    if ui
                        .selectable_label(cx.settings.mode == mode, label)
                        .clicked()
                        && cx.settings.mode != mode
                    {
                        cx.settings.mode = mode;
                        cx.dirty.settings = true;
                    }
                }
            });
            ui.end_row();

            ui.label("Theme in dark mode");
            if theme_combo(ui, "dark-theme", &mut cx.settings.dark_theme, themes) {
                cx.dirty.settings = true;
            }
            ui.end_row();

            ui.label("Theme in light mode");
            if theme_combo(ui, "light-theme", &mut cx.settings.light_theme, themes) {
                cx.dirty.settings = true;
            }
            ui.end_row();
        });
    false
}

/// A drop-down of all themes. Returns `true` when the choice changed.
fn theme_combo(ui: &mut egui::Ui, id: &str, selected: &mut String, themes: &[ThemeEntry]) -> bool {
    let shown = themes
        .iter()
        .find(|t| &t.id == selected)
        .map_or(selected.as_str(), |t| t.name.as_str())
        .to_string();
    let mut changed = false;
    egui::ComboBox::from_id_salt(id)
        .selected_text(shown)
        .width(220.0)
        .show_ui(ui, |ui| {
            for t in themes {
                if ui.selectable_label(*selected == t.id, &t.name).clicked() && *selected != t.id {
                    *selected = t.id.clone();
                    changed = true;
                }
            }
        });
    changed
}

/// Live editor for every value of the active theme.
fn theme_editor(ui: &mut egui::Ui, cx: &mut AppContext) -> bool {
    let mut changed = false;
    egui::Grid::new("theme-editor")
        .num_columns(2)
        .spacing([16.0, 8.0])
        .show(ui, |ui| {
            ui.label("Name");
            changed |= ui.text_edit_singleline(&mut cx.theme.name).changed();
            ui.end_row();

            ui.label("Dark theme");
            changed |= ui
                .checkbox(&mut cx.theme.is_dark, "Use dark base style")
                .on_hover_text("Affects how egui shades built-in controls")
                .changed();
            ui.end_row();

            let t = &mut *cx.theme;
            for (label, color, alpha) in [
                ("Background", &mut t.background, Alpha::Opaque),
                ("Panels", &mut t.panel, Alpha::Opaque),
                ("Text", &mut t.text, Alpha::Opaque),
                ("Muted text", &mut t.text_muted, Alpha::Opaque),
                ("Accent", &mut t.accent, Alpha::Opaque),
                ("Text on accent", &mut t.accent_text, Alpha::Opaque),
                ("Borders", &mut t.border, Alpha::OnlyBlend),
            ] {
                ui.label(label);
                changed |= color_row(ui, color, alpha);
                ui.end_row();
            }

            // Optional colours: "Auto" derives them from the ones above, so
            // a theme only needs the basics; untick it to pick your own.
            let derived = [
                t.rail_color(),
                t.sidebar_color(),
                t.main_color(),
                t.danger_color(),
                t.success_color(),
            ];
            let optional = [
                ("Icon rail", &mut t.rail),
                ("Sidebar", &mut t.sidebar),
                ("Main area", &mut t.main),
                ("Danger", &mut t.danger),
                ("Success", &mut t.success),
            ];
            for ((label, slot), auto_value) in optional.into_iter().zip(derived) {
                ui.label(label);
                ui.horizontal(|ui| {
                    let mut auto = slot.is_none();
                    if ui
                        .checkbox(&mut auto, "Auto")
                        .on_hover_text("Work this colour out from the panel and accent colours")
                        .changed()
                    {
                        *slot = (!auto).then_some(HexColor(auto_value));
                        changed = true;
                    }
                    if let Some(color) = slot {
                        changed |= color_row(ui, color, Alpha::Opaque);
                    }
                });
                ui.end_row();
            }

            ui.label("Panel opacity");
            changed |= ui
                .add(egui::Slider::new(&mut t.panel_opacity, 0.0..=1.0).step_by(0.01))
                .on_hover_text("How much of the background shows through panels")
                .changed();
            ui.end_row();
            ui.label("Corner rounding");
            changed |= ui
                .add(egui::Slider::new(&mut t.rounding, 0.0..=24.0).step_by(1.0))
                .changed();
            ui.end_row();
            ui.label("Text size");
            changed |= ui
                .add(egui::Slider::new(&mut t.font_size, 10.0..=24.0).step_by(0.5))
                .changed();
            ui.end_row();
            ui.label("Spacing");
            changed |= ui
                .add(egui::Slider::new(&mut t.spacing, 2.0..=24.0).step_by(1.0))
                .changed();
            ui.end_row();
        });

    ui.add_space(cx.theme.spacing);
    changed |= file_setting(
        ui,
        cx,
        "Background image",
        &["png", "jpg", "jpeg", "webp"],
        "background",
        |t| &mut t.background_image,
    );
    changed |= file_setting(ui, cx, "Font", &["ttf", "otf"], "font", |t| &mut t.font);

    if changed {
        cx.dirty.theme = true;
    }
    false
}

/// A colour button plus its hex code (which can be typed into).
fn color_row(ui: &mut egui::Ui, color: &mut HexColor, alpha: Alpha) -> bool {
    ui.horizontal(|ui| {
        let mut changed =
            egui::color_picker::color_edit_button_srgba(ui, &mut color.0, alpha).changed();
        // The hex text is kept in egui's memory while typing, so a half-typed
        // code doesn't reset; it is applied once it parses.
        let id = ui.scope_id().with("hex");
        let mut text = ui
            .data_mut(|d| d.get_temp::<String>(id))
            .unwrap_or_else(|| color.to_hex());
        let response = ui.add(
            egui::TextEdit::singleline(&mut text)
                .desired_width(100.0)
                .font(egui::TextStyle::Monospace),
        );
        if response.changed()
            && let Ok(parsed) = HexColor::parse(text.trim())
        {
            *color = parsed;
            changed = true;
        }
        if response.has_focus() {
            ui.data_mut(|d| d.insert_temp(id, text));
        } else {
            ui.data_mut(|d| d.remove::<String>(id));
        }
        changed
    })
    .inner
}

/// "Choose…" / "Remove" for a file stored in the theme folder
/// (background image or font). Returns `true` when it changed.
fn file_setting(
    ui: &mut egui::Ui,
    cx: &mut AppContext,
    label: &str,
    extensions: &[&str],
    stem: &str,
    field: impl Fn(&mut crate::theme::Theme) -> &mut Option<String>,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(format!("{label}:"));
        let current = field(cx.theme).clone();
        ui.label(RichText::new(current.as_deref().unwrap_or("none")).color(cx.theme.text_muted.0));
        if ui.button("Choose…").clicked()
            && let Some(src) = rfd::FileDialog::new()
                .add_filter(label, extensions)
                .pick_file()
        {
            match cx
                .store
                .import_file(cx.theme_id, &src, stem, current.as_deref())
            {
                Ok(name) => {
                    *field(cx.theme) = Some(name);
                    changed = true;
                }
                Err(e) => cx.notices.push(
                    NoticeKind::Error,
                    format!("Couldn't copy {}: {e}", src.display()),
                ),
            }
        }
        if current.is_some() && ui.button("Remove").clicked() {
            *field(cx.theme) = None;
            changed = true;
        }
    });
    changed
}

/// Save as new / duplicate / reset / open folder. Returns `true` when a
/// theme was added (so the list must be re-read).
fn theme_files(ui: &mut egui::Ui, cx: &mut AppContext, new_name: &mut String) -> bool {
    let mut added = false;
    let help = "Each theme is a folder. To share one, copy its folder; \
                to install one, put the folder in the themes folder.";
    ui.label(RichText::new(help).color(cx.theme.text_muted.0));
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(new_name)
                .hint_text("New theme name")
                .desired_width(200.0),
        );
        let ok = !new_name.trim().is_empty();
        if ui
            .add_enabled(ok, egui::Button::new("Save as new theme"))
            .clicked()
        {
            cx.actions
                .push(Action::SaveThemeAs(new_name.trim().to_string()));
            new_name.clear();
            added = true;
        }
    });
    ui.horizontal(|ui| {
        if ui
            .button(icon_text(icon::COPY, "Duplicate", cx.theme.font_size))
            .clicked()
        {
            cx.actions.push(Action::DuplicateTheme);
            added = true;
        }
        let builtin = crate::theme::store::is_builtin(cx.theme_id);
        if ui
            .add_enabled(builtin, egui::Button::new("Reset to default"))
            .on_disabled_hover_text("Only the built-in Dark and Light themes can be reset")
            .clicked()
        {
            cx.actions.push(Action::ResetTheme);
        }
        if ui
            .button(icon_text(
                icon::FOLDER_OPEN,
                "Open themes folder",
                cx.theme.font_size,
            ))
            .clicked()
        {
            open_folder(cx, cx.store.dir().to_path_buf());
        }
        if ui.button("Reload list").clicked() {
            added = true;
        }
    });
    added
}

/// Opens a folder in the file manager, reporting failures as a notice.
fn open_folder(cx: &mut AppContext, path: std::path::PathBuf) {
    if let Err(e) = open_in_file_manager(&path) {
        cx.notices.push(
            NoticeKind::Error,
            format!("Couldn't open {}: {e}", path.display()),
        );
    }
}
