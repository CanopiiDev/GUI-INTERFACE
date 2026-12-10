//! The Auto-shade panel: sun, sliders and heights are tried out on a
//! preview first; Apply stores the result in the skin as one undo step.
//!
//! While the panel is open the editor shows the preview, draws a sun in
//! the 3D view that can be dragged around the player, and a click on the
//! skin picks an area for ↑ / ↓ instead of painting.

use std::time::Instant;

use eframe::egui::{self, RichText, vec2};
use egui_phosphor::regular as icon;

use super::editor::label;
use crate::skin::doc::{HeightOverride, PaintLayer, ShadeMap, ShadeSettings, SkinDoc, normalize};
use crate::skin::layout::{Model, SKIN};
use crate::skin::session::Session;
use crate::skin::shade;
use crate::theme::Theme;

/// What a preview was made from; a new one is made only when this changes.
#[derive(Clone, PartialEq)]
struct Key {
    settings: ShadeSettings,
    heights: Vec<HeightOverride>,
    model: Model,
    layers: Vec<PaintLayer>,
}

/// An area for ↑ / ↓: a layer and a colour (all its patches go together).
pub type Area = (usize, [u8; 3]);

/// How far an area can be raised or lowered by hand.
const MAX_RAISE: i8 = 8;

/// The quick sun positions (seen from the front: the player's right arm is
/// on the left of the screen).
const PRESETS: [(&str, [f32; 3]); 4] = [
    ("Above", [0.0, 1.0, -0.3]),
    ("Top-left", [-0.6, 0.8, -0.4]),
    ("Top-right", [0.6, 0.8, -0.4]),
    ("Front", [0.0, 0.35, -1.0]),
];

/// The panel's state.
#[derive(Default)]
pub struct ShadePanel {
    pub open: bool,
    /// The settings and heights being tried.
    pub settings: ShadeSettings,
    pub heights: Vec<HeightOverride>,
    /// The area picked for ↑ / ↓, and its texels (for the outline).
    pub selected: Option<Area>,
    pub marked: Vec<(u32, u32)>,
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
        self.marked.clear();
    }

    /// `doc` with the settings and heights being tried.
    fn trial(&self, doc: &SkinDoc) -> SkinDoc {
        let mut d = doc.clone();
        d.settings = self.settings.clone();
        d.heights = self.heights.clone();
        d
    }

    /// The shading the panel would apply to `doc`; made again only when
    /// the sun, a slider, a height or the paint changed.
    pub fn preview(&mut self, doc: &SkinDoc) -> &ShadeMap {
        let key = Key {
            settings: self.settings.clone(),
            heights: self.heights.clone(),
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

    /// Picks the area under texel (x, y) of `doc` for ↑ / ↓.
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

    /// Stores the preview in the skin (one undo step) and closes.
    pub fn apply(&mut self, s: &mut Session, now: Instant) {
        let map = self.preview(&s.doc).clone();
        let (settings, heights) = (self.settings.clone(), self.heights.clone());
        s.edit(now, |d| {
            d.shade = map;
            d.settings = settings;
            d.heights = heights;
            d.shade_stale = false;
        });
        self.cancel();
    }

    /// Applies the preview and paints all shading into the layers for good
    /// (one undo step), then closes.
    pub fn bake(&mut self, s: &mut Session, now: Instant) {
        let map = self.preview(&s.doc).clone();
        let (settings, heights) = (self.settings.clone(), self.heights.clone());
        s.edit(now, |d| {
            d.shade = map;
            d.settings = settings;
            d.heights = heights;
            d.bake();
        });
        self.cancel();
    }

    /// The panel in the editor's right column.
    pub fn show(&mut self, ui: &mut egui::Ui, theme: &Theme, s: &mut Session, now: Instant) {
        if !self.open {
            ui.horizontal(|ui| {
                let mut job = label(icon::SUN, "Auto-shade");
                for section in &mut job.sections {
                    section.format.color = theme.accent_text.0;
                }
                if ui
                    .add(egui::Button::new(job).fill(theme.accent.0))
                    .on_hover_text("Light, shadow and texture from one sun")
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
            return;
        }
        ui.label(RichText::new("Light from").weak());
        ui.horizontal_wrapped(|ui| {
            for (name, sun) in PRESETS {
                if ui.small_button(name).clicked() {
                    self.settings.sun = normalize(sun);
                }
            }
        });
        ui.label(
            RichText::new("Or drag the sun in the 3D view.")
                .weak()
                .small(),
        );
        ui.add_space(4.0);
        ui.spacing_mut().slider_width = 110.0;
        let set = &mut self.settings;
        egui::Grid::new("skin-shade-sliders")
            .num_columns(2)
            .show(ui, |ui| {
                ui.label("Strength");
                ui.add(egui::Slider::new(&mut set.strength, 0.0..=1.0));
                ui.end_row();
                ui.label("Texture");
                ui.add(egui::Slider::new(&mut set.texture, 0.0..=1.0));
                ui.end_row();
                ui.label("Colour shift")
                    .on_hover_text("Shadows lean blue, light leans yellow");
                ui.add(egui::Slider::new(&mut set.color_shift, 0.0..=1.0));
                ui.end_row();
            });
        ui.add_space(6.0);
        ui.label(RichText::new("Heights").weak());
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
            }
            None => {
                ui.label(
                    RichText::new("Click an area on the skin to raise or lower it.")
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
            tools::fill(d, 22, 24, shirt.color, false);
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
}
