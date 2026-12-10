//! The Auto-shade panel: a preset (Soft LOTC, Detailed LOTC, Rich
//! Artistic), sliders, the light direction, heights and materials are
//! tried out on a preview first; Apply stores the result in the skin as one
//! undo step. The layers are never touched until Bake.
//!
//! While the panel is open the editor shows the preview (or, on request,
//! the skin before it, or the paint without any Auto-shade), draws a sun
//! in the 3D view that can be dragged around the player, and a click on
//! the skin picks an area for ↑ / ↓ and its material instead of painting.

use std::time::Instant;

use eframe::egui::{self, RichText, vec2};
use egui_phosphor::regular as icon;

use super::editor::label;
use crate::skin::doc::{
    HeightOverride, Material, MaterialOverride, PaintLayer, Preset, ShadeMap, ShadeSettings,
    SkinDoc, normalize,
};
use crate::skin::layout::{Model, SKIN};
use crate::skin::session::Session;
use crate::skin::shade;
use crate::theme::Theme;

/// What a preview was made from; a new one is made only when this changes.
#[derive(Clone, PartialEq)]
struct Key {
    settings: ShadeSettings,
    heights: Vec<HeightOverride>,
    materials: Vec<MaterialOverride>,
    model: Model,
    layers: Vec<PaintLayer>,
}

/// An area for ↑ / ↓ and materials: a layer and a colour (all its patches
/// go together).
pub type Area = (usize, [u8; 3]);

/// How far an area can be raised or lowered by hand.
const MAX_RAISE: i8 = 8;

/// The quick light directions (seen from the front: the player's right arm
/// is on the left of the screen).
const LIGHTS: [(&str, [f32; 3]); 4] = [
    ("Above", [0.0, 1.0, -0.3]),
    ("Top-left", [-0.6, 0.8, -0.4]),
    ("Top-right", [0.6, 0.8, -0.4]),
    ("Front", [0.0, 0.35, -1.0]),
];

/// What the views show while the panel is open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Showing {
    /// The shading being tried.
    #[default]
    Preview,
    /// The skin as it was before the panel opened (held: before/after).
    Before,
    /// The paint without any Auto-shade.
    Original,
}

/// The panel's state.
#[derive(Default)]
pub struct ShadePanel {
    pub open: bool,
    /// The settings, heights and materials being tried.
    pub settings: ShadeSettings,
    pub heights: Vec<HeightOverride>,
    pub materials: Vec<MaterialOverride>,
    /// The area picked for ↑ / ↓ and its material, and its texels (for the
    /// outline).
    pub selected: Option<Area>,
    pub marked: Vec<(u32, u32)>,
    /// Shows the paint without Auto-shade (a toggle).
    pub original: bool,
    /// The Compare button is held: shows the skin before.
    pub comparing: bool,
    preview: Option<(Key, ShadeMap)>,
    /// How many previews were made (for the tests: not one per frame).
    pub computed: u32,
    /// The sun is being dragged.
    pub dragging_sun: bool,
    confirm_bake: bool,
}

impl ShadePanel {
    /// Opens the panel with the skin's own settings.
    pub fn open_for(&mut self, doc: &SkinDoc) {
        *self = ShadePanel {
            open: true,
            settings: doc.settings.clone(),
            heights: doc.heights.clone(),
            materials: doc.materials.clone(),
            computed: self.computed,
            ..ShadePanel::default()
        };
    }

    /// Closes the panel; the skin was never changed.
    pub fn cancel(&mut self) {
        self.open = false;
        self.preview = None;
        self.dragging_sun = false;
        self.confirm_bake = false;
        self.selected = None;
        self.original = false;
        self.comparing = false;
        self.marked.clear();
    }

    /// What the views should show now.
    pub fn showing(&self) -> Showing {
        if self.comparing {
            Showing::Before
        } else if self.original {
            Showing::Original
        } else {
            Showing::Preview
        }
    }

    /// The picture the views show while the panel is open.
    pub fn picture(&mut self, doc: &SkinDoc) -> image::RgbaImage {
        match self.showing() {
            Showing::Before => doc.composite(),
            Showing::Original => {
                let mut d = doc.clone();
                d.shade = ShadeMap::default();
                d.composite()
            }
            Showing::Preview => {
                let mut d = doc.clone();
                d.shade = self.preview(doc).clone();
                d.shade_on = true;
                d.composite()
            }
        }
    }

    /// `doc` with the settings, heights and materials being tried.
    fn trial(&self, doc: &SkinDoc) -> SkinDoc {
        let mut d = doc.clone();
        d.settings = self.settings.clone();
        d.heights = self.heights.clone();
        d.materials = self.materials.clone();
        d
    }

    /// The shading the panel would apply to `doc`; made again only when
    /// a setting, a height, a material or the paint changed.
    pub fn preview(&mut self, doc: &SkinDoc) -> &ShadeMap {
        let key = Key {
            settings: self.settings.clone(),
            heights: self.heights.clone(),
            materials: self.materials.clone(),
            model: doc.model,
            layers: doc.layers.clone(),
        };
        if self.preview.as_ref().is_none_or(|(k, _)| *k != key) {
            let trial = self.trial(doc);
            let map = shade::auto_shade(&trial);
            self.computed += 1;
            // The paint may have changed: find the picked area again.
            self.marked = self
                .selected
                .map(|a| area_texels(&trial, a))
                .unwrap_or_default();
            self.preview = Some((key, map));
        }
        &self.preview.as_ref().expect("made above").1
    }

    /// Picks the area under texel (x, y) of `doc` for ↑ / ↓ and material.
    pub fn select(&mut self, doc: &SkinDoc, x: u32, y: u32) {
        let (regions, region_of) = shade::regions(doc);
        self.selected = region_of[(y * SKIN + x) as usize].map(|r| {
            let r = &regions[r];
            (r.layer, r.color)
        });
        self.marked = self
            .selected
            .map(|a| area_texels(doc, a))
            .unwrap_or_default();
    }

    /// Starts again from `preset`'s values (the light direction stays).
    pub fn use_preset(&mut self, preset: Preset) {
        let sun = self.settings.sun;
        self.settings = ShadeSettings {
            sun,
            ..ShadeSettings::for_preset(preset)
        };
    }

    /// Back to the preset's values, with no heights or materials picked
    /// by hand.
    pub fn reset(&mut self) {
        self.settings = ShadeSettings::for_preset(self.settings.preset);
        self.heights.clear();
        self.materials.clear();
    }

    /// Raises `area` by `by` steps (lowers it when negative).
    pub fn raise(&mut self, (layer, color): Area, by: i8) {
        match self
            .heights
            .iter_mut()
            .find(|h| h.layer == layer && h.color == color)
        {
            Some(h) => h.height = (h.height + by).clamp(-MAX_RAISE, MAX_RAISE),
            None => self.heights.push(HeightOverride {
                layer,
                color,
                height: by.clamp(-MAX_RAISE, MAX_RAISE),
            }),
        }
        self.heights.retain(|h| h.height != 0);
    }

    /// How far `area` was raised by hand.
    fn raised(&self, (layer, color): Area) -> i8 {
        self.heights
            .iter()
            .find(|h| h.layer == layer && h.color == color)
            .map_or(0, |h| h.height)
    }

    /// The material picked for `area` (Auto when none).
    pub fn material(&self, (layer, color): Area) -> Material {
        self.materials
            .iter()
            .find(|m| m.layer == layer && m.color == color)
            .map_or(Material::Auto, |m| m.material)
    }

    /// Picks `material` for `area` (Auto removes the pick).
    pub fn set_material(&mut self, (layer, color): Area, material: Material) {
        self.materials
            .retain(|m| !(m.layer == layer && m.color == color));
        if material != Material::Auto {
            self.materials.push(MaterialOverride {
                layer,
                color,
                material,
            });
        }
    }

    /// Stores the preview in the skin (one undo step) and closes.
    pub fn apply(&mut self, s: &mut Session, now: Instant) {
        let map = self.preview(&s.doc).clone();
        let (settings, heights, materials) = (
            self.settings.clone(),
            self.heights.clone(),
            self.materials.clone(),
        );
        s.edit(now, |d| {
            d.shade = map;
            d.settings = settings;
            d.heights = heights;
            d.materials = materials;
            d.shade_stale = false;
            d.shade_on = true;
        });
        self.cancel();
    }

    /// Applies the preview and paints all shading into the layers for good
    /// (one undo step), then closes.
    pub fn bake(&mut self, s: &mut Session, now: Instant) {
        let map = self.preview(&s.doc).clone();
        let (settings, heights, materials) = (
            self.settings.clone(),
            self.heights.clone(),
            self.materials.clone(),
        );
        s.edit(now, |d| {
            d.shade = map;
            d.settings = settings;
            d.heights = heights;
            d.materials = materials;
            d.shade_on = true;
            d.bake();
        });
        self.cancel();
    }

    /// The panel in the editor's right column.
    pub fn show(&mut self, ui: &mut egui::Ui, theme: &Theme, s: &mut Session, now: Instant) {
        if !self.open {
            self.closed(ui, theme, s, now);
            return;
        }
        // Presets.
        ui.horizontal_wrapped(|ui| {
            for preset in Preset::ALL {
                let on = self.settings.preset == preset;
                if ui.selectable_label(on, preset.name()).clicked() {
                    self.use_preset(preset);
                }
            }
        });
        // Before / after.
        ui.horizontal(|ui| {
            let compare = ui
                .add(
                    egui::Button::new(label(icon::SPLIT_HORIZONTAL, "Compare"))
                        .sense(egui::Sense::drag()),
                )
                .on_hover_text("Hold to see the skin before");
            self.comparing = compare.is_pointer_button_down_on();
            ui.toggle_value(&mut self.original, label(icon::IMAGE, "Original"))
                .on_hover_text("Show the paint without any Auto-shade");
            if ui
                .button(label(icon::ARROW_COUNTER_CLOCKWISE, "Reset"))
                .on_hover_text("Back to the preset; picked heights and materials cleared")
                .clicked()
            {
                self.reset();
            }
        });
        ui.add_space(4.0);
        ui.spacing_mut().slider_width = 110.0;
        let set = &mut self.settings;
        let grid = |ui: &mut egui::Ui, id: &str, rows: &mut [(&str, &str, &mut f32)]| {
            egui::Grid::new(id).num_columns(2).show(ui, |ui| {
                for (name, tip, value) in rows.iter_mut() {
                    ui.label(*name).on_hover_text(*tip);
                    ui.add(egui::Slider::new(*value, 0.0..=1.0).show_value(false))
                        .on_hover_text(format!("{:.0}%", **value * 100.0));
                    ui.end_row();
                }
            });
        };
        grid(
            ui,
            "skin-shade-main",
            &mut [
                ("Intensity", "How much shading overall", &mut set.strength),
                (
                    "Highlights",
                    "How strong the light steps are",
                    &mut set.highlight,
                ),
                ("Shadows", "How deep the dark steps are", &mut set.shadow),
                (
                    "Ambient occlusion",
                    "Darker next to raised areas: belts, hair, the overlay",
                    &mut set.ao,
                ),
            ],
        );
        egui::CollapsingHeader::new("Colour and texture")
            .id_salt("skin-shade-colour")
            .show(ui, |ui| {
                grid(
                    ui,
                    "skin-shade-colour-grid",
                    &mut [
                        (
                            "Colour variation",
                            "A little fixed texture, like hand-placed pixels",
                            &mut set.texture,
                        ),
                        (
                            "Hue shift",
                            "Shadows turn cooler, light warmer",
                            &mut set.color_shift,
                        ),
                        (
                            "Saturation",
                            "Shadows richer, light paler",
                            &mut set.saturation,
                        ),
                        (
                            "Contrast",
                            "Spread between the lightest and darkest steps",
                            &mut set.contrast,
                        ),
                        (
                            "Softness",
                            "Softer borders between areas",
                            &mut set.softness,
                        ),
                    ],
                );
                egui::Grid::new("skin-shade-temp")
                    .num_columns(2)
                    .show(ui, |ui| {
                        ui.label("Temperature").on_hover_text(
                            "Left: cool light, warm shadows. Right: warm light, cool shadows",
                        );
                        ui.add(
                            egui::Slider::new(&mut set.temperature, -1.0..=1.0).show_value(false),
                        );
                        ui.end_row();
                    });
            });
        egui::CollapsingHeader::new("Light")
            .id_salt("skin-shade-light")
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (name, sun) in LIGHTS {
                        if ui.small_button(name).clicked() {
                            set.sun = normalize(sun);
                        }
                    }
                });
                ui.label(
                    RichText::new("Or drag the sun in the 3D view.")
                        .weak()
                        .small(),
                );
                grid(
                    ui,
                    "skin-shade-light-grid",
                    &mut [(
                        "Light intensity",
                        "How much the light direction counts: cast shadows, one side lighter",
                        &mut set.light,
                    )],
                );
            });
        ui.add_space(6.0);
        ui.label(RichText::new("Area").weak());
        match self.selected {
            Some(area) => {
                ui.horizontal(|ui| {
                    let c = area.1;
                    super::color::swatch(ui, theme, [c[0], c[1], c[2], 255], false);
                    if ui.button(label(icon::ARROW_UP, "Higher")).clicked() {
                        self.raise(area, 1);
                    }
                    if ui.button(label(icon::ARROW_DOWN, "Lower")).clicked() {
                        self.raise(area, -1);
                    }
                    let n = self.raised(area);
                    if n != 0 {
                        ui.label(RichText::new(format!("{n:+}")).weak());
                    }
                });
                let mut material = self.material(area);
                egui::ComboBox::from_id_salt("skin-shade-material")
                    .selected_text(format!("Material: {}", material.name()))
                    .show_ui(ui, |ui| {
                        for m in Material::ALL {
                            ui.selectable_value(&mut material, m, m.name());
                        }
                    });
                if material != self.material(area) {
                    self.set_material(area, material);
                }
            }
            None => {
                ui.label(
                    RichText::new(
                        "Click an area on the skin to raise or lower it, or to pick its material.",
                    )
                    .weak()
                    .small(),
                );
            }
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let mut job = label(icon::CHECK, "Apply");
            for section in &mut job.sections {
                section.format.color = theme.accent_text.0;
            }
            if ui
                .add(egui::Button::new(job).fill(theme.accent.0))
                .clicked()
            {
                self.apply(s, now);
            }
            if ui.button("Cancel").clicked() {
                self.cancel();
            }
        });
        if ui
            .button(label(icon::STAMP, "Bake shading…"))
            .on_hover_text("Paint the shading into the layers for good")
            .clicked()
        {
            self.confirm_bake = true;
        }
        if self.confirm_bake {
            let modal =
                egui::Modal::new(egui::Id::unique("skin-bake-confirm")).show(ui.ctx(), |ui| {
                    ui.set_width(320.0);
                    ui.label(RichText::new("Bake the shading?").strong());
                    ui.label(
                        "The Auto-shade and your lighter/darker strokes become part of the \
                     paint, so the next Auto-shade starts from scratch. You can undo it.",
                    );
                    ui.add_space(8.0);
                    let mut answer = None;
                    ui.horizontal(|ui| {
                        if ui.button("Bake").clicked() {
                            answer = Some(true);
                        }
                        if ui.button("Cancel").clicked() {
                            answer = Some(false);
                        }
                    });
                    answer
                });
            match modal.inner {
                Some(true) => self.bake(s, now),
                Some(false) => self.confirm_bake = false,
                None if modal.should_close() => self.confirm_bake = false,
                None => {}
            }
        }
    }

    /// The panel while closed: the button that opens it, the on/off
    /// switch and the "out of date" note.
    fn closed(&mut self, ui: &mut egui::Ui, theme: &Theme, s: &mut Session, now: Instant) {
        ui.horizontal(|ui| {
            let mut job = label(icon::SUN, "Auto-shade");
            for section in &mut job.sections {
                section.format.color = theme.accent_text.0;
            }
            if ui
                .add(egui::Button::new(job).fill(theme.accent.0))
                .on_hover_text("LOTC-style shading: presets, materials, light")
                .clicked()
            {
                self.open_for(&s.doc);
            }
            if s.doc.shade_stale {
                let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), egui::Sense::hover());
                ui.painter().circle_filled(r.center(), 4.0, theme.accent.0);
                ui.label(RichText::new("out of date").weak().small())
                    .on_hover_text("The paint changed since the shading was applied");
            }
        });
        if !s.doc.shade.is_empty() {
            let mut on = s.doc.shade_on;
            if ui
                .checkbox(&mut on, "Show Auto-shade")
                .on_hover_text("Hide the shading without losing it")
                .changed()
            {
                s.edit(now, |d| d.shade_on = on);
            }
        }
    }
}

/// The texels of every patch of `area` in `doc`.
fn area_texels(doc: &SkinDoc, (layer, color): Area) -> Vec<(u32, u32)> {
    let (regions, _) = shade::regions(doc);
    regions
        .into_iter()
        .filter(|r| r.layer == layer && r.color == color)
        .flat_map(|r| r.texels)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skin::layout::Model;
    use crate::skin::session::Session;
    use crate::skin::tools::{self, Brush, Tool};
    use std::time::Instant;

    /// A session with a flat shirt and a belt across it.
    fn painted(dir: &std::path::Path) -> Session {
        let mut s = Session::new_empty(dir, Model::Classic).unwrap();
        let shirt = Brush {
            color: [70, 130, 180, 255],
            ..Brush::default()
        };
        let belt = Brush {
            color: [60, 40, 20, 255],
            ..Brush::default()
        };
        s.edit(Instant::now(), |d| {
            tools::fill(d, 22, 24, shirt.color, tools::Mirror::default());
            for x in 20..=27 {
                tools::stamp(d, Tool::Pencil, &belt, x, 30, 0);
            }
        });
        s
    }

    #[test]
    fn preview_recomputed_only_on_change() {
        let dir = tempfile::tempdir().unwrap();
        let s = painted(dir.path());
        let mut p = ShadePanel::default();
        p.open_for(&s.doc);
        p.preview(&s.doc);
        p.preview(&s.doc);
        assert_eq!(p.computed, 1, "same inputs: computed once");
        p.settings.strength = 0.9;
        p.preview(&s.doc);
        p.preview(&s.doc);
        assert_eq!(p.computed, 2, "a slider change computes again, once");
        p.raise((0, [70, 130, 180]), 1);
        p.preview(&s.doc);
        assert_eq!(p.computed, 3, "a height change computes again");
        let mut painted_more = s.doc.clone();
        painted_more.layers[0]
            .pixels
            .put_pixel(8, 20, image::Rgba([1, 2, 3, 255]));
        p.preview(&painted_more);
        assert_eq!(p.computed, 4, "new paint computes again");
        let map = p.preview(&s.doc).clone();
        assert!(!map.is_empty());
    }

    #[test]
    fn cancel_leaves_doc_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let s = painted(dir.path());
        let before = s.doc.clone();
        let mut p = ShadePanel::default();
        p.open_for(&s.doc);
        p.settings.sun = [1.0, 0.0, 0.0];
        p.raise((0, [60, 40, 20]), 2);
        p.preview(&s.doc);
        p.cancel();
        assert!(!p.open);
        assert_eq!(s.doc, before);
    }

    #[test]
    fn apply_is_one_undo_step() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = painted(dir.path());
        let before = s.doc.clone();
        let mut p = ShadePanel::default();
        p.open_for(&s.doc);
        p.settings.strength = 0.8;
        p.raise((0, [60, 40, 20]), 1);
        let now = Instant::now();
        p.apply(&mut s, now);
        assert!(!p.open, "Apply closes the panel");
        assert!(!s.doc.shade.is_empty());
        assert_eq!(s.doc.settings.strength, 0.8);
        assert_eq!(s.doc.heights.len(), 1);
        assert!(!s.doc.shade_stale);
        assert_eq!(s.doc.shade, crate::skin::shade::auto_shade(&s.doc));
        assert!(s.undo(now));
        assert_eq!(s.doc, before, "one undo step takes all of it back");
    }

    #[test]
    fn bake_is_one_undo_step_and_clears_the_shading() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = painted(dir.path());
        let before = s.doc.clone();
        let mut p = ShadePanel::default();
        p.open_for(&s.doc);
        let now = Instant::now();
        p.bake(&mut s, now);
        assert!(s.doc.shade.is_empty(), "the shading is now in the paint");
        assert_ne!(s.doc.layers, before.layers);
        assert!(s.undo(now));
        assert_eq!(s.doc, before);
    }

    #[test]
    fn preset_fills_sliders_and_reset_restores() {
        let dir = tempfile::tempdir().unwrap();
        let s = painted(dir.path());
        let mut p = ShadePanel::default();
        p.open_for(&s.doc);
        p.settings.sun = [1.0, 0.0, 0.0];
        p.use_preset(Preset::RichArtistic);
        let rich = ShadeSettings::for_preset(Preset::RichArtistic);
        assert_eq!(p.settings.strength, rich.strength);
        assert_eq!(p.settings.preset, Preset::RichArtistic);
        assert_eq!(p.settings.sun, [1.0, 0.0, 0.0], "the light direction stays");
        p.settings.ao = 0.0;
        p.raise((0, [60, 40, 20]), 2);
        p.set_material((0, [60, 40, 20]), Material::Leather);
        p.reset();
        assert_eq!(p.settings, rich);
        assert!(p.heights.is_empty() && p.materials.is_empty());
    }

    #[test]
    fn material_pick_changes_preview_once() {
        let dir = tempfile::tempdir().unwrap();
        let s = painted(dir.path());
        let mut p = ShadePanel::default();
        p.open_for(&s.doc);
        let before = p.preview(&s.doc).clone();
        let area = (0, [70, 130, 180]);
        p.set_material(area, Material::Metal);
        assert_eq!(p.material(area), Material::Metal);
        let after = p.preview(&s.doc).clone();
        p.preview(&s.doc);
        assert_eq!(p.computed, 2, "computed once per change");
        assert_ne!(before, after, "metal shades differently");
        p.set_material(area, Material::Auto);
        assert!(p.materials.is_empty(), "Auto removes the pick");
    }

    #[test]
    fn apply_stores_materials() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = painted(dir.path());
        let mut p = ShadePanel::default();
        p.open_for(&s.doc);
        p.set_material((0, [60, 40, 20]), Material::Leather);
        p.apply(&mut s, Instant::now());
        assert_eq!(s.doc.materials.len(), 1);
        assert_eq!(s.doc.shade, crate::skin::shade::auto_shade(&s.doc));
    }

    #[test]
    fn compare_and_original_show_other_pictures() {
        let dir = tempfile::tempdir().unwrap();
        let s = painted(dir.path());
        let mut p = ShadePanel::default();
        p.open_for(&s.doc);
        let preview = p.picture(&s.doc);
        assert_ne!(preview, s.doc.composite(), "the preview is shaded");
        p.comparing = true;
        assert_eq!(
            p.picture(&s.doc),
            s.doc.composite(),
            "held: the skin before"
        );
        p.comparing = false;
        p.original = true;
        let (bare, _) = s.doc.flatten();
        assert_eq!(p.picture(&s.doc), bare, "the paint without shading");
    }

    #[test]
    fn shade_off_hides_but_keeps_the_map() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = painted(dir.path());
        let mut p = ShadePanel::default();
        p.open_for(&s.doc);
        let now = Instant::now();
        p.apply(&mut s, now);
        let shaded = s.doc.composite();
        s.edit(now, |d| d.shade_on = false);
        let (bare, _) = s.doc.flatten();
        assert_eq!(s.doc.composite(), bare);
        assert!(!s.doc.shade.is_empty(), "the shading is kept");
        s.edit(now, |d| d.shade_on = true);
        assert_eq!(s.doc.composite(), shaded);
    }
}
