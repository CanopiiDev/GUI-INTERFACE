//! The skin editor screen, laid out like Blockbench's Paint mode in
//! Pecchi's style:
//!
//! ```text
//! ┌ File  Edit │ Classic Slim │ ↶ ↷ ……………………………………………… name  [Export] ┐
//! ├ ✎ ⌫ ◧ ⊙ ╱ ⁘ ☀ ☾ │ Size ── │ Mirror ………………………………………………………… ┤  tool bar
//! │ UV (2D texture) │ Front Back Right Left Top ⟲    3D 2D │ Colour      │
//! │                 │                                     │             │
//! │ Outliner        │        3D player on a grid floor    │ Palette     │
//! │  👁 Head …      │                                     │ (layers,    │
//! │                 │ Head · front · 9, 9          100 %  │ auto-shade) │
//! └─────────────────┴─────────────────────────────────────┴─────────────┘
//! ```
//!
//! The big viewport shows the 3D player (or the flat texture), the left
//! panel the other one, and both can be painted on. The side panels can
//! be resized by dragging their edges.
//!
//! All changes go through [`Session::edit`], so each one is a single undo
//! step and autosave picks it up.

use std::path::{Path, PathBuf};
use std::time::Instant;

use eframe::egui::{
    self, Color32, ColorImage, Frame, Margin, Pos2, Rect, RichText, Sense, TextureHandle,
    TextureOptions, vec2,
};
use egui_phosphor::regular as icon;
use image::RgbaImage;

use super::canvas;
use super::color::{self, ColorPicker};
use super::layers::LayersPanel;
use super::palette_panel::SavedPalettes;
use super::shade_panel::ShadePanel;
use crate::notices::{NoticeKind, Notices};
use crate::pages::AppContext;
use crate::shell::widgets::{empty_message, icon_text};
use crate::skin::doc::SkinDoc;
use crate::skin::layout::{Face, Model, Part, cuboids, texel_at};
use crate::skin::select::{self, Combine, Selection};
use crate::skin::session::{AUTOSAVE_DELAY, Session};
use crate::skin::tools::{self, Brush, Tool};
use crate::skin::view3d::{self, Camera, ViewAngle, Visibility};
use crate::skin::{palettes, store, templates};
use crate::theme::Theme;
use crate::theme::apply::icon_font;

/// What the big viewport in the middle shows; the left panel shows the
/// other one (Blockbench keeps the flat texture, its "UV" panel, there).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ViewMode {
    #[default]
    ThreeD,
    TwoD,
}

impl ViewMode {
    /// The view the side panel shows.
    pub fn side(self) -> ViewMode {
        match self {
            ViewMode::ThreeD => ViewMode::TwoD,
            ViewMode::TwoD => ViewMode::ThreeD,
        }
    }
}

/// One of the two canvases.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Which {
    TwoD,
    ThreeD,
}

/// A brush stroke (or line) in progress.
#[derive(Clone, Copy, Debug)]
struct Stroke {
    which: Which,
    /// Pointer position at the last sample.
    last: Pos2,
    /// The texel painted last, so a slow drag doesn't paint it twice.
    last_texel: Option<(u32, u32)>,
}

/// A Line, Rectangle or Move drag: where it started and the skin before
/// it (redrawn from on every move, so only the final shape stays).
struct ShapeDrag {
    from: (u32, u32),
    base: SkinDoc,
    /// The selection when a Move started.
    sel: Selection,
}

/// How the Select tool picks texels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SelectMode {
    /// Every texel of the clicked colour on the layer.
    #[default]
    Color,
    /// Drawn around with the mouse.
    Lasso,
    /// The whole block (head, arm, …) clicked.
    Block,
}

/// How a pick combines with the selection: Shift adds, Ctrl takes away.
fn combine_for(mods: egui::Modifiers) -> Combine {
    if mods.shift {
        Combine::Add
    } else if mods.command || mods.ctrl {
        Combine::Subtract
    } else {
        Combine::Replace
    }
}

/// A name prompt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NameDialog {
    SaveAs,
    Rename,
    SaveAsTemplate,
}

/// The editor's state.
#[derive(Default)]
pub struct Editor {
    /// The skin being edited, if any.
    pub session: Option<Session>,
    pub tool: Tool,
    pub brush: Brush,
    pub camera: Camera,
    /// Minecraft's base layer / overlay locked: tools don't paint there.
    pub lock_base: bool,
    pub lock_outer: bool,
    /// The Line / Rectangle / Move drag under way.
    shape: Option<ShapeDrag>,
    /// The 2D view's zoom and pan.
    pub view2d: canvas::View2d,
    pub vis: Visibility,
    pub mode: ViewMode,
    pub grid: bool,
    picker: ColorPicker,
    /// The last colours painted with, newest first.
    pub recent: Vec<[u8; 4]>,
    /// The picture in the textures right now, and the model it was made
    /// for (the 3D ghost depends on the arm width).
    shown: Option<(RgbaImage, Model)>,
    /// The textures need the new `shown`.
    pub needs_upload: bool,
    /// The skin for the 2D view.
    texture: Option<TextureHandle>,
    /// The skin with the ghost under empty texels, for the 3D view.
    texture_3d: Option<TextureHandle>,
    stroke: Option<Stroke>,
    /// The texel under the pointer last frame (from either view), so the
    /// other view can outline it too.
    hover: Option<(u32, u32)>,
    /// The same for this frame, while it is being drawn.
    hover_now: Option<(u32, u32)>,
    /// Left-dragging the 3D background turns the camera.
    orbiting: bool,
    /// The last autosave failed (so the warning isn't repeated each retry).
    save_failing: bool,
    /// The texels the tools may change; empty means all of them.
    pub selection: Selection,
    /// How the Select tool picks.
    pub select_mode: SelectMode,
    /// The lasso being drawn: on which canvas, and its points.
    lasso: Option<(Which, Vec<Pos2>, egui::Modifiers)>,
    /// The texels the HSL shift brush changed in this stroke.
    done: Selection,
    /// Varies the Noise tool from dab to dab.
    seed: u64,
    dialog: Option<(NameDialog, String)>,
    layers: LayersPanel,
    shade: ShadePanel,
    /// The palettes saved in the vault.
    saved: SavedPalettes,
    /// How the 3D view looks.
    pub look: ViewLook,
    /// A menu or other popup was open when this frame began: the click
    /// that closes it must not also paint.
    popup_was_open: bool,
}

/// How the 3D view looks: only the view, never the skin.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ViewLook {
    pub light: view3d::Lighting,
    /// The background colour; `None` is the theme's.
    pub background: Option<[u8; 3]>,
    /// Hide the floor grid.
    pub no_floor: bool,
}

/// The camera angle buttons, with their keys (like Blockbench's numpad
/// keys).
const ANGLES: [(ViewAngle, &str, &str); 6] = [
    (ViewAngle::Front, "Front", "1"),
    (ViewAngle::Back, "Back", "2"),
    (ViewAngle::Right, "Right", "3"),
    (ViewAngle::Left, "Left", "4"),
    (ViewAngle::Top, "Top", "5"),
    (ViewAngle::Bottom, "Bottom", "6"),
];

/// How many recent colours are kept.
const RECENT: usize = 12;

impl Editor {
    /// Recomputes the finished skin; `true` (and an upload pending) when it
    /// differs from what is shown.
    pub fn refresh(&mut self) -> bool {
        let shade = &mut self.shade;
        let img = self.session.as_ref().map(|s| {
            // With the Auto-shade panel open, show its preview (or the skin
            // before, or the bare paint).
            let picture = if shade.open {
                shade.picture(&s.doc)
            } else {
                s.doc.composite()
            };
            (picture, s.doc.model)
        });
        if img == self.shown {
            return false;
        }
        self.shown = img;
        self.needs_upload = true;
        true
    }

    /// Sends a pending picture to the GPU texture.
    fn upload(&mut self, ctx: &egui::Context) {
        if !self.needs_upload {
            return;
        }
        self.needs_upload = false;
        let Some((img, model)) = &self.shown else {
            return;
        };
        let to_image = |img: &RgbaImage| {
            ColorImage::from_rgba_unmultiplied(
                [img.width() as usize, img.height() as usize],
                img.as_raw(),
            )
        };
        let set = |slot: &mut Option<TextureHandle>, name: &str, image: ColorImage| match slot {
            Some(tex) => tex.set(image, TextureOptions::NEAREST),
            None => *slot = Some(ctx.load_texture(name, image, TextureOptions::NEAREST)),
        };
        set(&mut self.texture, "skin", to_image(img));
        set(
            &mut self.texture_3d,
            "skin 3d",
            to_image(&canvas::ghosted(img, *model)),
        );
    }

    /// Saves unsaved changes now.
    pub fn save_now(&mut self, notices: &mut Notices) {
        let now = Instant::now();
        if self
            .session
            .as_ref()
            .is_some_and(|s| s.autosave_in(now).is_some())
        {
            self.store(notices, now);
        }
    }

    /// Saves the open skin. While saving keeps failing, only the first
    /// failure shows a warning.
    fn store(&mut self, notices: &mut Notices, now: Instant) -> bool {
        let Some(s) = &mut self.session else {
            return true;
        };
        match s.autosave(now) {
            Ok(()) => self.save_failing = false,
            Err(e) => {
                if !self.save_failing {
                    notices.push(NoticeKind::Error, format!("Couldn't save the skin: {e}"));
                }
                self.save_failing = true;
            }
        }
        !self.save_failing
    }

    /// Opens the skin in `dir`: saves the open skin first, and keeps it as
    /// it is (undo history too) if `dir` is the skin already open. Returns
    /// whether the skin in `dir` is open now.
    pub fn open_folder(&mut self, dir: &std::path::Path, notices: &mut Notices) -> bool {
        let is_open = |ed: &Editor| ed.session.as_ref().is_some_and(|s| s.dir == dir);
        if !is_open(self) {
            // Save before reading: `dir` may hold what is being edited.
            self.save_now(notices);
            self.open(Session::open(dir), notices);
        }
        is_open(self)
    }

    /// Switches to `opened` (saving the current skin first), or reports why
    /// it couldn't be opened.
    pub fn open(&mut self, opened: Result<Session, String>, notices: &mut Notices) {
        match opened {
            Ok(s) => {
                self.save_now(notices);
                self.session = Some(s);
                self.stroke = None;
                self.shape = None;
                self.lasso = None;
                self.selection = Selection::default();
                self.shade.cancel();
            }
            Err(e) => notices.push(NoticeKind::Error, format!("Couldn't open the skin: {e}")),
        }
    }

    /// Draws the editor.
    pub fn ui(&mut self, ui: &mut egui::Ui, cx: &mut AppContext) {
        let now = Instant::now();
        let skins = store::skins_dir(cx.vault);
        let templates = store::templates_dir(cx.vault);
        self.saved.open(&palettes::dir(&skins));
        // Before anything is drawn: a popup still open now was open last
        // frame, and a click on the canvas only closes it.
        self.popup_was_open = egui::Popup::is_any_open(ui.ctx());
        self.shortcuts(ui, cx.notices, now);
        if self.texture.is_none() || self.shown.is_none() {
            self.refresh();
            self.upload(ui.ctx());
        }
        let bar = Frame::new()
            .inner_margin(Margin::symmetric(12, 6))
            .fill(cx.theme.sidebar_color());
        egui::Panel::top("skin-top-bar")
            .frame(bar)
            .show(ui, |ui| self.top_bar(ui, cx, &skins, &templates, now));
        if self.session.is_none() {
            self.empty(ui, cx, &skins);
            return;
        }
        let tools = Frame::new()
            .inner_margin(Margin::symmetric(12, 4))
            .fill(cx.theme.sidebar_color());
        egui::Panel::top("skin-tool-bar")
            .frame(tools)
            .show(ui, |ui| self.tool_bar(ui));
        let side = Frame::new()
            .inner_margin(Margin::same(10))
            .fill(cx.theme.sidebar_color());
        egui::Panel::left("skin-left")
            .resizable(true)
            .default_size(300.0)
            .size_range(240.0..=560.0)
            .frame(side)
            .show(ui, |ui| self.left_column(ui, cx.theme, now));
        egui::Panel::right("skin-right")
            .resizable(true)
            .default_size(260.0)
            .size_range(240.0..=420.0)
            .frame(side)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink(false)
                    .show(ui, |ui| self.right_column(ui, cx, now));
            });
        egui::CentralPanel::default()
            .frame(Frame::new())
            .show(ui, |ui| self.viewport(ui, cx.theme, now));
        self.hover = self.hover_now.take();
        self.name_dialog(ui.ctx(), cx.notices, &skins, &templates);
        self.autosave(ui.ctx(), cx.notices, now);
        // Show this frame's edits right away; one more frame lets the
        // panel drawn before the edit catch up.
        if self.refresh() {
            ui.ctx().request_repaint();
        }
        self.upload(ui.ctx());
    }

    /// Undo / redo / save keys, when no text field has the keyboard.
    fn shortcuts(&mut self, ui: &mut egui::Ui, notices: &mut Notices, now: Instant) {
        if ui.ctx().memory(|m| m.focused().is_some()) {
            return;
        }
        use egui::{Key, KeyboardShortcut, Modifiers};
        let (redo, undo, redo_y, save) = ui.input_mut(|i| {
            (
                i.consume_shortcut(&KeyboardShortcut::new(
                    Modifiers::COMMAND | Modifiers::SHIFT,
                    Key::Z,
                )),
                i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::Z)),
                i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::Y)),
                i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::S)),
            )
        });
        // Camera angles: 1–6, 0 resets.
        let keys = [
            Key::Num1,
            Key::Num2,
            Key::Num3,
            Key::Num4,
            Key::Num5,
            Key::Num6,
        ];
        for (key, (angle, _, _)) in keys.into_iter().zip(ANGLES) {
            if ui.input_mut(|i| i.consume_key(Modifiers::NONE, key)) {
                self.camera.look(angle);
            }
        }
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Num0)) {
            self.reset_views();
        }
        // + and − zoom the view about its middle.
        let (zoom_in, zoom_out) = ui.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::Plus)
                    || i.consume_key(Modifiers::NONE, Key::Equals),
                i.consume_key(Modifiers::NONE, Key::Minus),
            )
        });
        for (on, factor) in [(zoom_in, 1.25), (zoom_out, 0.8)] {
            if on {
                match self.mode {
                    ViewMode::ThreeD => self.camera.zoom_toward(factor, self.camera.pan),
                    ViewMode::TwoD => self.view2d.zoom_toward(factor, self.view2d.pan),
                }
            }
        }
        // Selection: Ctrl+A all, Ctrl+I invert, Esc none, Delete clears it.
        let (all, invert, none, delete) = ui.input_mut(|i| {
            (
                i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::A)),
                i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::I)),
                i.consume_key(Modifiers::NONE, Key::Escape),
                i.consume_key(Modifiers::NONE, Key::Delete),
            )
        });
        if all {
            self.select_all();
        }
        if invert {
            self.invert_selection();
        }
        if none {
            self.deselect();
        }
        if delete {
            self.delete_selection(now);
        }
        let Some(s) = &mut self.session else { return };
        if undo {
            s.undo(now);
        }
        if redo || redo_y {
            s.redo(now);
        }
        if save && let Err(e) = s.save() {
            notices.push(NoticeKind::Error, format!("Couldn't save the skin: {e}"));
        }
    }

    /// Menus, model, undo/redo, view mode and Export.
    fn top_bar(
        &mut self,
        ui: &mut egui::Ui,
        cx: &mut AppContext,
        skins: &Path,
        templates: &Path,
        now: Instant,
    ) {
        ui.horizontal(|ui| {
            ui.menu_button("File", |ui| {
                self.file_menu(ui, cx.notices, skins, templates)
            });
            let has = self.session.is_some();
            ui.add_enabled_ui(has, |ui| {
                ui.menu_button("Edit", |ui| {
                    let s = self.session.as_mut().expect("menu shown with a skin");
                    if ui
                        .add_enabled(
                            s.can_undo(),
                            egui::Button::new("Undo").shortcut_text("Ctrl+Z"),
                        )
                        .clicked()
                    {
                        s.undo(now);
                    }
                    if ui
                        .add_enabled(
                            s.can_redo(),
                            egui::Button::new("Redo").shortcut_text("Ctrl+Y"),
                        )
                        .clicked()
                    {
                        s.redo(now);
                    }
                    ui.separator();
                    if ui
                        .add(egui::Button::new("Select all").shortcut_text("Ctrl+A"))
                        .clicked()
                    {
                        self.select_all();
                    }
                    if ui
                        .add(egui::Button::new("Invert selection").shortcut_text("Ctrl+I"))
                        .clicked()
                    {
                        self.invert_selection();
                    }
                    let has = !self.selection.is_empty();
                    if ui
                        .add_enabled(has, egui::Button::new("Deselect").shortcut_text("Esc"))
                        .clicked()
                    {
                        self.deselect();
                    }
                    if ui
                        .add_enabled(
                            has,
                            egui::Button::new("Clear selected texels").shortcut_text("Del"),
                        )
                        .clicked()
                    {
                        self.delete_selection(now);
                    }
                });
            });
            let Some(s) = &mut self.session else { return };
            ui.separator();
            // Arm width.
            let mut model = s.doc.model;
            ui.selectable_value(&mut model, Model::Classic, "Classic")
                .on_hover_text("Arms 4 pixels wide");
            ui.selectable_value(&mut model, Model::Slim, "Slim")
                .on_hover_text("Arms 3 pixels wide");
            if model != s.doc.model {
                s.edit(now, |d| d.model = model);
            }
            ui.separator();
            if ui
                .add_enabled(
                    s.can_undo(),
                    egui::Button::new(sym(icon::ARROW_COUNTER_CLOCKWISE, 16.0)),
                )
                .on_hover_text("Undo (Ctrl+Z)")
                .clicked()
            {
                s.undo(now);
            }
            if ui
                .add_enabled(
                    s.can_redo(),
                    egui::Button::new(sym(icon::ARROW_CLOCKWISE, 16.0)),
                )
                .on_hover_text("Redo (Ctrl+Y)")
                .clicked()
            {
                s.redo(now);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mut job = label(icon::EXPORT, "Export PNG");
                for section in &mut job.sections {
                    section.format.color = cx.theme.accent_text.0;
                }
                let export = egui::Button::new(job).fill(cx.theme.accent.0);
                if ui.add(export).clicked() {
                    self.export(cx.notices, None);
                }
                if let Some(s) = &self.session {
                    let saved = if s.autosave_in(now).is_some() {
                        " •"
                    } else {
                        ""
                    };
                    ui.label(RichText::new(format!("{}{saved}", s.doc.name)).strong())
                        .on_hover_text(s.dir.display().to_string());
                }
            });
        });
    }

    /// File ▸ …
    fn file_menu(
        &mut self,
        ui: &mut egui::Ui,
        notices: &mut Notices,
        skins: &Path,
        templates: &Path,
    ) {
        ui.menu_button("New", |ui| {
            if ui.button("Empty skin (Classic arms)").clicked() {
                self.open(
                    Session::new_empty(skins, Model::Classic).map_err(|e| e.to_string()),
                    notices,
                );
                ui.close();
            }
            if ui.button("Empty skin (Slim arms)").clicked() {
                self.open(
                    Session::new_empty(skins, Model::Slim).map_err(|e| e.to_string()),
                    notices,
                );
                ui.close();
            }
            ui.menu_button("From template", |ui| {
                if let Err(e) = templates::ensure_builtin(templates) {
                    notices.push(
                        NoticeKind::Error,
                        format!("Couldn't write the built-in templates: {e}"),
                    );
                }
                let list = store::list(templates);
                if list.is_empty() {
                    ui.label(RichText::new("No templates yet").weak());
                }
                for entry in list {
                    if let Some(dir) = &entry.dir
                        && ui.button(&entry.name).clicked()
                    {
                        self.open(Session::from_template(skins, dir), notices);
                        ui.close();
                    }
                }
            });
        });
        if ui.button("Open PNG…").clicked() {
            ui.close();
            self.open_png(skins, notices);
        }
        ui.separator();
        let has = self.session.is_some();
        if ui
            .add_enabled(has, egui::Button::new("Save").shortcut_text("Ctrl+S"))
            .clicked()
        {
            if let Some(s) = &mut self.session
                && let Err(e) = s.save()
            {
                notices.push(NoticeKind::Error, format!("Couldn't save the skin: {e}"));
            }
            ui.close();
        }
        for (kind, label) in [
            (NameDialog::SaveAs, "Save as…"),
            (NameDialog::Rename, "Rename…"),
            (NameDialog::SaveAsTemplate, "Save as template…"),
        ] {
            if ui.add_enabled(has, egui::Button::new(label)).clicked() {
                let name = self
                    .session
                    .as_ref()
                    .map(|s| s.doc.name.clone())
                    .unwrap_or_default();
                self.dialog = Some((kind, name));
                ui.close();
            }
        }
        ui.separator();
        if ui
            .add_enabled(has, egui::Button::new("Export PNG…"))
            .clicked()
        {
            ui.close();
            self.export(notices, None);
        }
        // The same skin, redrawn for the other arm width.
        let other = match self.session.as_ref().map(|s| s.doc.model) {
            Some(Model::Slim) => Model::Classic,
            _ => Model::Slim,
        };
        let text = match other {
            Model::Classic => "Export as Classic (4 px arms)…",
            Model::Slim => "Export as Slim (3 px arms)…",
        };
        if ui
            .add_enabled(has, egui::Button::new(text))
            .on_hover_text("Converts the arms in the exported PNG; the skin itself stays as it is")
            .clicked()
        {
            ui.close();
            self.export(notices, Some(other));
        }
    }

    /// Asks for a PNG and imports a copy of it.
    fn open_png(&mut self, skins: &Path, notices: &mut Notices) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Minecraft skin", &["png"])
            .pick_file()
        {
            self.open(Session::import(skins, &path), notices);
        }
    }

    /// Asks where to put the finished PNG and writes it, with `model`'s
    /// arms (`None`: the skin's own).
    fn export(&mut self, notices: &mut Notices, model: Option<Model>) {
        let Some(s) = &self.session else { return };
        let model = model.unwrap_or(s.doc.model);
        let name = if model == s.doc.model {
            format!("{}.png", s.doc.name)
        } else {
            format!("{} ({}).png", s.doc.name, model_name(model))
        };
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("PNG", &["png"])
            .set_file_name(name)
            .save_file()
        {
            match store::export_png(&s.doc, &path, model) {
                Ok(()) => notices.push(NoticeKind::Info, format!("Exported {}", path.display())),
                Err(e) => notices.push(NoticeKind::Error, format!("Couldn't export: {e}")),
            }
        }
    }

    /// No skin open: a way to start.
    fn empty(&mut self, ui: &mut egui::Ui, cx: &mut AppContext, skins: &Path) {
        egui::CentralPanel::default()
            .frame(Frame::new())
            .show(ui, |ui| {
                ui.add_space(40.0);
                empty_message(
                    ui,
                    cx.theme,
                    icon::PAINT_BRUSH,
                    "No skin open",
                    "Start a new skin, or open a PNG to edit a copy of it.",
                );
                ui.vertical_centered(|ui| {
                    ui.horizontal(|ui| {
                        let w = 300.0;
                        ui.add_space(((ui.available_width() - w) / 2.0).max(0.0));
                        if ui.button(label(icon::FILE_PLUS, "New skin")).clicked() {
                            self.open(
                                Session::new_empty(skins, Model::Classic)
                                    .map_err(|e| e.to_string()),
                                cx.notices,
                            );
                        }
                        if ui.button(label(icon::FOLDER_OPEN, "Open PNG…")).clicked() {
                            self.open_png(skins, cx.notices);
                        }
                    });
                });
            });
    }

    /// Blockbench-style tool bar: the tools in a row, then the options
    /// of the chosen tool.
    fn tool_bar(&mut self, ui: &mut egui::Ui) {
        let tools = [
            (Tool::Pencil, icon::PENCIL_SIMPLE, "Pencil"),
            (Tool::Eraser, icon::ERASER, "Eraser"),
            (
                Tool::Fill,
                icon::PAINT_BUCKET,
                "Fill (Shift: that colour everywhere on the layer)",
            ),
            (
                Tool::Eyedropper,
                icon::EYEDROPPER,
                "Pick colour (or Alt+click)",
            ),
            (Tool::Noise, icon::DOTS_NINE, "Noise brush"),
            (Tool::Lighten, icon::SUN, "Lighter (hand shading)"),
            (Tool::Darken, icon::MOON, "Darker (hand shading)"),
            (
                Tool::HslShift,
                icon::SLIDERS_HORIZONTAL,
                "HSL shift: change hue, saturation and lightness of what is painted",
            ),
            (
                Tool::Line,
                icon::LINE_SEGMENT,
                "Line: drag from one end to the other (on the 3D model: on one face)",
            ),
            (
                Tool::Rect,
                icon::RECTANGLE,
                "Rectangle: drag from corner to corner (on the 3D model: on one face)",
            ),
            (
                Tool::Select,
                icon::SELECTION,
                "Select (Shift adds, Ctrl takes away; the tools then only paint there)",
            ),
            (
                Tool::Move,
                icon::ARROWS_OUT_CARDINAL,
                "Move the selected pixels of the active layer",
            ),
        ];
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            for (tool, symbol, tip) in tools {
                let b = egui::Button::new(sym(symbol, 17.0))
                    .min_size(vec2(32.0, 28.0))
                    .selected(self.tool == tool);
                if ui.add(b).on_hover_text(tip).clicked() {
                    self.tool = tool;
                }
            }
            ui.add_space(6.0);
            ui.separator();
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.spacing_mut().slider_width = 90.0;
            if self.tool == Tool::Select {
                self.select_options(ui);
                return;
            }
            if self.tool == Tool::Move {
                let text = if self.selection.is_empty() {
                    "Select pixels first, then drag them."
                } else {
                    "Drag to move the selected pixels."
                };
                ui.label(RichText::new(text).weak());
                return;
            }
            ui.label("Size");
            ui.add(egui::Slider::new(&mut self.brush.size, 1..=4));
            match self.tool {
                Tool::HslShift => self.hsl_options(ui),
                Tool::Noise => {
                    ui.label("Noise");
                    ui.add(egui::Slider::new(&mut self.brush.noise, 0.0..=1.0));
                }
                Tool::Lighten | Tool::Darken => {
                    ui.label("Strength");
                    ui.add(egui::Slider::new(&mut self.brush.step, 4..=48));
                }
                _ => {}
            }
            ui.separator();
            // Three mirrors that combine; each paints a copy of every dab.
            let m = &mut self.brush.mirror;
            ui.toggle_value(&mut m.sym, label(icon::USER_SWITCH, "Mirror"))
                .on_hover_text("Also paint the other side (right arm ↔ left arm, …)");
            ui.toggle_value(&mut m.h, sym(icon::FLIP_HORIZONTAL, 16.0))
                .on_hover_text("Also paint flipped left ↔ right within the face");
            ui.toggle_value(&mut m.v, sym(icon::FLIP_VERTICAL, 16.0))
                .on_hover_text("Also paint flipped top ↔ bottom within the face");
        });
    }

    /// The Select tool's options: how it picks, and what to do with the
    /// selection.
    fn select_options(&mut self, ui: &mut egui::Ui) {
        let modes = [
            (
                SelectMode::Color,
                icon::MAGIC_WAND,
                "Colour",
                "Every texel of the clicked colour on the layer",
            ),
            (
                SelectMode::Lasso,
                icon::LASSO,
                "Lasso",
                "Draw round the texels",
            ),
            (
                SelectMode::Block,
                icon::CUBE_FOCUS,
                "Block",
                "The whole block clicked (head, arm, …)",
            ),
        ];
        for (mode, symbol, text, tip) in modes {
            ui.selectable_value(&mut self.select_mode, mode, label(symbol, text))
                .on_hover_text(tip);
        }
        ui.separator();
        if ui
            .button(label(icon::SELECTION_ALL, "All"))
            .on_hover_text("Select everything (Ctrl+A)")
            .clicked()
        {
            self.select_all();
        }
        if ui
            .button(label(icon::SELECTION_INVERSE, "Invert"))
            .on_hover_text("Ctrl+I")
            .clicked()
        {
            self.invert_selection();
        }
        let has = !self.selection.is_empty();
        if ui
            .add_enabled(has, egui::Button::new(label(icon::SELECTION_SLASH, "None")))
            .on_hover_text("Deselect (Esc)")
            .clicked()
        {
            self.deselect();
        }
    }

    /// The HSL shift brush's sliders, and applying them to the selection.
    fn hsl_options(&mut self, ui: &mut egui::Ui) {
        let hsl = &mut self.brush.hsl;
        ui.label("Hue");
        ui.add(
            egui::Slider::new(&mut hsl.hue, -180.0..=180.0)
                .suffix("°")
                .step_by(1.0),
        );
        ui.label("Saturation");
        let mut sat = hsl.saturation * 100.0;
        if ui
            .add(
                egui::Slider::new(&mut sat, -100.0..=100.0)
                    .suffix(" %")
                    .step_by(1.0),
            )
            .changed()
        {
            hsl.saturation = sat / 100.0;
        }
        ui.label("Lightness");
        let mut light = hsl.lightness * 100.0;
        if ui
            .add(
                egui::Slider::new(&mut light, -100.0..=100.0)
                    .suffix(" %")
                    .step_by(1.0),
            )
            .changed()
        {
            hsl.lightness = light / 100.0;
        }
        if ui
            .add_enabled(
                !self.selection.is_empty(),
                egui::Button::new("Apply to selection"),
            )
            .on_hover_text("Shift every selected texel on the layer at once")
            .clicked()
        {
            self.shift_selection(Instant::now());
        }
    }

    /// The other view (UV or Preview), then the colour and the palette.
    fn left_column(&mut self, ui: &mut egui::Ui, theme: &Theme, now: Instant) {
        let which = self.mode.side();
        section(
            ui,
            match which {
                ViewMode::TwoD => "UV",
                ViewMode::ThreeD => "Preview",
            },
        );
        let w = ui.available_width();
        let (rect, resp) = ui.allocate_exact_size(vec2(w, w), Sense::click_and_drag());
        ui.painter()
            .rect_filled(rect, 4.0, canvas::view_fill(theme));
        self.view(ui, &resp, which, rect, theme, now);
        ui.add_space(10.0);
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                // Folding panels, like Blockbench's sidebars.
                fold(ui, "Colour", |ui| {
                    self.picker.show(ui, theme, &mut self.brush.color);
                });
                fold(ui, "Palette", |ui| self.palette(ui, theme, now));
            });
    }

    /// What the views show, like Blockbench's outliner: an eye per layer
    /// and per body part.
    fn outliner(&mut self, ui: &mut egui::Ui, theme: &Theme) {
        let vis = &mut self.vis;
        ui.horizontal(|ui| {
            lock_toggle(ui, theme, &mut self.lock_base, "the base layer");
            eye_row(ui, theme, &mut vis.base, icon::PERSON, "Base layer");
        });
        ui.horizontal(|ui| {
            lock_toggle(ui, theme, &mut self.lock_outer, "the overlay");
            eye_row(
                ui,
                theme,
                &mut vis.overlay,
                icon::STACK,
                "Overlay (hat, jacket, …)",
            );
        });
        ui.separator();
        let names = [
            "Head",
            "Body",
            "Right arm",
            "Left arm",
            "Right leg",
            "Left leg",
        ];
        for (i, name) in names.into_iter().enumerate() {
            eye_row(ui, theme, &mut vis.parts[i], icon::CUBE, name);
        }
        ui.add_space(4.0);
        ui.label(
            RichText::new("Eyes only change the view; the exported skin keeps everything. Locks keep the tools off.")
                .weak()
                .small(),
        );
    }

    /// Layers, what the views show, and Auto-shade.
    fn right_column(&mut self, ui: &mut egui::Ui, cx: &mut AppContext, now: Instant) {
        let theme: &Theme = cx.theme;
        fold(ui, "Layers", |ui| {
            if let Some(s) = &mut self.session {
                self.layers.show(ui, theme, s, now);
            }
        });
        fold(ui, "Outliner", |ui| self.outliner(ui, theme));
        fold(ui, "Auto-shade", |ui| {
            if let Some(s) = &mut self.session {
                self.shade.show(ui, theme, s, now);
            }
        });
    }

    /// The skin's palette and the recent colours.
    fn palette(&mut self, ui: &mut egui::Ui, theme: &Theme, now: Instant) {
        let mut remove = None;
        let mut recolour = None;
        let mut add = false;
        if let Some(s) = &self.session {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                for (i, &c) in s.doc.palette.iter().enumerate() {
                    let r = color::swatch(ui, theme, c, c == self.brush.color);
                    if r.clicked() {
                        self.brush.color = c;
                    }
                    r.context_menu(|ui| {
                        if ui
                            .button("Recolour to the current colour")
                            .on_hover_text("Every texel of this colour on the selected layer")
                            .clicked()
                        {
                            recolour = Some(i);
                            ui.close();
                        }
                        if ui.button("Remove from palette").clicked() {
                            remove = Some(i);
                            ui.close();
                        }
                    });
                }
                if ui
                    .add(egui::Button::new(sym(icon::PLUS, 14.0)).min_size(vec2(20.0, 20.0)))
                    .on_hover_text("Add the current colour")
                    .clicked()
                {
                    add = true;
                }
            });
        }
        if let Some(s) = &mut self.session {
            let color = self.brush.color;
            if add && !s.doc.palette.contains(&color) {
                s.edit(now, |d| d.palette.push(color));
            }
            if let Some(i) = remove {
                s.edit(now, |d| {
                    d.palette.remove(i);
                });
            }
        }
        if let Some(i) = recolour {
            self.recolour_palette(i, now);
        }
        if !self.recent.is_empty() {
            ui.add_space(8.0);
            ui.label(RichText::new("Recent").weak());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                for c in self.recent.clone() {
                    if color::swatch(ui, theme, c, c == self.brush.color).clicked() {
                        self.brush.color = c;
                    }
                }
            });
        }
        ui.add_space(8.0);
        let session = &self.session;
        self.saved.show(ui, theme, &mut self.brush.color, || {
            session.as_ref().map(|s| s.doc.composite())
        });
    }

    /// Recolours palette colour `i` to the brush colour, and every texel
    /// of it on the active layer.
    /// Locked parts of the layer stay as they are.
    fn recolour_palette(&mut self, i: usize, now: Instant) {
        if self.layer_locked() {
            return;
        }
        let color = self.brush.color;
        let unlocked = self.unlocked();
        let Some(s) = &mut self.session else { return };
        s.edit(now, |d| {
            let layer = d.active.min(d.layers.len() - 1);
            let from = rgb(d.palette[i]);
            tools::recolor_in(d, layer, from, rgb(color), unlocked.as_ref());
            d.palette[i] = color;
        });
    }

    /// The big viewport: a bar with the view buttons, the view itself and
    /// a status line.
    fn viewport(&mut self, ui: &mut egui::Ui, theme: &Theme, now: Instant) {
        let area = ui.available_rect_before_wrap();
        let (bar_h, status_h) = (36.0, 24.0);
        let bar = Rect::from_min_max(area.min, Pos2::new(area.max.x, area.min.y + bar_h));
        let view = Rect::from_min_max(
            Pos2::new(area.min.x, bar.max.y),
            Pos2::new(area.max.x, area.max.y - status_h),
        );
        let status = Rect::from_min_max(Pos2::new(area.min.x, view.max.y), area.max);
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(bar.shrink2(vec2(10.0, 4.0)))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
            |ui| self.view_bar(ui, theme),
        );
        let resp = ui.allocate_rect(view, Sense::click_and_drag());
        // Ease the zooms; frames are asked for only while one moves.
        let dt = ui.input(|i| i.stable_dt);
        if self.camera.step(dt) | self.view2d.step(dt) {
            ui.ctx().request_repaint();
        }
        self.view(ui, &resp, self.mode, view, theme, now);
        // Status line: what is under the pointer, and the zoom.
        let model = self.session.as_ref().map(|s| s.doc.model);
        let text = match (self.hover_now.or(self.hover), model) {
            (Some(xy), Some(m)) => describe(m, xy),
            _ => String::new(),
        };
        let font = egui::FontId::proportional(12.0);
        let p = ui.painter();
        p.text(
            status.left_center() + vec2(12.0, 0.0),
            egui::Align2::LEFT_CENTER,
            text,
            font.clone(),
            theme.text_muted.0,
        );
        let zoom = match self.mode {
            ViewMode::ThreeD => self.camera.zoom,
            ViewMode::TwoD => self.view2d.zoom,
        };
        p.text(
            status.right_center() - vec2(12.0, 0.0),
            egui::Align2::RIGHT_CENTER,
            format!("{:.0} %", zoom * 100.0),
            font,
            theme.text_muted.0,
        );
    }

    /// Both views back to the start: camera angle, zoom and pan.
    pub fn reset_views(&mut self) {
        self.camera = Camera::default();
        self.view2d = canvas::View2d::default();
    }

    /// 3D / 2D and the grid on the right; the camera angles on the left,
    /// as buttons when they fit and as a menu when they don't.
    fn view_bar(&mut self, ui: &mut egui::Ui, theme: &Theme) {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if self.mode == ViewMode::TwoD {
                ui.toggle_value(&mut self.grid, sym(icon::GRID_NINE, 15.0))
                    .on_hover_text("Pixel grid");
            } else {
                // Stays open while settings are changed; a click outside
                // closes it.
                let keep_open = egui::containers::menu::MenuConfig::new()
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
                egui::containers::menu::MenuButton::new(sym(icon::SLIDERS_HORIZONTAL, 15.0))
                    .config(keep_open)
                    .ui(ui, |ui| look_menu(ui, theme, &mut self.look))
                    .0
                    .on_hover_text("View settings: light, background, floor");
            }
            ui.selectable_value(
                &mut self.mode,
                ViewMode::TwoD,
                label(icon::SQUARE_HALF, "2D"),
            );
            ui.selectable_value(&mut self.mode, ViewMode::ThreeD, label(icon::CUBE, "3D"));
            if self.mode != ViewMode::ThreeD {
                return;
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                if ui.available_width() >= 400.0 {
                    for (angle, name, key) in ANGLES {
                        if ui
                            .small_button(name)
                            .on_hover_text(format!(
                                "Look at the player's {} ({key})",
                                name.to_lowercase()
                            ))
                            .clicked()
                        {
                            self.camera.look(angle);
                        }
                    }
                    if ui
                        .small_button(sym(icon::CAMERA_ROTATE, 14.0))
                        .on_hover_text("Reset the view: angle, zoom and pan (0)")
                        .clicked()
                    {
                        self.reset_views();
                    }
                } else {
                    ui.menu_button(label(icon::CAMERA_ROTATE, "View"), |ui| {
                        for (angle, name, key) in ANGLES {
                            if ui.add(egui::Button::new(name).shortcut_text(key)).clicked() {
                                self.camera.look(angle);
                                ui.close();
                            }
                        }
                        ui.separator();
                        if ui
                            .add(egui::Button::new("Reset").shortcut_text("0"))
                            .clicked()
                        {
                            self.reset_views();
                            ui.close();
                        }
                    });
                }
            });
        });
    }

    /// One view (3D or 2D) in `rect`: pointer handling, then drawing.
    fn view(
        &mut self,
        ui: &egui::Ui,
        resp: &egui::Response,
        mode: ViewMode,
        rect: Rect,
        theme: &Theme,
        now: Instant,
    ) {
        let which = match mode {
            ViewMode::ThreeD => Which::ThreeD,
            ViewMode::TwoD => Which::TwoD,
        };
        let here = self.interact(ui, resp, which, rect, now);
        if here.is_some() {
            self.hover_now = here;
        }
        let Some(s) = &self.session else { return };
        let model = s.doc.model;
        let hovered = here.or(self.hover);
        let painter = ui.painter_at(rect);
        match which {
            Which::ThreeD => {
                let Some(tex) = self.texture_3d.as_ref().map(|t| t.id()) else {
                    return;
                };
                if let Some([r, g, b]) = self.look.background {
                    painter.rect_filled(rect, 0.0, Color32::from_rgb(r, g, b));
                }
                if !self.look.no_floor {
                    canvas::paint_floor(&painter, theme, rect, &self.camera);
                }
                canvas::paint_3d(
                    &painter,
                    theme,
                    tex,
                    rect,
                    model,
                    &self.camera,
                    &self.vis,
                    self.look.light,
                    hovered,
                );
                if self.shade.open {
                    canvas::paint_marked_3d(
                        &painter,
                        theme,
                        rect,
                        model,
                        &self.camera,
                        &self.vis,
                        &self.shade.marked,
                    );
                    canvas::paint_sun(&painter, theme, rect, &self.camera, self.shade.settings.sun);
                }
                canvas::paint_selection_3d(
                    &painter,
                    rect,
                    model,
                    &self.camera,
                    &self.vis,
                    &self.selection,
                );
            }
            Which::TwoD => {
                let Some(tex) = self.texture.as_ref().map(|t| t.id()) else {
                    return;
                };
                let tex_rect = canvas::texture_rect_in(rect, &self.view2d);
                canvas::paint_2d(&painter, theme, tex, tex_rect, model, self.grid, hovered);
                if self.shade.open {
                    canvas::paint_marked_2d(&painter, theme, tex_rect, &self.shade.marked);
                }
                canvas::paint_selection_2d(&painter, tex_rect, &self.selection);
            }
        }
        if let Some((w, points, _)) = &self.lasso
            && *w == which
        {
            canvas::paint_lasso(&painter, points);
        }
    }

    /// Pointer handling for one canvas: painting, the camera and hover.
    /// Returns the hovered texel.
    fn interact(
        &mut self,
        ui: &egui::Ui,
        resp: &egui::Response,
        which: Which,
        rect: Rect,
        now: Instant,
    ) -> Option<(u32, u32)> {
        let model = self.session.as_ref()?.doc.model;
        let (cam, vis, v2) = (self.camera, self.vis, self.view2d);
        let shown = self.shown.clone()?.0;
        let map = |pos: Pos2| match which {
            Which::TwoD => canvas::texel_2d(canvas::texture_rect_in(rect, &v2), pos),
            Which::ThreeD => canvas::texel_3d(model, &shown, rect, &cam, &vis, pos)
                .filter(|&(x, y)| texel_at(model, x, y).is_some()),
        };
        let popup_was_open = self.popup_was_open;
        let (pressed, down, released, pos, mods) = ui.input(|i| {
            (
                i.pointer.primary_pressed() && !popup_was_open,
                i.pointer.primary_down(),
                i.pointer.primary_released(),
                i.pointer.interact_pos(),
                i.modifiers,
            )
        });
        // The Auto-shade sun (3D view, panel open) is grabbed first.
        let on_sun = which == Which::ThreeD
            && self.shade.open
            && pos.is_some_and(|p| {
                let sun = view3d::sun_to_screen(&cam, rect, self.shade.settings.sun);
                (p - sun).length() <= canvas::SUN_HANDLE + 4.0
            });
        if on_sun && resp.contains_pointer() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        if pressed && on_sun && resp.contains_pointer() {
            self.shade.dragging_sun = true;
        }
        if which == Which::ThreeD
            && self.shade.dragging_sun
            && down
            && let Some(p) = pos
        {
            self.shade.settings.sun = view3d::sun_from_screen(&cam, rect, p);
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        }
        if released {
            self.shade.dragging_sun = false;
        }
        // The lasso starts anywhere on the canvas, on the model or not.
        let lassoing = self.tool == Tool::Select && self.select_mode == SelectMode::Lasso;
        if pressed
            && lassoing
            && !self.shade.open
            && resp.contains_pointer()
            && let Some(p) = pos
        {
            self.lasso = Some((which, vec![p], mods));
        } else if pressed
            && !on_sun
            && resp.contains_pointer()
            && let Some(p) = pos
        {
            // Start: on a texel, use the tool; on the 3D background, turn.
            match map(p) {
                Some(t) => self.start(which, p, t, mods, now),
                None if which == Which::ThreeD => self.orbiting = true,
                None => {}
            }
        }
        // Continue the stroke along the pointer's path.
        if down
            && let (Some(st), Some(p)) = (self.stroke, pos)
            && st.which == which
        {
            let steps = ((p - st.last).length() / 2.0).ceil().max(1.0) as usize;
            for k in 1..=steps {
                let q = st.last + (p - st.last) * (k as f32 / steps as f32);
                if let Some(t) = map(q) {
                    self.continue_stroke(t, now);
                }
            }
            if let Some(st) = &mut self.stroke {
                st.last = p;
            }
        }
        if let Some((w, points, _)) = &mut self.lasso
            && *w == which
            && down
            && let Some(p) = pos
            && points.last().is_none_or(|l| (p - *l).length() >= 2.0)
        {
            points.push(p);
        }
        if released {
            if self.lasso.as_ref().is_some_and(|(w, _, _)| *w == which)
                && let Some((_, points, start_mods)) = self.lasso.take()
            {
                let pick = match which {
                    Which::TwoD => {
                        canvas::lasso_2d(model, canvas::texture_rect_in(rect, &v2), &points)
                    }
                    Which::ThreeD => {
                        view3d::visible_in_polygon(model, &shown, rect, &cam, &vis, &points)
                    }
                };
                self.selection.combine(&pick, combine_for(start_mods));
            }
            self.release(which);
            self.orbiting = false;
        }
        // Camera, as in Blockbench: right drag pans, middle drag (or left
        // on the background) turns, scroll zooms toward the pointer.
        let scroll = if resp.hovered() {
            ui.input(|i| i.smooth_scroll_delta.y)
        } else {
            0.0
        };
        let toward = resp
            .hover_pos()
            .map_or(egui::Vec2::ZERO, |p| p - rect.center());
        match which {
            Which::ThreeD => {
                if resp.dragged_by(egui::PointerButton::Secondary) {
                    self.camera.pan_by(resp.drag_delta());
                } else if resp.dragged_by(egui::PointerButton::Middle)
                    || (self.orbiting && resp.dragged_by(egui::PointerButton::Primary))
                {
                    self.camera.orbit(resp.drag_delta());
                }
                if scroll != 0.0 {
                    self.camera.zoom_toward((scroll * 0.003).exp(), toward);
                }
            }
            Which::TwoD => {
                if resp.dragged_by(egui::PointerButton::Secondary)
                    || resp.dragged_by(egui::PointerButton::Middle)
                {
                    self.view2d.pan_by(resp.drag_delta());
                }
                if scroll != 0.0 {
                    self.view2d.zoom_toward((scroll * 0.003).exp(), toward);
                }
            }
        }
        if self.stroke.is_some() || self.orbiting {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }
        resp.hover_pos().and_then(map)
    }

    /// The mouse button went up over canvas `which`.
    fn release(&mut self, which: Which) {
        // Both canvases see the release; only the stroke's own one ends it.
        if self.stroke.is_some_and(|st| st.which == which) {
            self.stroke = None;
            self.shape = None;
            if let Some(s) = &mut self.session {
                s.end_stroke();
            }
        }
    }

    /// The Select tool clicked texel `t` (by colour or by block).
    /// Where tools may paint: the selection (if any) without the locked
    /// base layer or overlay. `None`: everywhere.
    fn mask(&self) -> Option<Selection> {
        let Some(unlocked) = self.unlocked() else {
            return (!self.selection.is_empty()).then(|| self.selection.clone());
        };
        if self.selection.is_empty() {
            return Some(unlocked);
        }
        // The selection minus the locked part.
        let model = self.session.as_ref()?.doc.model;
        let mut locked = Selection::all(model);
        locked.combine(&unlocked, Combine::Subtract);
        let mut mask = self.selection.clone();
        mask.combine(&locked, Combine::Subtract);
        Some(mask)
    }

    /// Every texel outside the locked base layer / overlay, or `None`
    /// when neither is locked.
    fn unlocked(&self) -> Option<Selection> {
        let model = self.session.as_ref()?.doc.model;
        if !self.lock_base && !self.lock_outer {
            return None;
        }
        let mut all = Selection::all(model);
        let boxes = cuboids(model);
        let mut locked = Selection::default();
        for y in 0..64 {
            for x in 0..64 {
                if let Some(t) = texel_at(model, x, y) {
                    let outer = boxes[t.cuboid].overlay;
                    if (outer && self.lock_outer) || (!outer && self.lock_base) {
                        locked.insert(x, y);
                    }
                }
            }
        }
        all.combine(&locked, Combine::Subtract);
        Some(all)
    }

    /// Whether the active paint layer is locked.
    fn layer_locked(&self) -> bool {
        self.session
            .as_ref()
            .is_some_and(|s| s.doc.layers[s.doc.active.min(s.doc.layers.len() - 1)].locked)
    }

    fn select_at(&mut self, t: (u32, u32), mods: egui::Modifiers) {
        let Some(s) = &self.session else { return };
        let pick = match self.select_mode {
            SelectMode::Color => select::by_color(&s.doc, t.0, t.1),
            SelectMode::Block => select::by_block(s.doc.model, t.0, t.1),
            SelectMode::Lasso => return,
        };
        self.selection.combine(&pick, combine_for(mods));
    }

    /// Selects every texel.
    pub fn select_all(&mut self) {
        if let Some(s) = &self.session {
            self.selection = Selection::all(s.doc.model);
        }
    }

    /// Selects nothing (the tools work everywhere again).
    pub fn deselect(&mut self) {
        self.selection = Selection::default();
    }

    /// Selects what isn't selected.
    pub fn invert_selection(&mut self) {
        if let Some(s) = &self.session {
            self.selection.invert(s.doc.model);
        }
    }

    /// Clears the selected texels on the active layer: one undo step.
    pub fn delete_selection(&mut self, now: Instant) {
        // Nothing selected: nothing to do (not "everything unlocked").
        if self.layer_locked() || self.selection.is_empty() {
            return;
        }
        let Some(sel) = self.mask() else { return };
        let sel = &sel;
        if let Some(s) = &mut self.session
            && !sel.is_empty()
        {
            s.edit(now, |d| tools::erase_selection(d, sel));
        }
    }

    /// Applies the HSL shift to the whole selection: one undo step.
    pub fn shift_selection(&mut self, now: Instant) {
        // Nothing selected: nothing to do (not "everything unlocked").
        if self.layer_locked() || self.selection.is_empty() {
            return;
        }
        let Some(sel) = self.mask() else { return };
        let (sel, shift) = (&sel, self.brush.hsl);
        if let Some(s) = &mut self.session
            && !sel.is_empty()
        {
            s.edit(now, |d| tools::shift_selection(d, sel, &shift));
        }
    }

    /// A press on texel `t`.
    fn start(&mut self, which: Which, p: Pos2, t: (u32, u32), mods: egui::Modifiers, now: Instant) {
        // A drag from before (its release missed) never carries over.
        self.shape = None;
        let Some(s) = &mut self.session else { return };
        // With the Auto-shade panel open a click picks an area to raise or
        // lower; nothing is painted.
        if self.shade.open {
            self.shade.select(&s.doc, t.0, t.1);
            return;
        }
        if mods.alt || self.tool == Tool::Eyedropper {
            if let Some(c) = tools::pick_color(&s.doc, t.0, t.1) {
                self.brush.color = c;
            }
            return;
        }
        if self.tool == Tool::Select {
            self.select_at(t, mods);
            return;
        }
        // A locked layer takes no paint (the tools above only look).
        if s.doc.layers[s.doc.active.min(s.doc.layers.len() - 1)].locked {
            return;
        }
        if matches!(
            self.tool,
            Tool::Pencil | Tool::Fill | Tool::Noise | Tool::Line | Tool::Rect
        ) {
            remember(&mut self.recent, self.brush.color);
        }
        if self.tool == Tool::Move && self.selection.is_empty() {
            return;
        }
        let mask = self.mask();
        let only = mask.as_ref();
        let Some(s) = &mut self.session else { return };
        match self.tool {
            Tool::Fill => {
                let (color, mirror) = (self.brush.color, self.brush.mirror);
                let layer = s.doc.active.min(s.doc.layers.len() - 1);
                let under = s.doc.layers[layer].pixels.get_pixel(t.0, t.1).0;
                if mods.shift && under[3] > 0 {
                    // Shift: every texel of that colour on the layer (like
                    // Blockbench's colour fill). Heights follow the colour.
                    let from = [under[0], under[1], under[2]];
                    s.edit(now, |d| tools::recolor_in(d, layer, from, rgb(color), only));
                } else {
                    s.edit(now, |d| tools::fill_in(d, t.0, t.1, color, mirror, only));
                }
            }
            _ => {
                s.begin_stroke();
                if matches!(self.tool, Tool::Line | Tool::Rect | Tool::Move) {
                    self.shape = Some(ShapeDrag {
                        from: t,
                        base: s.doc.clone(),
                        sel: self.selection.clone(),
                    });
                }
                self.done = Selection::default();
                self.stroke = Some(Stroke {
                    which,
                    last: p,
                    last_texel: None,
                });
                self.continue_stroke(t, now);
            }
        }
    }

    /// One more texel of the brush stroke.
    fn continue_stroke(&mut self, t: (u32, u32), now: Instant) {
        let Some(st) = &mut self.stroke else { return };
        if st.last_texel == Some(t) {
            return;
        }
        st.last_texel = Some(t);
        let which = st.which;
        self.seed = self.seed.wrapping_add(1);
        let (tool, brush, seed) = (self.tool, self.brush.clone(), self.seed);
        let mask = self.mask();
        if let Some(shape) = &self.shape {
            self.redraw_shape(shape.from, t, which, mask.as_ref(), now);
            return;
        }
        let only = mask.as_ref();
        let done = &mut self.done;
        if let Some(s) = &mut self.session {
            s.edit(now, |d| {
                let mut limit = tools::Limit {
                    only,
                    done: Some(done),
                };
                tools::stamp_in(d, tool, &brush, t.0, t.1, seed, &mut limit)
            });
        }
    }

    /// Draws the Line / Rectangle from `from` to `to`, or moves the
    /// selection by the difference, on the skin as it was when the drag
    /// started.
    fn redraw_shape(
        &mut self,
        from: (u32, u32),
        to: (u32, u32),
        which: Which,
        mask: Option<&Selection>,
        now: Instant,
    ) {
        let (tool, brush, unlocked) = (self.tool, self.brush.clone(), self.unlocked());
        let (Some(shape), Some(s)) = (&self.shape, &mut self.session) else {
            return;
        };
        let model = s.doc.model;
        let mut moved = None;
        s.edit(now, |d| {
            *d = shape.base.clone();
            // On the 3D model a shape stays on one face.
            let flat = which == Which::TwoD || tools::same_face(model, from, to);
            let texels = match tool {
                Tool::Line if flat => tools::line_texels(from, to),
                Tool::Rect if flat => tools::rect_texels(from, to),
                Tool::Move => {
                    let (dx, dy) = (to.0 as i32 - from.0 as i32, to.1 as i32 - from.1 as i32);
                    moved = Some(tools::move_selection(
                        d,
                        &shape.sel,
                        dx,
                        dy,
                        unlocked.as_ref(),
                    ));
                    return;
                }
                _ => return,
            };
            let mut limit = tools::Limit {
                only: mask,
                done: None,
            };
            tools::draw_shape(d, &texels, &brush, &mut limit);
        });
        if let Some(sel) = moved {
            self.selection = sel;
        }
    }

    /// The Save as / Rename / Save as template prompt.
    fn name_dialog(
        &mut self,
        ctx: &egui::Context,
        notices: &mut Notices,
        skins: &Path,
        templates: &Path,
    ) {
        let Some((kind, text)) = &mut self.dialog else {
            return;
        };
        let title = match kind {
            NameDialog::SaveAs => "Save a copy as",
            NameDialog::Rename => "Rename skin",
            NameDialog::SaveAsTemplate => "Save as template",
        };
        let mut done = None;
        let modal = egui::Modal::new(egui::Id::unique("skin-name-dialog")).show(ctx, |ui| {
            ui.set_width(320.0);
            ui.heading(title);
            ui.add_space(6.0);
            let r = ui.add(egui::TextEdit::singleline(text).desired_width(f32::INFINITY));
            if !r.has_focus() && !r.lost_focus() {
                r.request_focus();
            }
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("OK").clicked() || enter {
                    done = Some(true);
                }
                if ui.button("Cancel").clicked() {
                    done = Some(false);
                }
            });
        });
        if modal.should_close() && done.is_none() {
            done = Some(false);
        }
        let Some(ok) = done else { return };
        let (kind, name) = self.dialog.take().expect("dialog is open");
        if !ok {
            return;
        }
        let Some(s) = &mut self.session else { return };
        let result: Result<PathBuf, String> = match kind {
            NameDialog::SaveAs => s.save_as(skins, &name).map(|_| s.dir.clone()),
            NameDialog::Rename => s.rename(skins, &name).map(|_| s.dir.clone()),
            NameDialog::SaveAsTemplate => s.save_as_template(templates, &name),
        };
        match (kind, result) {
            (NameDialog::SaveAsTemplate, Ok(dir)) => notices.push(
                NoticeKind::Info,
                format!(
                    "Saved template \"{}\"",
                    dir.file_name().unwrap_or_default().to_string_lossy()
                ),
            ),
            (_, Ok(_)) => {}
            (_, Err(e)) => notices.push(NoticeKind::Error, e),
        }
    }

    /// Saves a second after the last change; otherwise wakes up then.
    fn autosave(&mut self, ctx: &egui::Context, notices: &mut Notices, now: Instant) {
        let Some(s) = &mut self.session else { return };
        match s.autosave_in(now) {
            Some(wait) if wait.is_zero() => {
                if !self.store(notices, now) {
                    // Tried again a second later.
                    ctx.request_repaint_after(AUTOSAVE_DELAY);
                }
            }
            Some(wait) => ctx.request_repaint_after(wait),
            None => {}
        }
    }
}

/// An icon and a word for a button. The text takes the button's own
/// colour (so it stays readable when the button is selected).
pub fn label(symbol: &str, text: &str) -> egui::text::LayoutJob {
    let mut job = icon_text(symbol, text, 14.0);
    for section in &mut job.sections {
        section.format.color = egui::Color32::PLACEHOLDER;
    }
    job
}

/// An icon on its own, in the icon font.
pub fn sym(symbol: &str, size: f32) -> RichText {
    RichText::new(symbol).font(icon_font(size))
}

/// A small section heading.
/// One outliner row: an eye that shows or hides, then the name.
fn eye_row(ui: &mut egui::Ui, theme: &Theme, on: &mut bool, symbol: &str, name: &str) {
    ui.horizontal(|ui| {
        let eye = if *on { icon::EYE } else { icon::EYE_SLASH };
        if ui
            .add(egui::Button::new(sym(eye, 16.0)).frame(false))
            .on_hover_text(if *on { "Hide" } else { "Show" })
            .clicked()
        {
            *on = !*on;
        }
        let color = if *on {
            theme.text.0
        } else {
            theme.text_muted.0
        };
        ui.label(RichText::new(symbol).font(icon_font(14.0)).color(color));
        ui.label(RichText::new(name).color(color));
    });
}

/// A panel that folds away with a click on its title.
/// Background presets for the 3D view: dark, grey, light, sky, green.
const BACKGROUNDS: [[u8; 3]; 5] = [
    [24, 24, 28],
    [110, 110, 116],
    [220, 220, 224],
    [140, 185, 230],
    [70, 160, 90],
];

/// The 3D view settings: light, background and floor. They only change
/// how the view looks, never the skin.
fn look_menu(ui: &mut egui::Ui, theme: &Theme, look: &mut ViewLook) {
    ui.set_min_width(220.0);
    ui.checkbox(&mut look.light.on, "Lighting")
        .on_hover_text("Darken the sides like Minecraft does; the skin isn't changed");
    ui.add_enabled(
        look.light.on,
        egui::Slider::new(&mut look.light.strength, 0.0..=1.0).text("Strength"),
    );
    ui.separator();
    // Preset swatches: a colour-picker popup would close this menu.
    ui.label("Background");
    ui.horizontal(|ui| {
        if ui
            .selectable_label(look.background.is_none(), "Theme")
            .clicked()
        {
            look.background = None;
        }
        for c in BACKGROUNDS {
            let rgba = [c[0], c[1], c[2], 255];
            if color::swatch(ui, theme, rgba, look.background == Some(c)).clicked() {
                look.background = Some(c);
            }
        }
    });
    let mut floor = !look.no_floor;
    if ui.checkbox(&mut floor, "Floor grid").changed() {
        look.no_floor = !floor;
    }
}

/// "Classic" or "Slim".
fn model_name(model: Model) -> &'static str {
    match model {
        Model::Classic => "Classic",
        Model::Slim => "Slim",
    }
}

/// A lock button: when on, the tools don't paint on `what`.
fn lock_toggle(ui: &mut egui::Ui, theme: &Theme, on: &mut bool, what: &str) {
    let tip = if *on {
        format!("Unlock {what}")
    } else {
        format!("Lock {what}: tools won't paint on it")
    };
    if lock_button(ui, theme, *on).on_hover_text(tip).clicked() {
        *on = !*on;
    }
}

/// A closed lock in the accent colour when `locked`, else a faint open one.
pub fn lock_button(ui: &mut egui::Ui, theme: &Theme, locked: bool) -> egui::Response {
    let text = if locked {
        sym(icon::LOCK_SIMPLE, 14.0).color(theme.accent.0)
    } else {
        sym(icon::LOCK_SIMPLE_OPEN, 14.0).weak()
    };
    ui.add(egui::Button::new(text).frame(false))
}

fn fold(ui: &mut egui::Ui, title: &str, body: impl FnOnce(&mut egui::Ui)) {
    egui::CollapsingHeader::new(RichText::new(title).strong())
        .id_salt(("skin-panel", title))
        .default_open(true)
        .show(ui, body);
    ui.add_space(4.0);
}

fn section(ui: &mut egui::Ui, title: &str) {
    ui.label(RichText::new(title).strong());
    ui.add_space(4.0);
}

/// The colour without its alpha.
fn rgb(c: [u8; 4]) -> [u8; 3] {
    [c[0], c[1], c[2]]
}

/// Puts `c` first in the recent colours.
fn remember(recent: &mut Vec<[u8; 4]>, c: [u8; 4]) {
    recent.retain(|&r| r != c);
    recent.insert(0, c);
    recent.truncate(RECENT);
}

/// "Head · front · 12, 10" for texel `xy`.
fn describe(model: Model, (x, y): (u32, u32)) -> String {
    let Some(t) = texel_at(model, x, y) else {
        return format!("{x}, {y}");
    };
    let c = cuboids(model)[t.cuboid];
    let part = match (c.part, c.overlay) {
        (Part::Head, false) => "Head",
        (Part::Head, true) => "Hat",
        (Part::Body, false) => "Body",
        (Part::Body, true) => "Jacket",
        (Part::RightArm, false) => "Right arm",
        (Part::RightArm, true) => "Right sleeve",
        (Part::LeftArm, false) => "Left arm",
        (Part::LeftArm, true) => "Left sleeve",
        (Part::RightLeg, false) => "Right leg",
        (Part::RightLeg, true) => "Right trouser",
        (Part::LeftLeg, false) => "Left leg",
        (Part::LeftLeg, true) => "Left trouser",
    };
    let face = match t.face {
        Face::Top => "top",
        Face::Bottom => "bottom",
        Face::Right => "right side",
        Face::Front => "front",
        Face::Left => "left side",
        Face::Back => "back",
    };
    format!("{part} · {face} · {x}, {y}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn side_panel_shows_the_other_view() {
        assert_eq!(ViewMode::default(), ViewMode::ThreeD);
        assert_eq!(ViewMode::ThreeD.side(), ViewMode::TwoD);
        assert_eq!(ViewMode::TwoD.side(), ViewMode::ThreeD);
    }

    #[test]
    fn texture_rebuilt_only_after_change() {
        let dir = tempfile::tempdir().unwrap();
        let mut ed = Editor {
            session: Some(Session::new_empty(dir.path(), Model::Classic).unwrap()),
            ..Editor::default()
        };
        assert!(ed.refresh());
        assert!(ed.needs_upload);
        ed.needs_upload = false;
        assert!(!ed.refresh(), "nothing changed: no new picture");
        assert!(!ed.needs_upload);
        let brush = Brush::default();
        let s = ed.session.as_mut().unwrap();
        s.edit(Instant::now(), |d| {
            tools::stamp(d, Tool::Pencil, &brush, 9, 9, 0)
        });
        assert!(ed.refresh());
    }

    #[test]
    fn failing_autosave_warns_once_and_waits() {
        let dir = tempfile::tempdir().unwrap();
        let mut ed = Editor {
            session: Some(Session::new_empty(dir.path(), Model::Classic).unwrap()),
            ..Editor::default()
        };
        let t0 = Instant::now();
        let s = ed.session.as_mut().unwrap();
        s.edit(t0, |d| {
            tools::stamp(d, Tool::Pencil, &Brush::default(), 9, 9, 0)
        });
        let folder = s.dir.clone();
        std::fs::remove_dir_all(&folder).unwrap();
        std::fs::write(&folder, b"in the way").unwrap();
        let ctx = egui::Context::default();
        let mut notices = Notices::default();
        for frame in 0..190 {
            let now = t0 + Duration::from_secs(2) + Duration::from_millis(frame * 16);
            ed.autosave(&ctx, &mut notices, now);
            // The Library saves pending edits on each of its frames too.
            ed.save_now(&mut notices);
        }
        assert_eq!(notices.iter().count(), 1, "one warning, not one per frame");
    }

    #[test]
    fn opening_the_open_skin_keeps_the_latest_edits() {
        let dir = tempfile::tempdir().unwrap();
        let mut ed = Editor {
            session: Some(Session::new_empty(dir.path(), Model::Classic).unwrap()),
            ..Editor::default()
        };
        let mut notices = Notices::default();
        let paint = |ed: &mut Editor| {
            let s = ed.session.as_mut().unwrap();
            s.edit(Instant::now(), |d| {
                tools::stamp(d, Tool::Pencil, &Brush::default(), 9, 9, 0)
            });
        };
        // Same folder, edit not yet autosaved: nothing is reloaded.
        paint(&mut ed);
        let first = ed.session.as_ref().unwrap().dir.clone();
        let edited = ed.session.as_ref().unwrap().doc.clone();
        ed.open_folder(&first, &mut notices);
        let s = ed.session.as_ref().unwrap();
        assert_eq!(s.doc, edited);
        assert!(s.can_undo(), "undo history kept");
        // Another folder: the open skin is saved first.
        let other = Session::new_empty(dir.path(), Model::Slim).unwrap().dir;
        ed.open_folder(&other, &mut notices);
        assert_eq!(ed.session.as_ref().unwrap().dir, other);
        assert_eq!(Session::open(&first).unwrap().doc.layers, edited.layers);
        assert_eq!(notices.iter().count(), 0);
    }

    #[test]
    fn a_stroke_ends_on_its_own_canvas() {
        let dir = tempfile::tempdir().unwrap();
        let mut ed = Editor {
            session: Some(Session::new_empty(dir.path(), Model::Classic).unwrap()),
            ..Editor::default()
        };
        let now = Instant::now();
        ed.start(
            Which::ThreeD,
            Pos2::ZERO,
            (9, 9),
            egui::Modifiers::NONE,
            now,
        );
        // The 2D canvas is drawn first and sees the release too.
        ed.release(Which::TwoD);
        assert!(
            ed.stroke.is_some(),
            "a 3D stroke isn't the 2D canvas's to end"
        );
        ed.release(Which::ThreeD);
        assert!(ed.stroke.is_none());
        // The stroke is one undo step on its own: a later fill isn't part of it.
        let s = ed.session.as_mut().unwrap();
        s.edit(now, |d| {
            tools::fill(d, 40, 10, [1, 2, 3, 255], tools::Mirror::default())
        });
        assert!(s.undo(now));
        assert!(s.can_undo(), "the stroke is still there to undo");
    }

    fn editor_with_colours() -> (tempfile::TempDir, Editor) {
        let dir = tempfile::tempdir().unwrap();
        let mut ed = Editor {
            session: Some(Session::new_empty(dir.path(), Model::Classic).unwrap()),
            ..Editor::default()
        };
        let s = ed.session.as_mut().unwrap();
        s.edit(Instant::now(), |d| {
            let px = &mut d.layers[0].pixels;
            px.put_pixel(9, 9, image::Rgba([200, 0, 0, 255]));
            px.put_pixel(40, 22, image::Rgba([200, 0, 0, 255]));
            px.put_pixel(10, 9, image::Rgba([0, 0, 200, 255]));
        });
        (dir, ed)
    }

    #[test]
    fn select_by_colour_shift_adds_ctrl_takes_away() {
        let (_dir, mut ed) = editor_with_colours();
        ed.tool = Tool::Select;
        let now = Instant::now();
        let none = egui::Modifiers::NONE;
        ed.start(Which::TwoD, Pos2::ZERO, (9, 9), none, now);
        assert_eq!(ed.selection.texels(), vec![(9, 9), (40, 22)]);
        ed.start(
            Which::TwoD,
            Pos2::ZERO,
            (10, 9),
            egui::Modifiers::SHIFT,
            now,
        );
        assert_eq!(ed.selection.texels(), vec![(9, 9), (10, 9), (40, 22)]);
        ed.start(
            Which::TwoD,
            Pos2::ZERO,
            (9, 9),
            egui::Modifiers::COMMAND,
            now,
        );
        assert_eq!(ed.selection.texels(), vec![(10, 9)]);
        // By block: the whole head.
        ed.select_mode = SelectMode::Block;
        ed.start(Which::TwoD, Pos2::ZERO, (9, 9), none, now);
        assert_eq!(ed.selection.texels().len(), 6 * 64);
        ed.deselect();
        assert!(ed.selection.is_empty());
        // Selecting isn't an undo step.
        let s = ed.session.as_mut().unwrap();
        assert!(s.undo(now) && !s.can_undo());
    }

    #[test]
    fn painting_stays_inside_the_selection() {
        let (_dir, mut ed) = editor_with_colours();
        ed.selection.insert(12, 12);
        ed.tool = Tool::Pencil;
        ed.brush.size = 4;
        ed.start(
            Which::TwoD,
            Pos2::ZERO,
            (12, 12),
            egui::Modifiers::NONE,
            Instant::now(),
        );
        ed.release(Which::TwoD);
        let px = &ed.session.as_ref().unwrap().doc.layers[0].pixels;
        assert_eq!(px.get_pixel(12, 12).0, ed.brush.color);
        assert_eq!(px.get_pixel(11, 12).0[3], 0, "outside the selection");
    }

    #[test]
    fn delete_and_shift_selection_are_one_undo_step_each() {
        let (_dir, mut ed) = editor_with_colours();
        let now = Instant::now();
        ed.select_all();
        ed.brush.hsl.hue = 120.0;
        ed.shift_selection(now);
        let px = |ed: &Editor, x, y| {
            ed.session.as_ref().unwrap().doc.layers[0]
                .pixels
                .get_pixel(x, y)
                .0
        };
        assert_eq!(px(&ed, 9, 9), [0, 200, 0, 255]);
        ed.selection = Selection::default();
        ed.selection.insert(9, 9);
        ed.delete_selection(now);
        assert_eq!(px(&ed, 9, 9)[3], 0);
        assert_eq!(
            px(&ed, 40, 22),
            [0, 200, 0, 255],
            "only the selection is cleared"
        );
        let s = ed.session.as_mut().unwrap();
        assert!(s.undo(now));
        assert!(s.undo(now));
        assert_eq!(s.doc.layers[0].pixels.get_pixel(9, 9).0, [200, 0, 0, 255]);
        // Nothing selected: Delete does nothing.
        ed.deselect();
        ed.delete_selection(now);
        let s = ed.session.as_mut().unwrap();
        assert!(s.undo(now) && !s.can_undo(), "only the setup edit is left");
    }

    /// Drags `tool` on canvas `which` from texel `a` through `path`.
    fn drag(ed: &mut Editor, which: Which, a: (u32, u32), path: &[(u32, u32)]) {
        let now = Instant::now();
        ed.start(which, Pos2::ZERO, a, egui::Modifiers::NONE, now);
        for &t in path {
            ed.continue_stroke(t, now);
        }
        ed.release(which);
    }

    fn px(ed: &Editor, x: u32, y: u32) -> [u8; 4] {
        ed.session.as_ref().unwrap().doc.layers[0]
            .pixels
            .get_pixel(x, y)
            .0
    }

    #[test]
    fn line_tool_draws_one_line_as_one_step() {
        let (_dir, mut ed) = editor_with_colours();
        ed.tool = Tool::Line;
        drag(&mut ed, Which::TwoD, (20, 21), &[(22, 25), (23, 21)]);
        for x in 20..=23 {
            assert_eq!(px(&ed, x, 21), ed.brush.color, "x {x}");
        }
        assert_eq!(px(&ed, 22, 25)[3], 0, "only the final line stays");
        let s = ed.session.as_mut().unwrap();
        let now = Instant::now();
        assert!(s.undo(now));
        assert_eq!(
            s.doc.layers[0].pixels.get_pixel(21, 21)[3],
            0,
            "one undo step"
        );
    }

    #[test]
    fn line_in_3d_needs_one_face() {
        let (_dir, mut ed) = editor_with_colours();
        ed.tool = Tool::Rect;
        // Head front (8..16) to the head's left side (16..24): not drawn.
        drag(&mut ed, Which::ThreeD, (12, 10), &[(18, 12)]);
        assert_eq!(px(&ed, 12, 10)[3], 0);
        // In 2D the texture is one flat picture: drawn.
        drag(&mut ed, Which::TwoD, (12, 10), &[(13, 11)]);
        assert_eq!(px(&ed, 12, 10), ed.brush.color);
    }

    #[test]
    fn move_needs_a_selection_and_an_unlocked_layer() {
        let (_dir, mut ed) = editor_with_colours();
        ed.tool = Tool::Move;
        let steps = |ed: &mut Editor| {
            let s = ed.session.as_mut().unwrap();
            let mut n = 0;
            let now = Instant::now();
            while s.undo(now) {
                n += 1;
            }
            while s.redo(now) {}
            n
        };
        let before = steps(&mut ed);
        drag(&mut ed, Which::TwoD, (9, 9), &[(11, 10)]);
        assert_eq!(
            px(&ed, 9, 9),
            [200, 0, 0, 255],
            "nothing selected: nothing moves"
        );
        assert_eq!(steps(&mut ed), before, "and no undo step");
        ed.selection.insert(9, 9);
        ed.session.as_mut().unwrap().doc.layers[0].locked = true;
        drag(&mut ed, Which::TwoD, (9, 9), &[(11, 10)]);
        assert_eq!(
            px(&ed, 9, 9),
            [200, 0, 0, 255],
            "locked layer: nothing moves"
        );
        ed.session.as_mut().unwrap().doc.layers[0].locked = false;
        drag(&mut ed, Which::TwoD, (9, 9), &[(10, 9), (11, 10)]);
        assert_eq!(px(&ed, 9, 9)[3], 0);
        assert_eq!(px(&ed, 11, 10), [200, 0, 0, 255]);
        assert_eq!(
            ed.selection.texels(),
            vec![(11, 10)],
            "the selection moves along"
        );
        assert_eq!(steps(&mut ed), before + 1, "one undo step");
    }

    #[test]
    fn locked_layer_is_not_painted() {
        let (_dir, mut ed) = editor_with_colours();
        ed.session.as_mut().unwrap().doc.layers[0].locked = true;
        ed.tool = Tool::Pencil;
        drag(&mut ed, Which::TwoD, (12, 12), &[(13, 12)]);
        assert_eq!(px(&ed, 12, 12)[3], 0);
        ed.tool = Tool::Fill;
        drag(&mut ed, Which::TwoD, (12, 12), &[]);
        assert_eq!(px(&ed, 12, 12)[3], 0);
        ed.select_all();
        ed.delete_selection(Instant::now());
        assert_eq!(px(&ed, 9, 9), [200, 0, 0, 255]);
    }

    #[test]
    fn locked_outer_is_not_painted() {
        let (_dir, mut ed) = editor_with_colours();
        ed.lock_outer = true;
        ed.tool = Tool::Pencil;
        drag(&mut ed, Which::TwoD, (41, 9), &[]); // hat front
        assert_eq!(px(&ed, 41, 9)[3], 0);
        drag(&mut ed, Which::TwoD, (12, 12), &[]); // head front
        assert_eq!(px(&ed, 12, 12), ed.brush.color);
        ed.lock_outer = false;
        ed.lock_base = true;
        ed.tool = Tool::Fill;
        drag(&mut ed, Which::TwoD, (13, 13), &[]);
        assert_eq!(px(&ed, 13, 13)[3], 0, "base locked: no fill");
    }

    #[test]
    fn delete_with_a_lock_and_no_selection_does_nothing() {
        let (_dir, mut ed) = editor_with_colours();
        ed.lock_outer = true;
        assert!(ed.selection.is_empty());
        ed.delete_selection(Instant::now());
        ed.shift_selection(Instant::now());
        assert_eq!(px(&ed, 9, 9), [200, 0, 0, 255]);
        assert_eq!(px(&ed, 10, 9), [0, 0, 200, 255]);
    }

    #[test]
    fn move_respects_the_overlay_lock() {
        let (_dir, mut ed) = editor_with_colours();
        let s = ed.session.as_mut().unwrap();
        s.edit(Instant::now(), |d| {
            d.layers[0]
                .pixels
                .put_pixel(41, 9, image::Rgba([0, 200, 0, 255])); // hat front
        });
        ed.tool = Tool::Move;
        ed.lock_outer = true;
        ed.selection.insert(41, 9);
        drag(&mut ed, Which::TwoD, (41, 9), &[(42, 10)]);
        assert_eq!(px(&ed, 41, 9), [0, 200, 0, 255], "locked: not lifted");
        assert_eq!(px(&ed, 42, 10)[3], 0, "locked: nothing put down");
        // A base pixel can't be dropped onto the locked overlay either.
        ed.selection = Selection::default();
        ed.selection.insert(9, 9);
        drag(&mut ed, Which::TwoD, (9, 9), &[(9 + 32, 9)]);
        assert_eq!(px(&ed, 41, 9), [0, 200, 0, 255]);
    }

    #[test]
    fn opening_a_skin_mid_drag_drops_the_drag() {
        let (dir, mut ed) = editor_with_colours();
        ed.tool = Tool::Line;
        let now = Instant::now();
        ed.start(
            Which::TwoD,
            Pos2::ZERO,
            (20, 21),
            egui::Modifiers::NONE,
            now,
        );
        ed.continue_stroke((23, 21), now);
        // The release is missed: another skin is opened mid-drag.
        let other = Session::new_empty(dir.path(), Model::Slim).unwrap();
        ed.open(Ok(other), &mut Notices::default());
        ed.tool = Tool::Pencil;
        drag(&mut ed, Which::TwoD, (12, 12), &[(13, 12)]);
        let d = &ed.session.as_ref().unwrap().doc;
        assert_eq!(d.model, Model::Slim, "still the new skin");
        assert_eq!(px(&ed, 9, 9)[3], 0, "no pixels from the old skin");
        assert_eq!(px(&ed, 13, 12), ed.brush.color);
    }

    #[test]
    fn palette_recolour_respects_locks() {
        let (_dir, mut ed) = editor_with_colours();
        let now = Instant::now();
        let s = ed.session.as_mut().unwrap();
        s.edit(now, |d| d.palette = vec![[200, 0, 0, 255]]);
        ed.brush.color = [1, 2, 3, 255];
        ed.lock_base = true;
        ed.recolour_palette(0, now);
        assert_eq!(px(&ed, 9, 9), [200, 0, 0, 255], "base locked");
        ed.lock_base = false;
        ed.session.as_mut().unwrap().doc.layers[0].locked = true;
        ed.recolour_palette(0, now);
        assert_eq!(px(&ed, 9, 9), [200, 0, 0, 255], "layer locked");
        let s = ed.session.as_mut().unwrap();
        s.doc.layers[0].locked = false;
        // The base-locked recolour still changed the palette entry (the
        // overlay could have had that colour): point it back.
        s.edit(now, |d| d.palette = vec![[200, 0, 0, 255]]);
        ed.recolour_palette(0, now);
        assert_eq!(px(&ed, 9, 9), [1, 2, 3, 255], "unlocked: recoloured");
    }

    #[test]
    fn opening_another_skin_clears_the_selection() {
        let (dir, mut ed) = editor_with_colours();
        ed.select_all();
        let other = Session::new_empty(dir.path(), Model::Slim).unwrap();
        ed.open(Ok(other), &mut Notices::default());
        assert!(ed.selection.is_empty());
    }

    #[test]
    fn recent_colours_newest_first_and_capped() {
        let mut r = Vec::new();
        for i in 0..20u8 {
            remember(&mut r, [i, 0, 0, 255]);
        }
        remember(&mut r, [15, 0, 0, 255]);
        assert_eq!(r.len(), RECENT);
        assert_eq!(r[0], [15, 0, 0, 255]);
        assert_eq!(r.iter().filter(|c| c[0] == 15).count(), 1);
    }

    #[test]
    fn describe_names_part_and_face() {
        assert_eq!(describe(Model::Classic, (9, 9)), "Head · front · 9, 9");
        assert_eq!(describe(Model::Classic, (41, 9)), "Hat · front · 41, 9");
        assert_eq!(describe(Model::Classic, (1, 1)), "1, 1");
    }
}
