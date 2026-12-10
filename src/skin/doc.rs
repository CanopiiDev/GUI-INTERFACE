//! A skin being edited: its paint layers, the auto-shade result, the hand
//! shading ("lighter / darker" brush) and the settings that go with it.
//!
//! What the player finally wears is the *composite*: the visible layers
//! stacked, then the auto-shade on pixels of layers that take it, then the
//! hand shading on everything.

use image::{Rgba, RgbaImage};
use serde::{Deserialize, Serialize};

use super::layout::{Model, SKIN};

/// Number of texels in a skin.
pub const TEXELS: usize = (SKIN * SKIN) as usize;

/// One paint layer.
#[derive(Clone, Debug, PartialEq)]
pub struct PaintLayer {
    pub name: String,
    pub visible: bool,
    /// 0 (invisible) to 1 (as painted).
    pub opacity: f32,
    /// Whether Auto-shade may shade this layer's pixels. Off for layers of
    /// hand-shaded work.
    pub shaded: bool,
    /// Locked: no tool paints on it.
    pub locked: bool,
    pub pixels: RgbaImage,
}

impl PaintLayer {
    /// An empty (transparent) layer.
    pub fn new(name: impl Into<String>) -> Self {
        PaintLayer {
            name: name.into(),
            visible: true,
            opacity: 1.0,
            shaded: true,
            locked: false,
            pixels: RgbaImage::new(SKIN, SKIN),
        }
    }
}

/// A starting point for the Auto-shade sliders.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Preset {
    /// Low contrast, gentle highlights, subtle shadows: classic LOTC.
    #[default]
    SoftLotc,
    /// More depth: clearer highlights, folds and hair strands.
    DetailedLotc,
    /// Expressive: deeper shadows and richer colour.
    RichArtistic,
}

impl Preset {
    pub const ALL: [Preset; 3] = [Preset::SoftLotc, Preset::DetailedLotc, Preset::RichArtistic];

    /// The name shown in the panel.
    pub fn name(self) -> &'static str {
        match self {
            Preset::SoftLotc => "Soft LOTC",
            Preset::DetailedLotc => "Detailed LOTC",
            Preset::RichArtistic => "Rich Artistic",
        }
    }
}

/// What an area is made of; each shades differently.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Material {
    /// Guessed from the colour and where the area is.
    #[default]
    Auto,
    Skin,
    Hair,
    Fabric,
    Leather,
    Metal,
    Armour,
    Fur,
    Cloth,
}

impl Material {
    pub const ALL: [Material; 9] = [
        Material::Auto,
        Material::Skin,
        Material::Hair,
        Material::Fabric,
        Material::Leather,
        Material::Metal,
        Material::Armour,
        Material::Fur,
        Material::Cloth,
    ];

    /// The name shown in the panel.
    pub fn name(self) -> &'static str {
        match self {
            Material::Auto => "Auto",
            Material::Skin => "Skin",
            Material::Hair => "Hair",
            Material::Fabric => "Fabric",
            Material::Leather => "Leather",
            Material::Metal => "Metal",
            Material::Armour => "Armour",
            Material::Fur => "Fur",
            Material::Cloth => "Cloth",
        }
    }
}

/// "This colour area is leather / metal / …" — picked in the Auto-shade
/// panel, stored per (layer, colour) like the heights.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MaterialOverride {
    pub layer: usize,
    pub color: [u8; 3],
    pub material: Material,
}

/// How Auto-shade shades the skin. All sliders run 0..1 unless noted.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShadeSettings {
    /// The preset the sliders started from.
    pub preset: Preset,
    /// Direction *toward* the light, in model space (y up, the player faces
    /// −z). It only leans the shading; it never leaves a side dark.
    pub sun: [f32; 3],
    /// Overall shading intensity.
    pub strength: f32,
    /// How strong the highlights are.
    pub highlight: f32,
    /// How deep the shadows are.
    pub shadow: f32,
    /// Ambient occlusion: darkening next to raised areas (belts, hair,
    /// the overlay).
    pub ao: f32,
    /// Colour variation: a little fixed texture, like hand-placed pixels.
    pub texture: f32,
    /// Hue shift: shadows turn cooler (toward red / blue), light warmer.
    pub color_shift: f32,
    /// How much shadows gain and highlights lose saturation.
    pub saturation: f32,
    /// Spread between the lightest and darkest steps (0.5 = as measured).
    pub contrast: f32,
    /// Softer edges: less darkening at the borders of an area.
    pub softness: f32,
    /// How much the light direction counts (cast shadows, one side
    /// lighter).
    pub light: f32,
    /// −1 (cool light, warm shadows) .. 1 (warm light, cool shadows).
    pub temperature: f32,
}

impl Default for ShadeSettings {
    fn default() -> Self {
        ShadeSettings::for_preset(Preset::SoftLotc)
    }
}

impl ShadeSettings {
    /// The slider values of `preset`, with the default light direction.
    pub fn for_preset(preset: Preset) -> Self {
        let base = ShadeSettings {
            preset,
            sun: normalize([-0.4, 0.8, -0.45]),
            strength: 0.55,
            highlight: 0.5,
            shadow: 0.5,
            ao: 0.3,
            texture: 0.15,
            color_shift: 0.4,
            saturation: 0.5,
            contrast: 0.5,
            softness: 0.6,
            light: 0.3,
            temperature: 0.2,
        };
        match preset {
            Preset::SoftLotc => base,
            Preset::DetailedLotc => ShadeSettings {
                strength: 0.65,
                highlight: 0.65,
                shadow: 0.6,
                ao: 0.55,
                texture: 0.2,
                color_shift: 0.5,
                contrast: 0.6,
                softness: 0.4,
                light: 0.4,
                ..base
            },
            Preset::RichArtistic => ShadeSettings {
                strength: 0.7,
                highlight: 0.75,
                shadow: 0.75,
                ao: 0.6,
                texture: 0.25,
                color_shift: 0.75,
                saturation: 0.8,
                contrast: 0.75,
                softness: 0.3,
                light: 0.5,
                temperature: 0.35,
                ..base
            },
        }
    }
}

/// `v` scaled to length 1 (or straight up if it has no length).
pub fn normalize(v: [f32; 3]) -> [f32; 3] {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if len < 1e-6 {
        [0.0, 1.0, 0.0]
    } else {
        [v[0] / len, v[1] / len, v[2] / len]
    }
}

/// Per-texel lightness, hue and saturation shifts (0 = unchanged), one per
/// texel.
#[derive(Clone, Debug, PartialEq)]
pub struct ShadeMap {
    /// −127 (much darker) to 127 (much lighter).
    pub light: Vec<i8>,
    /// −127 (toward blue) to 127 (toward yellow).
    pub hue: Vec<i8>,
    /// −127 (greyer) to 127 (more saturated).
    pub sat: Vec<i8>,
}

impl Default for ShadeMap {
    fn default() -> Self {
        ShadeMap {
            light: vec![0; TEXELS],
            hue: vec![0; TEXELS],
            sat: vec![0; TEXELS],
        }
    }
}

impl ShadeMap {
    /// Whether nothing is shaded.
    pub fn is_empty(&self) -> bool {
        self.light
            .iter()
            .chain(&self.hue)
            .chain(&self.sat)
            .all(|&v| v == 0)
    }
}

/// "This colour area sits higher / lower" — set with the ↑ / ↓ buttons.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HeightOverride {
    /// The layer the area is painted on.
    pub layer: usize,
    /// The area's colour.
    pub color: [u8; 3],
    /// Steps up (positive) or down (negative) from the guessed height.
    pub height: i8,
}

/// A skin being edited.
#[derive(Clone, Debug, PartialEq)]
pub struct SkinDoc {
    pub name: String,
    pub model: Model,
    /// Bottom layer first.
    pub layers: Vec<PaintLayer>,
    /// The layer the tools paint on.
    pub active: usize,
    /// The last Auto-shade result.
    pub shade: ShadeMap,
    /// Hand shading (lighter / darker brush), one lightness per texel.
    pub hand: Vec<i8>,
    pub settings: ShadeSettings,
    pub heights: Vec<HeightOverride>,
    /// Materials picked by hand for (layer, colour) areas.
    pub materials: Vec<MaterialOverride>,
    /// The skin's own colours.
    pub palette: Vec<[u8; 4]>,
    /// The layers changed since Auto-shade was applied.
    pub shade_stale: bool,
    /// Whether the Auto-shade shows (off: kept, but not drawn or exported).
    pub shade_on: bool,
}

impl SkinDoc {
    /// A blank skin with one empty layer.
    pub fn new(name: impl Into<String>, model: Model) -> Self {
        SkinDoc {
            name: name.into(),
            model,
            layers: vec![PaintLayer::new("Layer 1")],
            active: 0,
            shade: ShadeMap::default(),
            hand: vec![0; TEXELS],
            settings: ShadeSettings::default(),
            heights: Vec::new(),
            materials: Vec::new(),
            palette: Vec::new(),
            shade_stale: false,
            shade_on: true,
        }
    }

    /// The visible layers stacked (with their opacity), and for every texel
    /// the topmost layer that shows there (`None` where nothing does).
    pub fn flatten(&self) -> (RgbaImage, Vec<Option<usize>>) {
        let mut out = RgbaImage::new(SKIN, SKIN);
        let mut top = vec![None; TEXELS];
        for (li, layer) in self.layers.iter().enumerate() {
            if !layer.visible || layer.opacity <= 0.0 {
                continue;
            }
            for (i, (dst, src)) in out.pixels_mut().zip(layer.pixels.pixels()).enumerate() {
                let a = src[3] as f32 / 255.0 * layer.opacity.min(1.0);
                if a <= 0.0 {
                    continue;
                }
                *dst = over(*dst, *src, a);
                top[i] = Some(li);
            }
        }
        (out, top)
    }

    /// What the player wears: layers, then Auto-shade on texels whose top
    /// layer takes it, then hand shading on all texels.
    pub fn composite(&self) -> RgbaImage {
        let (mut out, top) = self.flatten();
        for (i, p) in out.pixels_mut().enumerate() {
            let Some(layer) = top[i] else { continue };
            let shaded = self.layers[layer].shaded;
            p.0 = self.shade_texel(i, p.0, shaded);
        }
        out
    }

    /// Texel `i`'s colour `px` with the Auto-shade (if `shaded`) and the
    /// hand shading applied, alpha kept.
    fn shade_texel(&self, i: usize, px: [u8; 4], shaded: bool) -> [u8; 4] {
        let mut rgb = [px[0], px[1], px[2]];
        if shaded && self.shade_on {
            rgb = apply_shade(
                rgb,
                self.shade.light[i],
                self.shade.hue[i],
                self.shade.sat[i],
            );
        }
        rgb = apply_light(rgb, self.hand[i], 0);
        [rgb[0], rgb[1], rgb[2], px[3]]
    }

    /// Paints the shading into the layers for good (each texel's top layer)
    /// and clears both shade maps.
    pub fn bake(&mut self) {
        let (_, top) = self.flatten();
        for (i, layer) in top.into_iter().enumerate() {
            let Some(layer) = layer else { continue };
            let (x, y) = (i as u32 % SKIN, i as u32 / SKIN);
            let px = self.layers[layer].pixels.get_pixel(x, y).0;
            let shaded = self.layers[layer].shaded;
            let baked = self.shade_texel(i, px, shaded);
            self.layers[layer].pixels.put_pixel(x, y, Rgba(baked));
        }
        self.shade = ShadeMap::default();
        self.hand = vec![0; TEXELS];
        self.shade_stale = false;
    }
}

/// Moves layer `from` to position `to` (both bottom-first indices). The
/// selected layer and the height overrides follow their layers. Does
/// nothing when either index is out of range.
pub fn move_layer(doc: &mut SkinDoc, from: usize, to: usize) {
    let n = doc.layers.len();
    if from >= n || to >= n || from == to {
        return;
    }
    let layer = doc.layers.remove(from);
    doc.layers.insert(to, layer);
    // Where the layer that was at `i` is now.
    let moved = |i: usize| {
        if i == from {
            to
        } else if from < to && i > from && i <= to {
            i - 1
        } else if to < from && i >= to && i < from {
            i + 1
        } else {
            i
        }
    };
    doc.active = moved(doc.active);
    for h in &mut doc.heights {
        h.layer = moved(h.layer);
    }
    for m in &mut doc.materials {
        m.layer = moved(m.layer);
    }
}

/// Deletes layer `i`, unless it is the only one. Its height overrides go
/// with it; the selection stays on the same layer where it can.
pub fn remove_layer(doc: &mut SkinDoc, i: usize) {
    if doc.layers.len() <= 1 || i >= doc.layers.len() {
        return;
    }
    doc.layers.remove(i);
    doc.heights.retain(|h| h.layer != i);
    for h in &mut doc.heights {
        if h.layer > i {
            h.layer -= 1;
        }
    }
    doc.materials.retain(|m| m.layer != i);
    for m in &mut doc.materials {
        if m.layer > i {
            m.layer -= 1;
        }
    }
    if doc.active > i {
        doc.active -= 1;
    }
    doc.active = doc.active.min(doc.layers.len() - 1);
}

/// `rgb` made lighter or darker by `light` and shifted toward blue
/// (negative `hue`) or yellow (positive), in HSL. Used by the hand shading.
pub fn apply_light(rgb: [u8; 3], light: i8, hue: i8) -> [u8; 3] {
    if light == 0 && hue == 0 {
        return rgb;
    }
    let (mut h, mut s, mut l) = rgb_to_hsl(rgb);
    l = (l + light as f32 / 127.0 * 0.5).clamp(0.0, 1.0);
    // Darker also means a little less saturated, so shadows go a deeper,
    // softer tone instead of a louder one (HSL keeps the saturation).
    if light < 0 {
        s *= 1.0 - light.unsigned_abs() as f32 / 127.0 * 0.5;
    }
    if hue != 0 {
        let amount = hue.unsigned_abs() as f32 / 127.0;
        // Shadows lean toward blue (240°), light toward yellow (60°).
        let target = if hue < 0 { 240.0 } else { 60.0 };
        let diff = (target - h + 540.0) % 360.0 - 180.0; // shortest way, −180..180
        let step = (amount * 30.0).min(diff.abs());
        h = (h + step * diff.signum() + 360.0) % 360.0;
        // Warm light gets a touch richer; shadows only turn.
        if hue > 0 {
            s = (s + amount * 0.15).min(1.0);
        }
    }
    hsl_to_rgb(h, s, l)
}

/// `rgb` with an Auto-shade step: `light` as in [`apply_light`], `hue`
/// toward blue (negative) or yellow (positive), `sat` more (positive) or
/// less saturated.
///
/// Unlike the hand brush it protects the ends: light added to an
/// almost-white pixel and dark added to an almost-black one shrink, so
/// whites never burn out and blacks keep their detail. A grey pixel that
/// is shifted gets a faint tint of the target hue (grey-blue shadows on
/// white cloth) instead of nothing.
pub fn apply_shade(rgb: [u8; 3], light: i8, hue: i8, sat: i8) -> [u8; 3] {
    if light == 0 && hue == 0 && sat == 0 {
        return rgb;
    }
    let (mut h, mut s, mut l) = rgb_to_hsl(rgb);
    let mut dl = light as f32 / 127.0 * 0.5;
    // Room left toward white / black; less room, smaller step.
    if dl > 0.0 {
        dl *= ((1.0 - l) / 0.35).clamp(0.0, 1.0);
        // Highlights stop short of pure white.
        dl = dl.min((0.96 - l).max(0.0));
    } else {
        dl *= (l / 0.3).clamp(0.25, 1.0);
        // Shadows never take more than 40% of the lightness: blacks keep
        // their detail.
        dl = dl.max(-l * 0.4);
    }
    l = (l + dl).clamp(0.0, 1.0);
    if hue != 0 {
        let amount = hue.unsigned_abs() as f32 / 127.0;
        let target = if hue < 0 { 240.0 } else { 60.0 };
        if s < 0.08 {
            // Grey: tint it instead of turning a hue it doesn't have, but
            // only faintly, and not near black (charcoal stays charcoal).
            if l > 0.22 {
                h = target;
                s = (s + amount * 0.2).min(0.12);
            }
        } else {
            let diff = (target - h + 540.0) % 360.0 - 180.0;
            let step = (amount * 30.0).min(diff.abs());
            h = (h + step * diff.signum() + 360.0) % 360.0;
        }
    }
    s = (s + sat as f32 / 127.0 * 0.5).clamp(0.0, 1.0);
    hsl_to_rgb(h, s, l)
}

/// `src` (with coverage `a`, 0..1) painted over `dst`.
fn over(dst: Rgba<u8>, src: Rgba<u8>, a: f32) -> Rgba<u8> {
    let da = dst[3] as f32 / 255.0;
    let out_a = a + da * (1.0 - a);
    if out_a <= 0.0 {
        return Rgba([0, 0, 0, 0]);
    }
    let mix = |s: u8, d: u8| {
        ((s as f32 * a + d as f32 * da * (1.0 - a)) / out_a)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    Rgba([
        mix(src[0], dst[0]),
        mix(src[1], dst[1]),
        mix(src[2], dst[2]),
        (out_a * 255.0).round() as u8,
    ])
}

/// RGB → hue (0..360), saturation and lightness (0..1).
pub fn rgb_to_hsl([r, g, b]: [u8; 3]) -> (f32, f32, f32) {
    let (r, g, b) = (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    let d = max - min;
    if d < 1e-6 {
        return (0.0, 0.0, l);
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs());
    let h = if max == r {
        60.0 * (((g - b) / d) % 6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    ((h + 360.0) % 360.0, s.clamp(0.0, 1.0), l)
}

/// Hue (0..360), saturation and lightness (0..1) → RGB.
pub fn hsl_to_rgb(h: f32, s: f32, l: f32) -> [u8; 3] {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = (h % 360.0) / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r, g, b) = match hp as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    let to = |v: f32| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    [to(r), to(g), to(b)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grey_shadows_get_a_faint_cool_tint_but_charcoal_stays_neutral() {
        let [r, g, b] = apply_shade([235, 235, 235], -20, -40, 0);
        assert!(b > r && b > g, "white cloth: grey-blue shadow {r} {g} {b}");
        assert!(b as i32 - r as i32 <= 20, "only faint: {r} {g} {b}");
        let [r, g, b] = apply_shade([30, 30, 30], -10, -40, 0);
        assert!(r == g && g == b, "charcoal stays neutral: {r} {g} {b}");
    }

    #[test]
    fn shade_protects_white_and_black() {
        assert_ne!(apply_shade([250, 250, 250], 60, 0, 0), [255, 255, 255]);
        assert_ne!(apply_shade([8, 8, 8], -60, 0, 0), [0, 0, 0]);
    }

    fn named(names: &[&str]) -> SkinDoc {
        let mut d = SkinDoc::new("t", Model::Classic);
        d.layers = names.iter().map(|n| PaintLayer::new(*n)).collect();
        d
    }

    fn names(d: &SkinDoc) -> Vec<&str> {
        d.layers.iter().map(|l| l.name.as_str()).collect()
    }

    #[test]
    fn layer_move_keeps_active_layer_selected() {
        let mut d = named(&["A", "B", "C"]);
        d.active = 0;
        d.heights.push(HeightOverride {
            layer: 1,
            color: [1, 2, 3],
            height: 2,
        });
        move_layer(&mut d, 0, 2);
        assert_eq!(names(&d), ["B", "C", "A"]);
        assert_eq!(d.active, 2, "the moved layer stays selected");
        assert_eq!(d.heights[0].layer, 0, "B's height override follows B");
        d.active = 0; // B
        move_layer(&mut d, 2, 0);
        assert_eq!(names(&d), ["A", "B", "C"]);
        assert_eq!(d.active, 1, "B is still the selected layer");
        move_layer(&mut d, 1, 9);
        assert_eq!(names(&d), ["A", "B", "C"], "out of range does nothing");
    }

    #[test]
    fn remove_layer_keeps_the_last_one_and_fixes_indices() {
        let mut d = named(&["A", "B", "C"]);
        d.active = 2;
        d.heights = vec![
            HeightOverride {
                layer: 0,
                color: [0; 3],
                height: 1,
            },
            HeightOverride {
                layer: 2,
                color: [0; 3],
                height: 1,
            },
        ];
        remove_layer(&mut d, 0);
        assert_eq!(names(&d), ["B", "C"]);
        assert_eq!(d.active, 1, "C stays selected");
        assert_eq!(d.heights.len(), 1, "A's override is gone");
        assert_eq!(d.heights[0].layer, 1);
        remove_layer(&mut d, 1);
        assert_eq!(d.active, 0);
        remove_layer(&mut d, 0);
        assert_eq!(names(&d), ["B"], "the last layer stays");
    }

    fn layer(name: &str, color: [u8; 4]) -> PaintLayer {
        let mut l = PaintLayer::new(name);
        for p in l.pixels.pixels_mut() {
            *p = Rgba(color);
        }
        l
    }

    #[test]
    fn new_doc_is_blank_classic_one_layer() {
        let d = SkinDoc::new("Untitled skin", Model::Classic);
        assert_eq!(d.name, "Untitled skin");
        assert_eq!(d.model, Model::Classic);
        assert_eq!(d.layers.len(), 1);
        assert_eq!(d.layers[0].name, "Layer 1");
        assert_eq!(d.active, 0);
        assert!(d.composite().pixels().all(|p| p[3] == 0));
        assert_eq!(d.hand.len(), TEXELS);
        assert!(d.shade.is_empty());
        assert!(!d.shade_stale);
    }

    #[test]
    fn hidden_layer_left_out_of_composite() {
        let mut d = SkinDoc::new("s", Model::Classic);
        d.layers = vec![layer("a", [200, 0, 0, 255]), layer("b", [0, 0, 200, 255])];
        d.layers[1].visible = false;
        assert_eq!(d.composite().get_pixel(8, 8), &Rgba([200, 0, 0, 255]));
        let (_, top) = d.flatten();
        assert_eq!(top[8 * 64 + 8], Some(0));
    }

    #[test]
    fn opacity_blends() {
        let mut d = SkinDoc::new("s", Model::Classic);
        d.layers = vec![layer("a", [0, 0, 0, 255]), layer("b", [200, 200, 200, 255])];
        d.layers[1].opacity = 0.5;
        let p = *d.composite().get_pixel(8, 8);
        assert!((99..=101).contains(&p[0]), "{p:?}");
        assert_eq!(p[3], 255);
    }

    #[test]
    fn unshaded_layer_pixels_ignore_shade() {
        let mut d = SkinDoc::new("s", Model::Classic);
        let mut top = PaintLayer::new("hand work");
        top.shaded = false;
        top.pixels.put_pixel(8, 8, Rgba([150, 150, 150, 255]));
        d.layers = vec![layer("base", [150, 150, 150, 255]), top];
        d.shade.light = vec![-60; TEXELS];
        let out = d.composite();
        assert_eq!(out.get_pixel(8, 8), &Rgba([150, 150, 150, 255]));
        assert!(out.get_pixel(9, 8)[0] < 150);
    }

    #[test]
    fn hand_applies_on_top_of_everything() {
        let mut d = SkinDoc::new("s", Model::Classic);
        let mut top = layer("hand work", [150, 150, 150, 255]);
        top.shaded = false;
        d.layers = vec![top];
        d.hand[8 * 64 + 8] = -60;
        let out = d.composite();
        assert!(out.get_pixel(8, 8)[0] < 150);
        assert_eq!(out.get_pixel(9, 8), &Rgba([150, 150, 150, 255]));
    }

    #[test]
    fn bake_moves_shade_and_hand_into_layers() {
        let mut d = SkinDoc::new("s", Model::Classic);
        d.layers = vec![layer("a", [120, 160, 90, 255]), layer("b", [0, 0, 0, 0])];
        d.layers[1]
            .pixels
            .put_pixel(20, 20, Rgba([40, 60, 200, 255]));
        for i in 0..TEXELS {
            d.shade.light[i] = (i % 90) as i8 - 45;
            d.shade.hue[i] = (i % 50) as i8 - 25;
            d.hand[i] = (i % 30) as i8 - 15;
        }
        d.shade_stale = true;
        let before = d.composite();
        d.bake();
        assert_eq!(d.composite(), before);
        assert!(d.shade.is_empty());
        assert!(d.hand.iter().all(|&v| v == 0));
        assert!(!d.shade_stale);
    }

    #[test]
    fn darkening_mutes_the_colour_a_little() {
        // Skin tone in shadow should go a deeper, softer brown, not a
        // brighter orange.
        let skin = [222, 172, 132];
        let (_, s0, _) = rgb_to_hsl(skin);
        let (_, s1, l1) = rgb_to_hsl(apply_light(skin, -50, 0));
        assert!(s1 < s0 - 0.05, "saturation {s0} -> {s1}");
        assert!(l1 < rgb_to_hsl(skin).2, "still darker");
        // Lightening leaves the saturation alone.
        let (_, s2, _) = rgb_to_hsl(apply_light(skin, 30, 0));
        assert!((s2 - s0).abs() < 0.03);
    }

    #[test]
    fn apply_light_neutral_is_identity() {
        for rgb in [[0, 0, 0], [255, 255, 255], [12, 200, 77], [128, 64, 32]] {
            assert_eq!(apply_light(rgb, 0, 0), rgb);
        }
        assert!(apply_light([100, 100, 100], 40, 0)[0] > 100);
        assert!(apply_light([100, 100, 100], -40, 0)[0] < 100);
        // Shadows lean toward blue (240°), light toward yellow (60°).
        let to = |rgb, target: f32| {
            let (h, _, _) = rgb_to_hsl(rgb);
            ((target - h + 540.0) % 360.0 - 180.0).abs()
        };
        let skin = [150, 120, 100];
        assert!(to(apply_light(skin, -40, -80), 240.0) < to(skin, 240.0));
        let grass = [60, 150, 60];
        assert!(to(apply_light(grass, 40, 80), 60.0) < to(grass, 60.0));
    }
}
