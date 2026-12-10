//! The paint tools. They all work in texture coordinates (0..64) and never
//! paint outside the face a texel belongs to, so a big brush at the edge of
//! an arm doesn't spill onto the leg next to it in the texture.

use image::Rgba;

use super::doc::{SkinDoc, apply_light};
use super::layout::{SKIN, Texel, cuboids, mirror, texel_at};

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
    Line,
    /// Paints the colour with small random light/dark variations.
    Noise,
}

/// Brush settings shared by the tools.
#[derive(Clone, Debug, PartialEq)]
pub struct Brush {
    /// Square brush, 1..=4 texels wide.
    pub size: u32,
    /// Also paint the mirrored texel (right arm ↔ left arm, …).
    pub mirror: bool,
    /// How strong the Noise tool varies the colour (0..1).
    pub noise: f32,
    pub color: [u8; 4],
    /// How much one Lighten / Darken dab changes the lightness.
    pub step: i8,
}

impl Default for Brush {
    fn default() -> Self {
        Brush {
            size: 1,
            mirror: false,
            noise: 0.35,
            color: [255, 138, 101, 255],
            step: 16,
        }
    }
}

/// One dab of `tool` at texel (`x`, `y`); `seed` varies the Noise tool.
pub fn stamp(doc: &mut SkinDoc, tool: Tool, brush: &Brush, x: u32, y: u32, seed: u64) {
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
        dab(doc, tool, brush, px, py, seed);
    }
}

/// `tool` on one texel.
fn dab(doc: &mut SkinDoc, tool: Tool, brush: &Brush, x: u32, y: u32, seed: u64) {
    let i = (y * SKIN + x) as usize;
    let active = doc.active.min(doc.layers.len() - 1);
    let layer = &mut doc.layers[active].pixels;
    match tool {
        Tool::Pencil | Tool::Line => layer.put_pixel(x, y, Rgba(brush.color)),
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
        Tool::Fill | Tool::Eyedropper => {}
    }
}

/// (`x`, `y`) and, with `mirrored`, its mirror texel.
fn with_mirror(doc: &SkinDoc, x: u32, y: u32, mirrored: bool) -> Vec<(u32, u32)> {
    let mut out = vec![(x, y)];
    if mirrored
        && let Some(m) = mirror(doc.model, x, y)
        && m != (x, y)
    {
        out.push(m);
    }
    out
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
pub fn fill(doc: &mut SkinDoc, x: u32, y: u32, color: [u8; 4], mirrored: bool) {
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
            if !face.contains(px, py) || layer.get_pixel(px, py).0 != target {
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

/// A straight line of `tool` dabs from `from` to `to`.
pub fn line(doc: &mut SkinDoc, tool: Tool, brush: &Brush, from: (u32, u32), to: (u32, u32)) {
    // Bresenham's line.
    let (mut x, mut y) = (from.0 as i64, from.1 as i64);
    let (x1, y1) = (to.0 as i64, to.1 as i64);
    let (dx, dy) = ((x1 - x).abs(), -(y1 - y).abs());
    let (sx, sy) = (if x < x1 { 1 } else { -1 }, if y < y1 { 1 } else { -1 });
    let mut err = dx + dy;
    loop {
        if texel_at(doc.model, x as u32, y as u32).is_some() {
            stamp(doc, tool, brush, x as u32, y as u32, (x * 64 + y) as u64);
        }
        if x == x1 && y == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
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

    #[test]
    fn mirror_even_brush_is_symmetric() {
        for model in [Model::Classic, Model::Slim] {
            // Head front, body front, right arm front, right leg top.
            for (x, y) in [(8, 10), (21, 25), (45, 22), (5, 17)] {
                for size in 1..=4 {
                    let mut d = SkinDoc::new("t", model);
                    let b = Brush {
                        mirror: true,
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
            mirror: true,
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
            mirror: true,
            ..brush(1)
        };
        stamp(&mut d, Tool::Pencil, &b, 44, 20, 0);
        assert_eq!(at(&d, 0, 44, 20)[3], 255);
        assert_eq!(at(&d, 0, 39, 52)[3], 255);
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
        fill(&mut d, 9, 9, [1, 2, 3, 255], false);
        let painted = d.layers[0].pixels.pixels().filter(|p| p[3] > 0).count();
        assert_eq!(painted, 64, "exactly the head's front");
        // A wall of another colour splits the area.
        let mut d = doc();
        for y in 8..16 {
            d.layers[0].pixels.put_pixel(12, y, Rgba([9, 9, 9, 255]));
        }
        fill(&mut d, 9, 9, [1, 2, 3, 255], false);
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
    fn line_skips_unowned_texels() {
        let mut d = doc();
        line(&mut d, Tool::Pencil, &brush(1), (0, 2), (30, 2));
        assert_eq!(at(&d, 0, 3, 2)[3], 0, "x 0..8 of row 2 is unused");
        assert_eq!(at(&d, 0, 10, 2)[3], 255, "head top");
        assert_eq!(at(&d, 0, 20, 2)[3], 255, "head bottom");
        assert_eq!(at(&d, 0, 26, 2)[3], 0);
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
}
