//! The screen shown when Pecchi has no vault yet: pick a folder and a name.

use crate::shell::widgets::{card_frame, icon_text};
use crate::theme::Theme;
use crate::theme::apply::semibold;
use eframe::egui::{self, RichText};
use egui_phosphor::regular as icon;
use std::path::PathBuf;

/// State of the first-run screen.
#[derive(Default)]
pub struct FirstRun {
    /// The folder the user picked.
    folder: Option<PathBuf>,
    /// The name the user typed.
    name: String,
    /// Why opening the folder failed last time, shown under the button.
    pub error: Option<String>,
}

impl FirstRun {
    /// Draws the screen. Returns the chosen folder and name once the user
    /// presses Start.
    pub fn ui(&mut self, ui: &mut egui::Ui, theme: &Theme) -> Option<(PathBuf, String)> {
        let mut start = None;
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() * 0.15).max(24.0));
            ui.set_max_width(520.0);
            card_frame(theme).show(ui, |ui| {
                ui.set_width(480.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new("Welcome to Pecchi").font(semibold(theme.font_size * 1.8)));
                    ui.label(
                        RichText::new("Choose where Pecchi keeps your files. Everything is stored as plain files in this folder, so you can back it up or move it like any other folder.")
                            .color(theme.text_muted.0),
                    );
                    ui.add_space(theme.spacing);
                    ui.horizontal(|ui| {
                        if ui.button(icon_text(icon::FOLDER_OPEN, "Choose folder…", theme.font_size)).clicked() {
                            if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                                self.folder = Some(folder);
                                self.error = None;
                            }
                        }
                        let shown = self.folder.as_ref().map_or("No folder chosen".into(), |f| f.display().to_string());
                        ui.label(RichText::new(shown).color(theme.text_muted.0));
                    });
                    ui.add_space(theme.spacing);
                    ui.label("What should Pecchi call you?");
                    ui.add(egui::TextEdit::singleline(&mut self.name).hint_text("Your name").desired_width(f32::INFINITY));
                    ui.add_space(theme.spacing);
                    let button = egui::Button::new(RichText::new("Start").color(theme.accent_text.0)).fill(theme.accent.0);
                    if ui.add_enabled(self.folder.is_some(), button).on_disabled_hover_text("Choose a folder first").clicked() {
                        start = self.folder.clone().map(|f| (f, self.name.trim().to_string()));
                    }
                    if let Some(error) = &self.error {
                        ui.colored_label(ui.visuals().error_fg_color, error);
                    }
                });
            });
        });
        start
    }
}
