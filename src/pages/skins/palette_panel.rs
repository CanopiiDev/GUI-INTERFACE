//! Saved palettes in the editor's Palette fold: pick a palette, click a
//! colour to paint with it, add the current colour, make a palette from
//! the skin's colours, or delete one. Every change is saved straight to
//! `<vault>/skins/.palettes/` (see [`crate::skin::palettes`]).
//!
//! ```text
//!  Saved palettes
//!  [ Leather          ▾] 🗑
//!  ■ ■ ■ ■ ■ ■ +
//!  [new palette name ] [From skin]
//! ```

use std::path::{Path, PathBuf};

use eframe::egui::{self, RichText, vec2};
use egui_phosphor::regular as icon;
use image::RgbaImage;

use super::color;
use super::editor::sym;
use crate::skin::palettes::{self, Palette};
use crate::theme::Theme;

// Fixed widths: the side column sizes itself to its content, so widths
// taken from the space left would make it grow every frame.
const PICK_W: f32 = 180.0;
const NAME_W: f32 = 150.0;

/// The saved palettes and what the fold is doing with them.
#[derive(Default)]
pub struct SavedPalettes {
    /// The palette folder the list was read from.
    dir: Option<PathBuf>,
    list: Vec<Palette>,
    /// The palette shown, by index into `list`.
    pick: usize,
    /// The name typed for a new palette.
    new_name: String,
    /// Asking "Delete …?" for the shown palette.
    confirm_delete: bool,
    /// The last save or delete that failed.
    error: Option<String>,
}

impl SavedPalettes {
    /// Reads the palettes of `dir`, unless they were read from it already.
    pub fn open(&mut self, dir: &Path) {
        if self.dir.as_deref() != Some(dir) {
            self.dir = Some(dir.to_path_buf());
            self.reload(None);
        }
    }

    /// Reads the list again and shows palette `name` (or the same index).
    fn reload(&mut self, name: Option<&str>) {
        let Some(dir) = &self.dir else { return };
        self.list = palettes::list(dir);
        if let Some(name) = name
            && let Some(i) = self.list.iter().position(|p| p.name == name)
        {
            self.pick = i;
        }
        self.pick = self.pick.min(self.list.len().saturating_sub(1));
    }

    /// The palette shown, if there is one.
    pub fn current(&self) -> Option<&Palette> {
        self.list.get(self.pick)
    }

    /// Saves `palette` and shows it.
    fn store(&mut self, palette: Palette) {
        let Some(dir) = &self.dir else { return };
        self.error = palettes::save(dir, &palette)
            .err()
            .map(|e| format!("Couldn't save the palette: {e}"));
        self.reload(Some(&palette.name));
    }

    /// A new palette called `name` with the colours of `skin`.
    pub fn create_from(&mut self, name: &str, skin: &RgbaImage) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        let name = self.free_name(name);
        self.store(palettes::from_image(&name, skin));
    }

    /// `name`, or `name 2`, `name 3`, … if a palette already has it. Case
    /// is ignored, as Windows and macOS file names ignore it.
    fn free_name(&self, name: &str) -> String {
        let taken = |n: &str| self.list.iter().any(|p| p.name.eq_ignore_ascii_case(n));
        let mut candidate = name.to_string();
        let mut n = 2;
        while taken(&candidate) {
            candidate = format!("{name} {n}");
            n += 1;
        }
        candidate
    }

    /// Adds `color` to the shown palette.
    pub fn add_color(&mut self, color: [u8; 3]) {
        if let Some(mut p) = self.current().cloned() {
            p.add(color);
            self.store(p);
        }
    }

    /// Removes colour `i` from the shown palette.
    pub fn remove_color(&mut self, i: usize) {
        if let Some(mut p) = self.current().cloned() {
            p.remove(i);
            self.store(p);
        }
    }

    /// Deletes the shown palette.
    pub fn delete_current(&mut self) {
        let (Some(dir), Some(p)) = (&self.dir, self.current()) else {
            return;
        };
        self.error = palettes::delete(dir, &p.name)
            .err()
            .map(|e| format!("Couldn't delete the palette: {e}"));
        self.reload(None);
    }

    /// Draws the fold's saved-palette part. `color` is the brush colour;
    /// `skin` gives the skin's picture when a palette is made from it.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        theme: &Theme,
        color: &mut [u8; 4],
        skin: impl FnOnce() -> Option<RgbaImage>,
    ) {
        ui.label(RichText::new("Saved palettes").weak());
        if !self.list.is_empty() {
            ui.horizontal(|ui| {
                let names: Vec<String> = self.list.iter().map(|p| p.name.clone()).collect();
                egui::ComboBox::from_id_salt("saved-palette")
                    .width(PICK_W)
                    .selected_text(names[self.pick].clone())
                    .show_ui(ui, |ui| {
                        for (i, name) in names.iter().enumerate() {
                            if ui.selectable_label(i == self.pick, name).clicked() {
                                self.pick = i;
                                self.confirm_delete = false;
                            }
                        }
                    });
                if ui
                    .add(egui::Button::new(sym(icon::TRASH, 14.0)).frame(false))
                    .on_hover_text("Delete this palette")
                    .clicked()
                {
                    self.confirm_delete = true;
                }
            });
            if self.confirm_delete {
                ui.horizontal(|ui| {
                    ui.label(format!("Delete “{}”?", self.list[self.pick].name));
                    if ui.button("Delete").clicked() {
                        self.delete_current();
                        self.confirm_delete = false;
                    }
                    if ui.button("Keep").clicked() {
                        self.confirm_delete = false;
                    }
                });
            }
            self.swatches(ui, theme, color);
        }
        // A new palette from the skin's colours.
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.new_name)
                    .hint_text("New palette name")
                    .desired_width(NAME_W),
            );
            let ok = !self.new_name.trim().is_empty();
            if ui
                .add_enabled(ok, egui::Button::new("From skin"))
                .on_hover_text("Save the skin's colours as a palette")
                .clicked()
                && let Some(img) = skin()
            {
                let name = std::mem::take(&mut self.new_name);
                self.create_from(&name, &img);
            }
        });
        if let Some(e) = &self.error {
            ui.label(RichText::new(e).color(theme.danger_color()));
        }
    }

    /// The shown palette's colours, and a button to add the brush colour.
    fn swatches(&mut self, ui: &mut egui::Ui, theme: &Theme, color: &mut [u8; 4]) {
        let Some(p) = self.current().cloned() else {
            return;
        };
        let (mut add, mut remove) = (false, None);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
            for (i, &[r, g, b]) in p.colors.iter().enumerate() {
                let c = [r, g, b, 255];
                let resp = color::swatch(ui, theme, c, c == *color);
                if resp.clicked() {
                    *color = c;
                }
                resp.context_menu(|ui| {
                    if ui.button("Remove from palette").clicked() {
                        remove = Some(i);
                        ui.close();
                    }
                });
            }
            if ui
                .add(egui::Button::new(sym(icon::PLUS, 14.0)).min_size(vec2(20.0, 20.0)))
                .on_hover_text("Add the current colour to this palette")
                .clicked()
            {
                add = true;
            }
        });
        if add {
            self.add_color([color[0], color[1], color[2]]);
        }
        if let Some(i) = remove {
            self.remove_color(i);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn a_new_palette_never_replaces_one_of_the_same_name() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = palettes::dir(tmp.path());
        let mut panel = SavedPalettes::default();
        panel.open(&dir);
        let mut skin = RgbaImage::new(64, 64);
        skin.put_pixel(0, 0, Rgba([9, 8, 7, 255]));
        panel.create_from("Mine", &skin);
        panel.add_color([1, 1, 1]);
        panel.create_from("Mine", &skin);
        panel.create_from("mine", &skin);
        let names: Vec<String> = palettes::list(&dir).into_iter().map(|p| p.name).collect();
        assert_eq!(names, vec!["Mine", "Mine 2", "mine 3"]);
        assert_eq!(
            palettes::list(&dir)[0].colors.len(),
            2,
            "the first kept its colours"
        );
        assert_eq!(
            panel.current().unwrap().name,
            "mine 3",
            "the new one is shown"
        );
    }

    #[test]
    fn panel_creates_edits_and_deletes_palettes() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = palettes::dir(tmp.path());
        let mut panel = SavedPalettes::default();
        panel.open(&dir);
        assert!(panel.current().is_none());

        let mut skin = RgbaImage::new(64, 64);
        skin.put_pixel(0, 0, Rgba([9, 8, 7, 255]));
        panel.create_from("  ", &skin);
        assert!(panel.current().is_none(), "no nameless palettes");
        panel.create_from("Mine", &skin);
        assert_eq!(panel.current().unwrap().colors, vec![[9, 8, 7]]);

        panel.add_color([1, 2, 3]);
        panel.remove_color(0);
        assert_eq!(panel.current().unwrap().colors, vec![[1, 2, 3]]);
        // It's on disk, not only in the panel.
        assert_eq!(palettes::list(&dir)[0].colors, vec![[1, 2, 3]]);

        panel.delete_current();
        assert!(panel.current().is_none());
        assert!(palettes::list(&dir).is_empty());
        assert!(panel.error.is_none());
    }
}
