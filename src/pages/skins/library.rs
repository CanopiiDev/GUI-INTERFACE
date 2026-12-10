//! The Library and Templates views: a grid of cards, each with the skin
//! shown in 3D (a small still of the player) and its name. A click opens
//! the skin in the editor; a template starts a new skin; a PNG that was
//! dropped into the folder can be imported.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use eframe::egui::{
    self, ColorImage, Frame, Margin, Rect, RichText, Sense, TextureHandle, TextureOptions, vec2,
};
use egui_phosphor::regular as icon;

use super::editor::{Editor, label};
use super::{EDITOR_VIEW, canvas};
use crate::notices::NoticeKind;
use crate::pages::{AppContext, Location, PageId};
use crate::shell::widgets::empty_message;
use crate::skin::layout::Model;
use crate::skin::session::Session;
use crate::skin::store::{self, SkinEntry};
use crate::skin::templates;
use crate::skin::view3d::{self, Camera, Visibility};
use crate::theme::Theme;

/// Which folder a view lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shelf {
    Skins,
    Templates,
}

/// How long a folder listing is reused before the folder is read again.
const RELIST: Duration = Duration::from_secs(2);
/// A card's size.
const CARD: egui::Vec2 = vec2(172.0, 210.0);

/// A skin's thumbnail texture, and the file time it was made from.
struct Thumb {
    stamp: Option<SystemTime>,
    tex: TextureHandle,
    model: Model,
}

/// What a card asked for.
enum Action {
    Open(PathBuf),
    Import(PathBuf),
    FromTemplate(PathBuf),
}

/// The views' state: the last listings and the thumbnails.
#[derive(Default)]
pub struct Library {
    listed: HashMap<PathBuf, (Instant, Vec<SkinEntry>)>,
    thumbs: HashMap<PathBuf, Thumb>,
}

impl Library {
    /// Draws `shelf`; opening something switches to the editor.
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        cx: &mut AppContext,
        editor: &mut Editor,
        shelf: Shelf,
    ) {
        // Unsaved edits go to disk first, so the cards show them.
        editor.save_now(cx.notices);
        let skins = store::skins_dir(cx.vault);
        let templates_dir = store::templates_dir(cx.vault);
        let dir = match shelf {
            Shelf::Skins => skins.clone(),
            Shelf::Templates => {
                if let Err(e) = templates::ensure_builtin(&templates_dir) {
                    cx.notices.push(
                        NoticeKind::Error,
                        format!("Couldn't write the built-in templates: {e}"),
                    );
                }
                templates_dir.clone()
            }
        };
        let entries = self.entries(&dir);
        let mut action = None;
        // Buttons along the top.
        ui.horizontal(|ui| match shelf {
            Shelf::Skins => {
                if ui.button(label(icon::FILE_PLUS, "New skin")).clicked() {
                    editor.open(
                        Session::new_empty(&skins, Model::Classic).map_err(|e| e.to_string()),
                        cx.notices,
                    );
                    go_to_editor(cx);
                }
                if ui.button(label(icon::FOLDER_OPEN, "Open PNG…")).clicked()
                    && let Some(png) = rfd::FileDialog::new()
                        .add_filter("Minecraft skin", &["png"])
                        .pick_file()
                {
                    action = Some(Action::Import(png));
                }
            }
            Shelf::Templates => {
                ui.label(
                    RichText::new("Make your own with File → Save as template… in the editor.")
                        .weak(),
                );
            }
        });
        ui.add_space(12.0);
        if entries.is_empty() {
            empty_message(
                ui,
                cx.theme,
                icon::USER_SQUARE,
                "No skins yet",
                "Skins you make in the editor show up here.",
            );
        }
        let grid = egui::Layout::left_to_right(egui::Align::Min).with_main_wrap(true);
        ui.with_layout(grid, |ui| {
            ui.spacing_mut().item_spacing = vec2(12.0, 12.0);
            for entry in &entries {
                if let Some(a) = self.card(ui, cx.theme, entry, shelf) {
                    action = Some(a);
                }
            }
        });
        if let Some(a) = action {
            self.run(a, cx, editor, &skins);
        }
    }

    /// The entries of `dir`, read again at most every [`RELIST`].
    fn entries(&mut self, dir: &Path) -> Vec<SkinEntry> {
        let now = Instant::now();
        match self.listed.get(dir) {
            Some((at, list)) if now.duration_since(*at) < RELIST => list.clone(),
            _ => {
                let list = store::list(dir);
                self.listed.insert(dir.to_path_buf(), (now, list.clone()));
                list
            }
        }
    }

    /// One card; returns what it asked for.
    fn card(
        &mut self,
        ui: &mut egui::Ui,
        theme: &Theme,
        entry: &SkinEntry,
        shelf: Shelf,
    ) -> Option<Action> {
        let mut action = None;
        let frame = Frame::new()
            .fill(crate::theme::apply::panel_fill(theme))
            .stroke(egui::Stroke::new(1.0, theme.border.0))
            .corner_radius(theme.rounding)
            .inner_margin(Margin::same(8));
        // A fixed-size, top-down box, whatever layout the grid uses.
        let layout = egui::Layout::top_down(egui::Align::Min);
        let r = ui
            .allocate_ui_with_layout(CARD, layout, |ui| {
                frame
                    .show(ui, |ui| {
                        ui.set_width(CARD.x - 16.0);
                        let (rect, _) =
                            ui.allocate_exact_size(vec2(CARD.x - 16.0, 140.0), Sense::hover());
                        self.thumbnail(ui, theme, entry, rect);
                        ui.add(egui::Label::new(RichText::new(&entry.name).strong()).truncate());
                        match (shelf, &entry.dir, &entry.loose_png) {
                            (_, None, Some(png)) => {
                                if ui
                                    .small_button(label(icon::DOWNLOAD_SIMPLE, "Import"))
                                    .clicked()
                                {
                                    action = Some(Action::Import(png.clone()));
                                }
                            }
                            (Shelf::Templates, Some(dir), _) => {
                                if ui
                                    .small_button(label(icon::FILE_PLUS, "Use template"))
                                    .clicked()
                                {
                                    action = Some(Action::FromTemplate(dir.clone()));
                                }
                            }
                            _ => {
                                ui.label(RichText::new("Click to edit").weak().small());
                            }
                        }
                    })
                    .inner
            })
            .response;
        // A click anywhere on a skin's card opens it.
        if shelf == Shelf::Skins
            && let Some(dir) = &entry.dir
            && ui
                .interact(r.rect, r.id.with("open"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
        {
            action = Some(Action::Open(dir.clone()));
        }
        action
    }

    /// The player in `rect`, from the cached texture (made again when the
    /// skin's file changed).
    fn thumbnail(&mut self, ui: &egui::Ui, theme: &Theme, entry: &SkinEntry, rect: Rect) {
        let file = entry
            .dir
            .as_ref()
            .map(|d| d.join("skin.png"))
            .or_else(|| entry.loose_png.clone());
        let Some(file) = file else { return };
        let stamp = std::fs::metadata(&file).and_then(|m| m.modified()).ok();
        let fresh = self.thumbs.get(&file).is_some_and(|t| t.stamp == stamp);
        if !fresh {
            match store::preview(entry) {
                Ok((img, model)) => {
                    // The ghost shows the player's shape on an empty skin.
                    let img = canvas::ghosted(&img, model);
                    let image = ColorImage::from_rgba_unmultiplied(
                        [img.width() as usize, img.height() as usize],
                        img.as_raw(),
                    );
                    let tex = ui.ctx().load_texture(
                        format!("skin thumb {}", file.display()),
                        image,
                        TextureOptions::NEAREST,
                    );
                    self.thumbs
                        .insert(file.clone(), Thumb { stamp, tex, model });
                }
                Err(_) => {
                    self.thumbs.remove(&file);
                }
            }
        }
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 4.0, canvas::view_fill(theme));
        match self.thumbs.get(&file) {
            Some(t) => {
                painter.add(egui::Shape::mesh(view3d::mesh(
                    t.model,
                    t.tex.id(),
                    rect,
                    &Camera::default(),
                    &Visibility::default(),
                    view3d::Lighting::default(),
                )));
            }
            None => {
                painter.text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "Can't read this skin",
                    egui::FontId::proportional(11.0),
                    theme.text_muted.0,
                );
            }
        }
    }

    /// Does what a card asked for.
    fn run(&mut self, action: Action, cx: &mut AppContext, editor: &mut Editor, skins: &Path) {
        let opened = match action {
            Action::Open(dir) => {
                if editor.open_folder(&dir, cx.notices) {
                    go_to_editor(cx);
                }
                return;
            }
            Action::Import(png) => Session::import(skins, &png),
            Action::FromTemplate(dir) => Session::from_template(skins, &dir),
        };
        let ok = opened.is_ok();
        editor.open(opened, cx.notices);
        // A new skin folder appears right away.
        self.listed.clear();
        if ok {
            go_to_editor(cx);
        }
    }
}

/// Switches to the editor view.
fn go_to_editor(cx: &mut AppContext) {
    *cx.navigate = Some(Location {
        page: PageId::Skins,
        view: EDITOR_VIEW,
    });
}
