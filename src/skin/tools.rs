//! The paint tools. They all work in texture coordinates (0..64) and never
//! paint outside the face a texel belongs to, so a big brush at the edge of
//! an arm doesn't spill onto the leg next to it in the texture.

use image::Rgba;

use super::doc::{SkinDoc, apply_light, hsl_to_rgb, rgb_to_hsl};
use super::layout::{SKIN, Texel, cuboids, mirror, texel_at};
use super::select::Selection;

/// A tool in the editor's tool column.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tool {
    #[default]
    Pencil,
    Eraser,
    Fill,
    Eyedropper,
    /// Hand shading: lighter.
    Lighten,
    /// Hand shading: darker.
    Darken,
    /// Paints the colour with small random light/dark variations.
    Noise,
    /// Shifts the hue, saturation and lightness of what is painted.
    HslShift,
    /// Picks texels to work on (by colour, lasso or block).
    Select,
    /// A straight line from where the drag starts to where it ends.
    Line,
    /// A rectangle outline between the drag's corners.
    Rect,
    /// Drags the selected texels of the active layer.
    Move,
}

/// How the HSL shift brush changes a colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HslShift {
    /// Degrees around the colour wheel, −180..180.
    pub hue: f32,
    /// −1 (grey) .. 1 (fully saturated); 0 leaves it.
    pub saturation: f32,
    /// −1 (black) .. 1 (white); 0 leaves it.
    pub lightness: f32,
}

impl Default for HslShift {
    fn default() -> Self {
        HslShift {
            hue: 0.0,
            saturation: 0.0,
            lightness: 0.0,
        }
    }
}

/// `rgb` shifted by `shift`.
pub fn shift_hsl(rgb: [u8; 3], shift: &HslShift) -> [u8; 3] {
    // Toward 1 for a positive amount, toward 0 for a negative one, in
    // proportion: +50 % goes half way to the most there is.
    let toward = |v: f32, k: f32| {
        let k = k.clamp(-1.0, 1.0);
        if k >= 0.0 {
            v + (1.0 - v) * k
        } else {
            v * (1.0 + k)
        }
    };
    let (h, s, l) = rgb_to_hsl(rgb);
    hsl_to_rgb(
        (h + shift.hue).rem_euclid(360.0),
        toward(s, shift.saturation),
        toward(l, shift.lightness),
    )
}

/// Where a stroke may paint, and which texels it already changed.
#[derive(Debug, Default)]
pub struct Limit<'a> {
    /// Only these texels (the selection), if any.
    pub only: Option<&'a Selection>,
    /// The texels this stroke has shifted, so the HSL shift brush changes
    /// each texel once per stroke.
    pub done: Option<&'a mut Selection>,
}

/// Which mirror copies a dab also paints. They combine: with all three
/// on, one dab paints up to eight texels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mirror {
    /// Right ↔ left of the model (right arm ↔ left arm, …).
    pub sym: bool,
    /// Flipped left ↔ right within the same face.
    pub h: bool,
    /// Flipped top ↔ bottom within the same face.
    pub v: bool,
}

#[cfg(test)]
impl Mirror {
    /// Only the right ↔ left symmetry.
    pub const SYMMETRY: Mirror = Mirror {
        sym: true,
        h: false,
        v: false,
    };
}

/// Brush settings shared by the tools.
#[derive(Clone, Debug, PartialEq)]
pub struct Brush {
    /// Square brush, 1..=4 texels wide.
    pub size: u32,
    /// Which mirrored copies to paint too.
    pub mirror: Mirror,
    /// How strong the Noise tool varies the colour (0..1).
    pub noise: f32,
    pub color: [u8; 4],
    /// How much one Lighten / Darken dab changes the lightness.
    pub step: i8,
    /// What the HSL shift brush does.
    pub hsl: HslShift,
}

impl Default for Brush {
    fn default() -> Self {
        Brush {
            size: 1,
            mirror: Mirror::default(),
            noise: 0.35,
            color: [255, 138, 101, 255],
            step: 16,
            hsl: HslShift::default(),
        }
    }
}

/// One dab of `tool` at texel (`x`, `y`); `seed` varies the Noise tool.
#[cfg(test)]
pub fn stamp(doc: &mut SkinDoc, tool: Tool, brush: &Brush, x: u32, y: u32, seed: u64) {
    stamp_in(doc, tool, brush, x, y, seed, &mut Limit::default());
}

/// [`stamp`] within `limit`.
pub fn stamp_in(
    doc: &mut SkinDoc,
    tool: Tool,
    brush: &Brush,
    x: u32,
    y: u32,
    seed: u64,
    limit: &mut Limit,
) {
    let Some(t) = texel_at(doc.model, x, y) else {
        return;
    };
    let face = face_rect(doc, t);
    // A square of `size` texels around the texel, cut to its face.
    let n = brush.size.clamp(1, 4) as i64;
    let (lo, hi) = (-(n - 1) / 2, n / 2);
    let mut texels = Vec::new();
    for dy in lo..=hi {
        for dx in lo..=hi {
            let (px, py) = (x as i64 + dx, y as i64 + dy);
            if px >= 0 && py >= 0 && face.contains(px as u32, py as u32) {
                // Each texel is mirrored on its own, so the mirrored square
                // is an exact mirror image even for even sizes.
                texels.extend(with_mirror(doc, px as u32, py as u32, brush.mirror));
            }
        }
    }
    // Where the square and its mirror overlap, each texel gets one dab.
    texels.sort_unstable();
    texels.dedup();
    for (px, py) in texels {
        if limit.only.is_some_and(|sel| !sel.contains(px, py)) {
            continue;
        }
        if tool == Tool::HslShift
            && let Some(done) = limit.done.as_deref_mut()
        {
            if done.contains(px, py) {
                continue;
            }
            done.insert(px, py);
        }
        dab(doc, tool, brush, px, py, seed);
    }
}

/// `tool` on one texel.
fn dab(doc: &mut SkinDoc, tool: Tool, brush: &Brush, x: u32, y: u32, seed: u64) {
    let i = (y * SKIN + x) as usize;
    let active = doc.active.min(doc.layers.len() - 1);
    let layer = &mut doc.layers[active].pixels;
    match tool {
        Tool::Pencil => layer.put_pixel(x, y, Rgba(brush.color)),
        Tool::Eraser => layer.put_pixel(x, y, Rgba([0, 0, 0, 0])),
        Tool::Noise => {
            // −1..1, the same for the same seed and texel.
            let r = (hash(seed, x, y) % 2001) as f32 / 1000.0 - 1.0;
            let light = (r * brush.noise.clamp(0.0, 1.0) * 40.0).round() as i8;
            let [cr, cg, cb, ca] = brush.color;
            let [r, g, b] = apply_light([cr, cg, cb], light, 0);
            layer.put_pixel(x, y, Rgba([r, g, b, ca]));
        }
        Tool::Lighten => doc.hand[i] = doc.hand[i].saturating_add(brush.step),
        Tool::Darken => doc.hand[i] = doc.hand[i].saturating_sub(brush.step).max(-127),
        Tool::HslShift => {
            let [r, g, b, a] = layer.get_pixel(x, y).0;
            if a > 0 {
                let [r, g, b] = shift_hsl([r, g, b], &brush.hsl);
                layer.put_pixel(x, y, Rgba([r, g, b, a]));
            }
        }
        // These act on a whole drag or area, not per dab.
        Tool::Fill | Tool::Eyedropper | Tool::Select | Tool::Line | Tool::Rect | Tool::Move => {}
    }
}

/// (`x`, `y`) and the copies `mirrored` asks for, without repeats.
fn with_mirror(doc: &SkinDoc, x: u32, y: u32, mirrored: Mirror) -> Vec<(u32, u32)> {
    let mut out = vec![(x, y)];
    // Each mirror copies everything so far, so they combine: H and V
    // together also give the texel flipped both ways.
    let add = |out: &mut Vec<(u32, u32)>, f: &dyn Fn(u32, u32) -> Option<(u32, u32)>| {
        for i in 0..out.len() {
            if let Some(m) = f(out[i].0, out[i].1)
                && !out.contains(&m)
            {
                out.push(m);
            }
        }
    };
    if mirrored.h {
        add(&mut out, &|x, y| flip(doc, x, y, true));
    }
    if mirrored.v {
        add(&mut out, &|x, y| flip(doc, x, y, false));
    }
    if mirrored.sym {
        add(&mut out, &|x, y| mirror(doc.model, x, y));
    }
    out
}

/// (`x`, `y`) flipped within its face: left ↔ right when `horizontal`,
/// else top ↔ bottom.
fn flip(doc: &SkinDoc, x: u32, y: u32, horizontal: bool) -> Option<(u32, u32)> {
    let t = texel_at(doc.model, x, y)?;
    let r = face_rect(doc, t);
    Some(if horizontal {
        (r.x + r.w - 1 - t.u, y)
    } else {
        (x, r.y + r.h - 1 - t.v)
    })
}

/// The texture rectangle of the face `t` is on.
fn face_rect(doc: &SkinDoc, t: Texel) -> super::layout::Rect {
    cuboids(doc.model)[t.cuboid].face_rect(t.face)
}

/// A well-mixed number from `seed` and a texel (SplitMix64).
fn hash(seed: u64, x: u32, y: u32) -> u64 {
    let mut z = seed ^ ((x as u64) << 32 | y as u64);
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Fills the area of equal colour around (`x`, `y`) on the active layer
/// with `color`. The area stays on one face.
#[cfg(test)]
pub fn fill(doc: &mut SkinDoc, x: u32, y: u32, color: [u8; 4], mirrored: Mirror) {
    fill_in(doc, x, y, color, mirrored, None);
}

/// [`fill`], staying inside `only` (the selection) when there is one.
pub fn fill_in(
    doc: &mut SkinDoc,
    x: u32,
    y: u32,
    color: [u8; 4],
    mirrored: Mirror,
    only: Option<&Selection>,
) {
    for (sx, sy) in with_mirror(doc, x, y, mirrored) {
        let Some(t) = texel_at(doc.model, sx, sy) else {
            continue;
        };
        let face = face_rect(doc, t);
        let active = doc.active.min(doc.layers.len() - 1);
        let layer = &mut doc.layers[active].pixels;
        let target = layer.get_pixel(sx, sy).0;
        if target == color {
            continue;
        }
        // Flood fill, four neighbours at a time, inside the face.
        let mut todo = vec![(sx, sy)];
        while let Some((px, py)) = todo.pop() {
            if !face.contains(px, py)
                || layer.get_pixel(px, py).0 != target
                || only.is_some_and(|sel| !sel.contains(px, py))
            {
                continue;
            }
            layer.put_pixel(px, py, Rgba(color));
            todo.push((px + 1, py));
            todo.push((px, py + 1));
            if px > 0 {
                todo.push((px - 1, py));
            }
            if py > 0 {
                todo.push((px, py - 1));
            }
        }
    }
}

/// The colour the player shows at (`x`, `y`), if anything is there.
pub fn pick_color(doc: &SkinDoc, x: u32, y: u32) -> Option<[u8; 4]> {
    if x >= SKIN || y >= SKIN {
        return None;
    }
    let p = doc.composite().get_pixel(x, y).0;
    (p[3] > 0).then_some(p)
}

/// Changes every `from` pixel of `layer` to `to`, keeping its alpha, and
/// moves a height setting made for `from` along with it.
/// [`recolor`] within `only`: with a selection, only the selected texels
/// of that colour change, and the height overrides stay with the colour.
pub fn recolor_in(
    doc: &mut SkinDoc,
    layer: usize,
    from: [u8; 3],
    to: [u8; 3],
    only: Option<&Selection>,
) {
    let Some(sel) = only else {
        recolor(doc, layer, from, to);
        return;
    };
    let Some(l) = doc.layers.get_mut(layer) else {
        return;
    };
    for (x, y) in sel.texels() {
        let p = l.pixels.get_pixel_mut(x, y);
        if p[3] > 0 && [p[0], p[1], p[2]] == from {
            *p = Rgba([to[0], to[1], to[2], p[3]]);
        }
    }
}

/// Clears the selected texels on the active layer (Delete).
pub fn erase_selection(doc: &mut SkinDoc, sel: &Selection) {
    let active = doc.active.min(doc.layers.len() - 1);
    for (x, y) in sel.texels() {
        doc.layers[active]
            .pixels
            .put_pixel(x, y, Rgba([0, 0, 0, 0]));
    }
}

/// Shifts every selected texel on the active layer by `shift`.
pub fn shift_selection(doc: &mut SkinDoc, sel: &Selection, shift: &HslShift) {
    let active = doc.active.min(doc.layers.len() - 1);
    for (x, y) in sel.texels() {
        let p = doc.layers[active].pixels.get_pixel_mut(x, y);
        if p[3] > 0 {
            let [r, g, b] = shift_hsl([p[0], p[1], p[2]], shift);
            *p = Rgba([r, g, b, p[3]]);
        }
    }
}

pub fn recolor(doc: &mut SkinDoc, layer: usize, from: [u8; 3], to: [u8; 3]) {
    let Some(l) = doc.layers.get_mut(layer) else {
        return;
    };
    for p in l.pixels.pixels_mut() {
        if p[3] > 0 && [p[0], p[1], p[2]] == from {
            *p = Rgba([to[0], to[1], to[2], p[3]]);
        }
    }
    for h in &mut doc.heights {
        if h.layer == layer && h.color == from {
            h.color = to;
        }
    }
}

/// The texels on a straight line from `a` to `b`, ends included, one per
/// step (Bresenham), so it has no doubled corners: pixel art lines.
pub fn line_texels(a: (u32, u32), b: (u32, u32)) -> Vec<(u32, u32)> {
    let (mut x, mut y) = (a.0 as i64, a.1 as i64);
    let (x1, y1) = (b.0 as i64, b.1 as i64);
    let (dx, dy) = ((x1 - x).abs(), -(y1 - y).abs());
    let (sx, sy) = ((x1 - x).signum(), (y1 - y).signum());
    let mut err = dx + dy;
    let mut out = vec![(x as u32, y as u32)];
    while (x, y) != (x1, y1) {
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
        out.push((x as u32, y as u32));
    }
    out
}

/// The outline of the rectangle with corners `a` and `b` (either way
/// round), each texel once.
pub fn rect_texels(a: (u32, u32), b: (u32, u32)) -> Vec<(u32, u32)> {
    let (x0, x1) = (a.0.min(b.0), a.0.max(b.0));
    let (y0, y1) = (a.1.min(b.1), a.1.max(b.1));
    let mut out = Vec::new();
    for y in y0..=y1 {
        for x in x0..=x1 {
            if x == x0 || x == x1 || y == y0 || y == y1 {
                out.push((x, y));
            }
        }
    }
    out
}

/// Whether texels `a` and `b` lie on the same face of the same box (a
/// line or rectangle drawn on the 3D model must stay on one face).
pub fn same_face(model: super::layout::Model, a: (u32, u32), b: (u32, u32)) -> bool {
    match (texel_at(model, a.0, a.1), texel_at(model, b.0, b.1)) {
        (Some(p), Some(q)) => p.cuboid == q.cuboid && p.face == q.face,
        _ => false,
    }
}

/// Paints the brush (colour, size, mirror) on each of `texels`.
pub fn draw_shape(doc: &mut SkinDoc, texels: &[(u32, u32)], brush: &Brush, limit: &mut Limit) {
    for &(x, y) in texels {
        stamp_in(doc, Tool::Pencil, brush, x, y, 0, limit);
    }
}

/// Moves the selected texels of the active layer by (`dx`, `dy`): they are
/// lifted (leaving transparency) and put down where they land on the
/// skin; what falls off the model is dropped. Returns the moved
/// selection.
pub fn move_selection(
    doc: &mut SkinDoc,
    sel: &Selection,
    dx: i32,
    dy: i32,
    allowed: Option<&Selection>,
) -> Selection {
    let active = doc.active.min(doc.layers.len() - 1);
    let pixels = &mut doc.layers[active].pixels;
    // Texels outside `allowed` (locked) are neither lifted nor covered.
    let ok = |x: u32, y: u32| allowed.is_none_or(|a| a.contains(x, y));
    let lifted: Vec<((u32, u32), Rgba<u8>)> = sel
        .texels()
        .into_iter()
        .filter(|&(x, y)| ok(x, y))
        .map(|(x, y)| ((x, y), *pixels.get_pixel(x, y)))
        .collect();
    for &((x, y), _) in &lifted {
        pixels.put_pixel(x, y, Rgba([0, 0, 0, 0]));
    }
    let mut moved = Selection::default();
    for ((x, y), p) in lifted {
        let (nx, ny) = (x as i64 + dx as i64, y as i64 + dy as i64);
        if nx < 0 || ny < 0 || nx >= SKIN as i64 || ny >= SKIN as i64 {
            continue;
        }
        let (nx, ny) = (nx as u32, ny as u32);
        if texel_at(doc.model, nx, ny).is_none() || !ok(nx, ny) {
            continue;
        }
        pixels.put_pixel(nx, ny, p);
        moved.insert(nx, ny);
    }
    moved
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skin::doc::{HeightOverride, PaintLayer};
    use crate::skin::layout::Model;

    fn doc() -> SkinDoc {
        SkinDoc::new("t", Model::Classic)
    }

    /// The texels the active layer has painted.
    fn painted(d: &SkinDoc) -> Vec<(u32, u32)> {
        let px = &d.layers[0].pixels;
        let mut out = Vec::new();
        for y in 0..SKIN {
            for x in 0..SKIN {
                if px.get_pixel(x, y).0[3] != 0 {
                    out.push((x, y));
                }
            }
        }
        out
    }

    fn only(texels: &[(u32, u32)]) -> Selection {
        let mut s = Selection::default();
        for &(x, y) in texels {
            s.insert(x, y);
        }
        s
    }

    #[test]
    fn stamp_paints_only_the_selection() {
        let mut d = doc();
        let sel = only(&[(9, 9)]);
        let mut limit = Limit {
            only: Some(&sel),
            done: None,
        };
        stamp_in(&mut d, Tool::Pencil, &brush(3), 9, 9, 0, &mut limit);
        assert_eq!(painted(&d), vec![(9, 9)]);
    }

    #[test]
    fn fill_stays_inside_the_selection() {
        let mut d = doc();
        let sel = only(&[(9, 9), (10, 9), (12, 9)]);
        fill_in(&mut d, 9, 9, [1, 2, 3, 255], Mirror::default(), Some(&sel));
        // (12, 9) is selected but not connected through the selection.
        assert_eq!(painted(&d), vec![(9, 9), (10, 9)]);
    }

    #[test]
    fn recolor_in_a_selection_leaves_the_rest_and_the_heights() {
        let mut d = doc();
        let red = [200, 0, 0];
        for x in [9, 10] {
            d.layers[0].pixels.put_pixel(x, 9, Rgba([200, 0, 0, 255]));
        }
        d.heights.push(HeightOverride {
            layer: 0,
            color: red,
            height: 1,
        });
        recolor_in(&mut d, 0, red, [0, 0, 200], Some(&only(&[(9, 9)])));
        assert_eq!(at(&d, 0, 9, 9), [0, 0, 200, 255]);
        assert_eq!(at(&d, 0, 10, 9), [200, 0, 0, 255]);
        assert_eq!(d.heights[0].color, red);
    }

    #[test]
    fn erase_selection_clears_the_active_layer_there() {
        let mut d = doc();
        for x in [9, 10] {
            d.layers[0].pixels.put_pixel(x, 9, Rgba([5, 5, 5, 255]));
        }
        erase_selection(&mut d, &only(&[(9, 9)]));
        assert_eq!(painted(&d), vec![(10, 9)]);
    }

    #[test]
    fn hsl_shift_moves_hue_saturation_and_lightness() {
        let red = [255, 0, 0];
        let turn = |h, s, l| {
            shift_hsl(
                red,
                &HslShift {
                    hue: h,
                    saturation: s,
                    lightness: l,
                },
            )
        };
        assert_eq!(turn(120.0, 0.0, 0.0), [0, 255, 0]);
        assert_eq!(turn(-120.0, 0.0, 0.0), [0, 0, 255]);
        assert_eq!(turn(0.0, -1.0, 0.0), [128, 128, 128]);
        assert_eq!(turn(0.0, 0.0, 1.0), [255, 255, 255]);
        assert_eq!(turn(0.0, 0.0, -1.0), [0, 0, 0]);
        assert_eq!(turn(0.0, 0.0, 0.0), red);
        // Half way to grey.
        let [r, g, b] = turn(0.0, -0.5, 0.0);
        assert!(
            r > 180 && r < 200 && g == b && g > 55 && g < 75,
            "{r} {g} {b}"
        );
        // More saturation moves a muted colour toward the full one.
        let muted = shift_hsl(
            [150, 100, 100],
            &HslShift {
                saturation: 1.0,
                ..HslShift::default()
            },
        );
        assert_eq!(muted, [250, 0, 0]);
    }

    #[test]
    fn hsl_brush_shifts_each_texel_once_per_stroke() {
        let mut d = doc();
        d.layers[0].pixels.put_pixel(9, 9, Rgba([255, 0, 0, 255]));
        let b = Brush {
            hsl: HslShift {
                hue: 120.0,
                ..HslShift::default()
            },
            ..brush(3)
        };
        let mut done = Selection::default();
        for _ in 0..3 {
            let mut limit = Limit {
                only: None,
                done: Some(&mut done),
            };
            stamp_in(&mut d, Tool::HslShift, &b, 9, 9, 0, &mut limit);
        }
        assert_eq!(
            at(&d, 0, 9, 9),
            [0, 255, 0, 255],
            "shifted once, not three times"
        );
        assert_eq!(painted(&d), vec![(9, 9)], "empty texels stay empty");
    }

    #[test]
    fn shift_selection_changes_only_selected_texels() {
        let mut d = doc();
        for x in [9, 10] {
            d.layers[0].pixels.put_pixel(x, 9, Rgba([255, 0, 0, 200]));
        }
        let shift = HslShift {
            hue: 120.0,
            ..HslShift::default()
        };
        shift_selection(&mut d, &only(&[(9, 9)]), &shift);
        assert_eq!(at(&d, 0, 9, 9), [0, 255, 0, 200], "alpha kept");
        assert_eq!(at(&d, 0, 10, 9), [255, 0, 0, 200]);
    }

    #[test]
    fn mirror_even_brush_is_symmetric() {
        for model in [Model::Classic, Model::Slim] {
            // Head front, body front, right arm front, right leg top.
            for (x, y) in [(8, 10), (21, 25), (45, 22), (5, 17)] {
                for size in 1..=4 {
                    let mut d = SkinDoc::new("t", model);
                    let b = Brush {
                        mirror: Mirror::SYMMETRY,
                        ..brush(size)
                    };
                    stamp(&mut d, Tool::Pencil, &b, x, y, 0);
                    let p = painted(&d);
                    for &(px, py) in &p {
                        let m = mirror(model, px, py).unwrap();
                        assert!(
                            p.contains(&m),
                            "{model:?} size {size} at ({x},{y}): ({px},{py}) painted, mirror {m:?} not"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn mirror_overlap_shades_once() {
        let mut d = doc();
        let b = Brush {
            mirror: Mirror::SYMMETRY,
            ..brush(4)
        };
        // Middle of the head front: the brush and its mirror overlap.
        stamp(&mut d, Tool::Lighten, &b, 11, 11, 0);
        assert!(d.hand.iter().all(|&h| h == 0 || h == b.step));
    }

    fn brush(size: u32) -> Brush {
        Brush {
            size,
            color: [10, 20, 30, 255],
            ..Brush::default()
        }
    }

    fn at(d: &SkinDoc, layer: usize, x: u32, y: u32) -> [u8; 4] {
        d.layers[layer].pixels.get_pixel(x, y).0
    }

    #[test]
    fn pencil_paints_active_layer_only() {
        let mut d = doc();
        d.layers.push(PaintLayer::new("Layer 2"));
        d.active = 1;
        stamp(&mut d, Tool::Pencil, &brush(1), 9, 9, 0);
        assert_eq!(at(&d, 1, 9, 9), [10, 20, 30, 255]);
        assert_eq!(at(&d, 0, 9, 9)[3], 0);
        // Unused texture areas are never painted.
        stamp(&mut d, Tool::Pencil, &brush(1), 1, 1, 0);
        assert_eq!(at(&d, 1, 1, 1)[3], 0);
    }

    #[test]
    fn brush_stays_on_its_face() {
        let mut d = doc();
        // Head front is x 8..16; x 16.. is the head's left side.
        stamp(&mut d, Tool::Pencil, &brush(4), 15, 10, 0);
        assert_eq!(at(&d, 0, 15, 10)[3], 255);
        assert_eq!(at(&d, 0, 14, 10)[3], 255);
        for y in 0..64 {
            assert_eq!(at(&d, 0, 16, y)[3], 0, "spilled at 16,{y}");
        }
        // Near the top edge of the face (y 8): nothing on the head's top.
        stamp(&mut d, Tool::Pencil, &brush(4), 10, 8, 0);
        for x in 0..64 {
            assert_eq!(at(&d, 0, x, 7)[3], 0, "spilled at {x},7");
        }
    }

    #[test]
    fn mirror_paints_both_arms() {
        let mut d = doc();
        let b = Brush {
            mirror: Mirror::SYMMETRY,
            ..brush(1)
        };
        stamp(&mut d, Tool::Pencil, &b, 44, 20, 0);
        assert_eq!(at(&d, 0, 44, 20)[3], 255);
        assert_eq!(at(&d, 0, 39, 52)[3], 255);
    }

    #[test]
    fn vertical_mirror_flips_within_face() {
        let mut d = doc();
        let b = Brush {
            mirror: Mirror {
                v: true,
                ..Mirror::default()
            },
            ..brush(1)
        };
        // Head front is (8, 8)..(16, 16): row 8 mirrors to row 15.
        stamp(&mut d, Tool::Pencil, &b, 9, 8, 0);
        assert_eq!(painted(&d), vec![(9, 8), (9, 15)]);
    }

    #[test]
    fn horizontal_and_symmetry_combine() {
        let mut d = doc();
        let b = Brush {
            mirror: Mirror {
                sym: true,
                h: true,
                v: false,
            },
            ..brush(1)
        };
        // Right arm front is (44, 20)..(48, 32).
        stamp(&mut d, Tool::Pencil, &b, 44, 21, 0);
        let (m0, m1) = (
            mirror(d.model, 44, 21).unwrap(),
            mirror(d.model, 47, 21).unwrap(),
        );
        let mut want = vec![(44, 21), (47, 21), m0, m1];
        want.sort_unstable();
        let mut got = painted(&d);
        got.sort_unstable();
        assert_eq!(got, want, "one dab, its flip, and both mirrored");
    }

    #[test]
    fn mirrored_fill_fills_the_flipped_area_too() {
        let mut d = doc();
        // Two separate dots on the head front; the fill starts on one.
        d.layers[0].pixels.put_pixel(8, 8, Rgba([5, 5, 5, 255]));
        d.layers[0].pixels.put_pixel(15, 8, Rgba([5, 5, 5, 255]));
        let h = Mirror {
            h: true,
            ..Mirror::default()
        };
        fill(&mut d, 8, 8, [1, 2, 3, 255], h);
        assert_eq!(at(&d, 0, 15, 8), [1, 2, 3, 255]);
    }

    #[test]
    fn eraser_clears_alpha() {
        let mut d = doc();
        stamp(&mut d, Tool::Pencil, &brush(2), 9, 9, 0);
        stamp(&mut d, Tool::Eraser, &brush(1), 9, 9, 0);
        assert_eq!(at(&d, 0, 9, 9), [0, 0, 0, 0]);
    }

    #[test]
    fn fill_stops_at_face_and_colour_edges() {
        let mut d = doc();
        fill(&mut d, 9, 9, [1, 2, 3, 255], Mirror::default());
        let painted = d.layers[0].pixels.pixels().filter(|p| p[3] > 0).count();
        assert_eq!(painted, 64, "exactly the head's front");
        // A wall of another colour splits the area.
        let mut d = doc();
        for y in 8..16 {
            d.layers[0].pixels.put_pixel(12, y, Rgba([9, 9, 9, 255]));
        }
        fill(&mut d, 9, 9, [1, 2, 3, 255], Mirror::default());
        assert_eq!(at(&d, 0, 11, 15), [1, 2, 3, 255]);
        assert_eq!(at(&d, 0, 13, 9)[3], 0);
        assert_eq!(at(&d, 0, 12, 9), [9, 9, 9, 255]);
    }

    #[test]
    fn darken_changes_hand_not_layers() {
        let mut d = doc();
        stamp(&mut d, Tool::Pencil, &brush(1), 9, 9, 0);
        let layers = d.layers.clone();
        for _ in 0..20 {
            stamp(&mut d, Tool::Darken, &brush(1), 9, 9, 0);
        }
        assert_eq!(d.layers, layers);
        assert_eq!(d.hand[9 * 64 + 9], -127);
        stamp(&mut d, Tool::Lighten, &brush(1), 9, 9, 0);
        assert_eq!(d.hand[9 * 64 + 9], -127 + 16);
    }

    #[test]
    fn noise_is_deterministic_per_seed() {
        let b = brush(4);
        let run = |seed| {
            let mut d = doc();
            stamp(&mut d, Tool::Noise, &b, 10, 10, seed);
            d.layers[0].pixels.clone()
        };
        assert_eq!(run(1), run(1));
        assert_ne!(run(1), run(2));
        let img = run(1);
        let distinct: std::collections::HashSet<_> =
            img.pixels().filter(|p| p[3] > 0).map(|p| p.0).collect();
        assert!(distinct.len() > 3, "noise varies the colour");
    }

    #[test]
    fn pick_color_reads_the_composite() {
        let mut d = doc();
        assert_eq!(pick_color(&d, 9, 9), None);
        stamp(&mut d, Tool::Pencil, &brush(1), 9, 9, 0);
        assert_eq!(pick_color(&d, 9, 9), Some([10, 20, 30, 255]));
    }

    #[test]
    fn recolor_moves_height_override() {
        let mut d = doc();
        stamp(&mut d, Tool::Pencil, &brush(2), 9, 9, 0);
        d.heights.push(HeightOverride {
            layer: 0,
            color: [10, 20, 30],
            height: 2,
        });
        recolor(&mut d, 0, [10, 20, 30], [200, 0, 0]);
        assert_eq!(at(&d, 0, 9, 9), [200, 0, 0, 255]);
        assert_eq!(d.heights[0].color, [200, 0, 0]);
    }

    #[test]
    fn line_is_pixel_perfect() {
        // No doubled corners: one texel per column for a shallow line.
        let l = line_texels((20, 20), (27, 23));
        assert_eq!(l.first(), Some(&(20, 20)));
        assert_eq!(l.last(), Some(&(27, 23)));
        assert_eq!(l.len(), 8);
        for x in 20..=27 {
            assert_eq!(l.iter().filter(|p| p.0 == x).count(), 1, "column {x}");
        }
        assert_eq!(line_texels((5, 5), (5, 5)), vec![(5, 5)]);
        assert_eq!(line_texels((9, 3), (9, 0)).len(), 4, "backwards too");
    }

    #[test]
    fn rect_outline() {
        let r = rect_texels((22, 22), (25, 24));
        assert_eq!(r.len(), 2 * 4 + 2 * 3 - 4, "edges only, corners once");
        assert!(r.contains(&(22, 22)) && r.contains(&(25, 24)) && r.contains(&(22, 24)));
        assert!(!r.contains(&(23, 23)), "hollow");
        assert_eq!(
            rect_texels((25, 24), (22, 22)).len(),
            r.len(),
            "either corner first"
        );
    }

    #[test]
    fn line_in_3d_stays_on_one_face() {
        let m = Model::Classic;
        assert!(same_face(m, (9, 9), (14, 14)), "head front");
        assert!(!same_face(m, (14, 9), (17, 9)), "head front and side");
        assert!(!same_face(m, (9, 9), (0, 0)), "not on the model");
    }

    #[test]
    fn draw_shape_paints_with_the_brush() {
        let mut d = doc();
        let brush = Brush {
            color: [9, 8, 7, 255],
            ..Brush::default()
        };
        draw_shape(
            &mut d,
            &line_texels((20, 21), (23, 21)),
            &brush,
            &mut Limit::default(),
        );
        for x in 20..=23 {
            assert_eq!(d.layers[0].pixels.get_pixel(x, 21).0, [9, 8, 7, 255]);
        }
        assert_eq!(d.layers[0].pixels.get_pixel(24, 21)[3], 0);
    }

    #[test]
    fn move_selection_moves_pixels_and_selection() {
        let mut d = doc();
        let red = Rgba([200, 0, 0, 255]);
        d.layers[0].pixels.put_pixel(21, 22, red);
        d.layers[0].pixels.put_pixel(22, 22, red);
        let mut sel = Selection::default();
        sel.insert(21, 22);
        sel.insert(22, 22);
        let moved = move_selection(&mut d, &sel, 2, 3, None);
        assert_eq!(
            d.layers[0].pixels.get_pixel(21, 22)[3],
            0,
            "left behind: empty"
        );
        assert_eq!(*d.layers[0].pixels.get_pixel(23, 25), red);
        assert_eq!(*d.layers[0].pixels.get_pixel(24, 25), red);
        assert!(moved.contains(23, 25) && moved.contains(24, 25) && !moved.contains(21, 22));
        // Moving off the model drops what falls off, and nothing else.
        let gone = move_selection(&mut d, &moved, -60, 0, None);
        assert!(gone.is_empty());
    }
}
