//! Auto-shade: light, shadow, texture and colour shift for a flat-painted
//! skin, from one sun.
//!
//! The skin is split into *areas*: touching texels of one colour on one
//! layer (and one face). Every area gets a height: higher layers are
//! higher, the overlay (hat, jacket, …) is higher still, and on a single
//! layer some guesses help (skin sits low; a band crossing an area, like a
//! belt, and a spot inside one, like a button, sit on top of it). The
//! user corrects a guess with ↑ / ↓, stored per (layer, colour).
//!
//! Then each texel gets:
//! - **volume**: rounded boxes in soft sunlight; front and back are lit
//!   alike, so no side of the player is left dark;
//! - **cast shadow**: darker when a higher area lies 1–2 texels toward the
//!   sun (under a belt, under a jacket's edge, under the hair);
//! - **texture**: a little fixed noise;
//! - **colour shift**: shadows lean blue, light leans yellow.
//!
//! The result is a [`ShadeMap`]; the layers themselves are not touched, and
//! the hand shading is kept separately (see `doc`), so it always survives.

use super::doc::{ShadeMap, SkinDoc, TEXELS, rgb_to_hsl};
use super::layout::{SKIN, Texel, cuboids, face_normal, surface_point, texel_at};

/// An area: touching texels of one colour on one layer and one face.
#[derive(Clone, Debug, PartialEq)]
pub struct Region {
    pub layer: usize,
    pub color: [u8; 3],
    /// Texture positions.
    pub texels: Vec<(u32, u32)>,
}

/// The areas of `doc`, and for every texel (by `y * 64 + x`) its area.
pub fn regions(doc: &SkinDoc) -> (Vec<Region>, Vec<Option<usize>>) {
    let (img, top) = doc.flatten();
    let boxes = cuboids(doc.model);
    let idx = |x: u32, y: u32| (y * SKIN + x) as usize;
    let mut out: Vec<Region> = Vec::new();
    let mut region_of = vec![None; TEXELS];
    for y in 0..SKIN {
        for x in 0..SKIN {
            let i = idx(x, y);
            if region_of[i].is_some() {
                continue;
            }
            let (Some(t), Some(layer)) = (texel_at(doc.model, x, y), top[i]) else {
                continue;
            };
            let face = boxes[t.cuboid].face_rect(t.face);
            let p = img.get_pixel(x, y);
            let color = [p[0], p[1], p[2]];
            // Flood the area within the face.
            let id = out.len();
            let mut texels = Vec::new();
            let mut todo = vec![(x, y)];
            while let Some((px, py)) = todo.pop() {
                if !face.contains(px, py) {
                    continue;
                }
                let j = idx(px, py);
                let q = img.get_pixel(px, py);
                if region_of[j].is_some() || top[j] != Some(layer) || [q[0], q[1], q[2]] != color {
                    continue;
                }
                region_of[j] = Some(id);
                texels.push((px, py));
                todo.push((px + 1, py));
                todo.push((px, py + 1));
                if px > 0 {
                    todo.push((px - 1, py));
                }
                if py > 0 {
                    todo.push((px, py - 1));
                }
            }
            out.push(Region {
                layer,
                color,
                texels,
            });
        }
    }
    (out, region_of)
}

/// The guessed height of area `i` (before the user's ↑ / ↓).
pub fn guess_height(
    doc: &SkinDoc,
    regions: &[Region],
    region_of: &[Option<usize>],
    i: usize,
) -> i8 {
    let r = &regions[i];
    let Some(&(x0, y0)) = r.texels.first() else {
        return 0;
    };
    let mut h = (r.layer.min(20) * 4) as i32;
    let t = texel_at(doc.model, x0, y0).expect("areas only hold model texels");
    let c = cuboids(doc.model)[t.cuboid];
    if c.overlay {
        h += 8;
    }
    // Skin sits lowest: clothes and hair lie on it.
    let (hue, sat, lum) = rgb_to_hsl(r.color);
    if (15.0..=50.0).contains(&hue) && (0.15..=0.75).contains(&sat) && (0.3..=0.9).contains(&lum) {
        h -= 1;
    }
    // Neighbouring areas on each side, and whether the area touches its
    // face's edge.
    let face = c.face_rect(t.face);
    let mut sides: [Vec<usize>; 4] = Default::default(); // up, down, left, right
    let mut at_edge = false;
    for &(x, y) in &r.texels {
        let steps = [(0, -1), (0, 1), (-1, 0), (1, 0)];
        for (side, (dx, dy)) in steps.into_iter().enumerate() {
            let (nx, ny) = (x as i64 + dx, y as i64 + dy);
            if nx < 0 || ny < 0 || !face.contains(nx as u32, ny as u32) {
                at_edge = true;
                continue;
            }
            match region_of[(ny as u32 * SKIN + nx as u32) as usize] {
                Some(n) if n != i => {
                    if !sides[side].contains(&n) {
                        sides[side].push(n);
                    }
                }
                Some(_) => {}
                None => at_edge = true,
            }
        }
    }
    let same_key = |a: usize, b: usize| {
        regions[a].layer == regions[b].layer && regions[a].color == regions[b].color
    };
    let meets = |a: &[usize], b: &[usize]| a.iter().any(|&p| b.iter().any(|&q| same_key(p, q)));
    // A band across another area (a belt over a shirt) lies on top of it.
    let crossing = meets(&sides[0], &sides[1]) || meets(&sides[2], &sides[3]);
    // So does a spot inside one area (a button on a shirt).
    let all: Vec<usize> = sides.concat();
    let enclosed = !at_edge && !all.is_empty() && all.iter().all(|&n| same_key(n, all[0]));
    if crossing || enclosed {
        h += 1;
    }
    h.clamp(-100, 100) as i8
}

/// Every area's height: the guess plus the user's ↑ / ↓ for its
/// (layer, colour).
pub fn heights(doc: &SkinDoc, regions: &[Region], region_of: &[Option<usize>]) -> Vec<i8> {
    (0..regions.len())
        .map(|i| {
            let r = &regions[i];
            let extra: i32 = doc
                .heights
                .iter()
                .filter(|o| o.layer == r.layer && o.color == r.color)
                .map(|o| o.height as i32)
                .sum();
            (guess_height(doc, regions, region_of, i) as i32 + extra).clamp(-127, 127) as i8
        })
        .collect()
}

/// The Auto-shade for `doc` with its current settings.
pub fn auto_shade(doc: &SkinDoc) -> ShadeMap {
    let mut map = ShadeMap::default();
    let (_, top) = doc.flatten();
    let (regs, region_of) = regions(doc);
    let area_height = heights(doc, &regs, &region_of);
    let height = |x: u32, y: u32| region_of[(y * SKIN + x) as usize].map(|r| area_height[r]);
    let boxes = cuboids(doc.model);
    let set = &doc.settings;
    let sun = super::doc::normalize(set.sun);
    let strength = set.strength.clamp(0.0, 1.0);
    for y in 0..SKIN {
        for x in 0..SKIN {
            let i = (y * SKIN + x) as usize;
            let (Some(t), Some(layer)) = (texel_at(doc.model, x, y), top[i]) else {
                continue;
            };
            if !doc.layers[layer].shaded {
                continue;
            }
            let c = boxes[t.cuboid];
            // Volume: each face bends toward its edges like a pillow, so
            // that at an edge it leans as far toward the next face as that
            // face leans back: the light runs on around the corner instead
            // of jumping. Then the sun lights it.
            let p = surface_point(doc.model, t);
            let (lo, hi) = c.bounds();
            let n = face_normal(t.face);
            let mut rounded = [0.0; 3];
            for a in 0..3 {
                let mid = (lo[a] + hi[a]) / 2.0;
                let half = ((hi[a] - lo[a]) / 2.0).max(0.5);
                // Only the directions along the face bend.
                let along = if n[a] != 0.0 {
                    0.0
                } else {
                    (p[a] - mid) / half
                };
                rounded[a] = n[a] + BEND * along;
            }
            let rounded = super::doc::normalize(rounded);
            // Front and back are lit alike, the way skin artists shade
            // them: the sun's depth always comes from the side a face looks
            // at, so the back isn't left in the dark. Left/right and
            // above/below follow the sun.
            let lit = rounded[0] * sun[0] + rounded[1] * sun[1] + rounded[2].abs() * sun[2].abs();
            // Soft light that wraps around the model (half-Lambert): the
            // side away from the sun is a little darker, not black.
            let mut light = ((lit * 0.5 + 0.5) - WRAP_MID) * strength * WRAP_RANGE;
            // Cast shadow from a higher area 1–3 texels toward the sun,
            // fading with the distance.
            if let (Some(own), Some((dx, dy))) = (height(x, y), toward_sun(doc, t, sun)) {
                let face = c.face_rect(t.face);
                // The overlay's matching face lies over a base face.
                let over = (!c.overlay).then(|| boxes[t.cuboid + 6].face_rect(t.face));
                for (k, dark) in SHADOW_FADE {
                    let (nu, nv) = (t.u as i64 + dx * k, t.v as i64 + dy * k);
                    if nu < 0 || nv < 0 || nu >= face.w as i64 || nv >= face.h as i64 {
                        break;
                    }
                    let (nu, nv) = (nu as u32, nv as u32);
                    let mut there = height(face.x + nu, face.y + nv);
                    if let Some(o) = over {
                        there = there.max(height(o.x + nu, o.y + nv));
                    }
                    if there.is_some_and(|h| h > own) {
                        light -= dark * strength;
                        break;
                    }
                }
            }
            // Texture: a little soft, fixed noise.
            light += soft_noise(x, y) * set.texture.clamp(0.0, 1.0) * 25.0;
            let light = light.round().clamp(-127.0, 127.0);
            // Colour shift: shadows cool, light warm.
            let shift = set.color_shift.clamp(0.0, 1.0);
            let hue = if light < 0.0 {
                -shift * (-light / 127.0) * 127.0
            } else {
                shift * (light / 127.0) * 60.0
            };
            map.light[i] = light as i8;
            map.hue[i] = hue.round().clamp(-127.0, 127.0) as i8;
        }
    }
    map
}

/// The texel step (−1, 0 or 1 across and down the face) that points
/// toward the sun along face `t`, or `None` when the sun shines straight
/// at the face (no shadow falls sideways then).
fn toward_sun(doc: &SkinDoc, t: Texel, sun: [f32; 3]) -> Option<(i64, i64)> {
    let c = cuboids(doc.model)[t.cuboid];
    let o = c.face_point(t.face, 0.0, 0.0);
    let du = c.face_point(t.face, 1.0, 0.0);
    let dv = c.face_point(t.face, 0.0, 1.0);
    let dot = |a: [f32; 3]| (0..3).map(|k| (a[k] - o[k]) * sun[k]).sum::<f32>();
    let (su, sv) = (dot(du), dot(dv));
    let len = su.abs().max(sv.abs());
    if len < 0.15 {
        return None;
    }
    Some(((su / len).round() as i64, (sv / len).round() as i64))
}

/// The wrapped light (0..1) that leaves a texel's colour as it is.
const WRAP_MID: f32 = 0.6;

/// How far the wrapped light moves the lightness from darkest to lightest.
const WRAP_RANGE: f32 = 90.0;

/// How far a face bends toward its edges (1: it meets the next face at
/// the same angle, so the light has no step there).
const BEND: f32 = 1.0;

/// How dark a cast shadow is 1, 2 and 3 texels from the higher area (times
/// the strength).
const SHADOW_FADE: [(i64, f32); 3] = [(1, 48.0), (2, 28.0), (3, 12.0)];

/// [`noise`] blurred with its neighbours: grain without hard speckles,
/// still fixed per texel, about −1..1.
fn soft_noise(x: u32, y: u32) -> f32 {
    let (x, y) = (x as i64, y as i64);
    let at = |dx: i64, dy: i64| {
        noise(
            (x + dx).rem_euclid(64) as u32,
            (y + dy).rem_euclid(64) as u32,
        )
    };
    let near = at(1, 0) + at(-1, 0) + at(0, 1) + at(0, -1);
    let corners = at(1, 1) + at(-1, 1) + at(1, -1) + at(-1, -1);
    // The blur makes it quieter; scale it back up a bit.
    (4.0 * at(0, 0) + 2.0 * near + corners) / 16.0 * 1.2
}

/// Fixed noise for texel (`x`, `y`), −1..1.
fn noise(x: u32, y: u32) -> f32 {
    let mut z = ((x as u64) << 32 | y as u64) ^ 0x5EED_5EED;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z % 2001) as f32 / 1000.0 - 1.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skin::doc::{HeightOverride, PaintLayer, ShadeSettings};
    use crate::skin::layout::{Face, Model, Part};
    use image::Rgba;

    const GREY: [u8; 4] = [150, 150, 150, 255];
    const SKIN_TONE: [u8; 4] = [224, 172, 135, 255];
    const SHIRT: [u8; 4] = [60, 90, 170, 255];
    const BELT: [u8; 4] = [60, 40, 30, 255];

    /// A doc whose layer 0 covers every base texel in `color`.
    fn flat(color: [u8; 4]) -> SkinDoc {
        let mut d = SkinDoc::new("t", Model::Classic);
        for y in 0..SKIN {
            for x in 0..SKIN {
                if let Some(t) = texel_at(d.model, x, y)
                    && t.cuboid < 6
                {
                    d.layers[0].pixels.put_pixel(x, y, Rgba(color));
                }
            }
        }
        d
    }

    fn sun_above(d: &mut SkinDoc) {
        d.settings = ShadeSettings {
            sun: [0.0, 1.0, 0.0],
            texture: 0.0,
            ..ShadeSettings::default()
        };
    }

    fn rect(part: Part, overlay: bool, face: Face) -> crate::skin::layout::Rect {
        cuboids(Model::Classic)
            .into_iter()
            .find(|c| c.part == part && c.overlay == overlay)
            .unwrap()
            .face_rect(face)
    }

    fn light(m: &ShadeMap, x: u32, y: u32) -> i8 {
        m.light[(y * SKIN + x) as usize]
    }

    /// The default sun (top-left, in front), no texture.
    fn default_sun(color: [u8; 4]) -> SkinDoc {
        let mut d = flat(color);
        d.settings.texture = 0.0;
        d
    }

    #[test]
    fn faces_meet_without_a_jump() {
        let d = default_sun(GREY);
        let m = auto_shade(&d);
        // Head front (x 8..16) meets the head's left side (x 16..24) at
        // x 15 | 16, and the head's top (y 0..8) at y 7 | 8.
        for v in 8..16 {
            let (a, b) = (light(&m, 15, v) as i32, light(&m, 16, v) as i32);
            assert!((a - b).abs() <= 12, "row {v}: {a} vs {b}");
        }
        for x in 8..16 {
            let (a, b) = (light(&m, x, 7) as i32, light(&m, x, 8) as i32);
            assert!((a - b).abs() <= 12, "column {x}: {a} vs {b}");
        }
    }

    #[test]
    fn light_changes_gradually_within_a_face() {
        let d = default_sun(GREY);
        let m = auto_shade(&d);
        let f = rect(Part::Body, false, Face::Front);
        for y in f.y..f.y + f.h {
            for x in f.x..f.x + f.w - 1 {
                let step = (light(&m, x, y) as i32 - light(&m, x + 1, y) as i32).abs();
                assert!(step <= 6, "{x},{y}: step {step}");
            }
        }
    }

    #[test]
    fn cast_shadow_fades_out() {
        let mut d = flat(SHIRT);
        sun_above(&mut d);
        let mut belt = PaintLayer::new("Belt");
        let f = rect(Part::Body, false, Face::Front);
        for x in f.x..f.x + f.w {
            belt.pixels.put_pixel(x, f.y + 4, Rgba(BELT));
        }
        d.layers.push(belt);
        let m = auto_shade(&d);
        let x = f.x + 3;
        let (a, b, c) = (
            light(&m, x, f.y + 5),
            light(&m, x, f.y + 6),
            light(&m, x, f.y + 7),
        );
        assert!(a < b && b < c, "fades: {a} {b} {c}");
    }

    #[test]
    fn texture_is_soft() {
        let mut d = flat(GREY);
        d.settings.strength = 0.0;
        d.settings.texture = 1.0;
        let m = auto_shade(&d);
        let f = rect(Part::Body, false, Face::Front);
        let mut biggest = 0;
        for y in f.y..f.y + f.h {
            for x in f.x..f.x + f.w - 1 {
                biggest = biggest.max((light(&m, x, y) as i32 - light(&m, x + 1, y) as i32).abs());
            }
        }
        assert!(biggest > 0, "there is some texture");
        assert!(biggest <= 12, "no harsh speckles: {biggest}");
    }

    #[test]
    fn lit_side_brighter() {
        let mut d = flat(GREY);
        sun_above(&mut d);
        let m = auto_shade(&d);
        let top = rect(Part::Body, false, Face::Top);
        let bottom = rect(Part::Body, false, Face::Bottom);
        assert!(light(&m, top.x + 2, top.y + 1) > light(&m, bottom.x + 2, bottom.y + 1));
        let front = rect(Part::Body, false, Face::Front);
        assert!(light(&m, front.x + 3, front.y) > light(&m, front.x + 3, front.y + 11));
    }

    /// The average light on one face.
    fn face_light(m: &ShadeMap, part: Part, face: Face) -> f32 {
        let f = rect(part, false, face);
        let mut sum = 0.0;
        for y in f.y..f.y + f.h {
            for x in f.x..f.x + f.w {
                sum += light(m, x, y) as f32;
            }
        }
        sum / (f.w * f.h) as f32
    }

    #[test]
    fn back_is_lit_like_the_front() {
        // Skin artists shade the back like the front: the sun in front
        // doesn't leave the whole back in the dark.
        let m = auto_shade(&default_sun(GREY));
        for part in [Part::Head, Part::Body, Part::RightArm, Part::LeftLeg] {
            let front = face_light(&m, part, Face::Front);
            let back = face_light(&m, part, Face::Back);
            assert!(
                (front - back).abs() <= 3.0,
                "{part:?}: front {front} back {back}"
            );
        }
    }

    #[test]
    fn no_side_is_left_dark() {
        // Around a part the four sides stay close; none goes much darker.
        let m = auto_shade(&default_sun(GREY));
        for part in [Part::Head, Part::Body, Part::RightArm, Part::LeftLeg] {
            let sides =
                [Face::Front, Face::Back, Face::Left, Face::Right].map(|f| face_light(&m, part, f));
            let lo = sides.iter().cloned().fold(f32::MAX, f32::min);
            let hi = sides.iter().cloned().fold(f32::MIN, f32::max);
            assert!(hi - lo <= 25.0, "{part:?}: sides {sides:?}");
            assert!(lo >= -25.0, "{part:?}: darkest side {lo}");
        }
    }

    #[test]
    fn lower_part_of_a_limb_is_darker() {
        let m = auto_shade(&default_sun(GREY));
        for part in [Part::RightArm, Part::LeftLeg] {
            for face in [Face::Front, Face::Back] {
                let f = rect(part, false, face);
                let row = |y: u32| {
                    (f.x..f.x + f.w)
                        .map(|x| light(&m, x, y) as f32)
                        .sum::<f32>()
                };
                assert!(
                    row(f.y + 1) > row(f.y + f.h - 2) + 10.0,
                    "{part:?} {face:?}: top {} bottom {}",
                    row(f.y + 1),
                    row(f.y + f.h - 2)
                );
            }
        }
    }

    #[test]
    fn belt_casts_shadow_below() {
        let mut d = flat(SHIRT);
        sun_above(&mut d);
        let plain = auto_shade(&d);
        let mut belt = PaintLayer::new("Belt");
        let f = rect(Part::Body, false, Face::Front); // 20,20 8×12
        for x in f.x..f.x + f.w {
            belt.pixels.put_pixel(x, f.y + 6, Rgba(BELT));
        }
        d.layers.push(belt);
        let m = auto_shade(&d);
        let (x, below, lower, above) = (f.x + 3, f.y + 7, f.y + 10, f.y + 5);
        assert!(
            light(&m, x, below) < light(&m, x, lower),
            "shadow under the belt"
        );
        assert!(light(&m, x, below) < light(&plain, x, below));
        assert_eq!(
            light(&m, x, above),
            light(&plain, x, above),
            "nothing above it"
        );
    }

    #[test]
    fn overlay_casts_on_base() {
        let mut d = flat(GREY);
        sun_above(&mut d);
        let plain = auto_shade(&d);
        let jacket = rect(Part::Body, true, Face::Front); // 20,36
        for y in jacket.y..jacket.y + 6 {
            for x in jacket.x..jacket.x + jacket.w {
                d.layers[0].pixels.put_pixel(x, y, Rgba(SHIRT));
            }
        }
        let m = auto_shade(&d);
        let base = rect(Part::Body, false, Face::Front);
        let (x, edge) = (base.x + 3, base.y + 6);
        assert!(light(&m, x, edge) < light(&plain, x, edge));
        assert!(light(&m, x, edge) < light(&m, x, edge + 3));
    }

    #[test]
    fn single_layer_guess_crossing_and_skin() {
        let mut d = flat(SHIRT);
        let head = rect(Part::Head, false, Face::Front);
        for y in head.y..head.y + head.h {
            for x in head.x..head.x + head.w {
                d.layers[0].pixels.put_pixel(x, y, Rgba(SKIN_TONE));
            }
        }
        let f = rect(Part::Body, false, Face::Front);
        for x in f.x..f.x + f.w {
            d.layers[0].pixels.put_pixel(x, f.y + 6, Rgba(BELT));
        }
        let (regs, of) = regions(&d);
        let h = heights(&d, &regs, &of);
        let at = |x: u32, y: u32| h[of[(y * SKIN + x) as usize].unwrap()];
        let (skin, shirt, belt) = (
            at(head.x + 2, head.y + 2),
            at(f.x + 2, f.y + 2),
            at(f.x + 2, f.y + 6),
        );
        assert!(skin < shirt && shirt < belt, "{skin} {shirt} {belt}");
    }

    #[test]
    fn override_raises_area() {
        let mut d = flat(SHIRT);
        let (regs, of) = regions(&d);
        let i = of[(20 * SKIN + 22) as usize].unwrap();
        let before = heights(&d, &regs, &of)[i];
        d.heights.push(HeightOverride {
            layer: 0,
            color: [SHIRT[0], SHIRT[1], SHIRT[2]],
            height: 3,
        });
        assert_eq!(heights(&d, &regs, &of)[i], before + 3);
        assert_eq!(guess_height(&d, &regs, &of, i), before);
    }

    #[test]
    fn deterministic() {
        let d = flat(GREY);
        assert_eq!(auto_shade(&d), auto_shade(&d));
    }

    #[test]
    fn shadows_shift_cool() {
        let mut d = flat(GREY);
        sun_above(&mut d);
        let m = auto_shade(&d);
        let darkest = (0..TEXELS).min_by_key(|&i| m.light[i]).unwrap();
        assert!(m.light[darkest] < 0);
        assert!(m.hue[darkest] < 0, "shadows lean blue");
        let brightest = (0..TEXELS).max_by_key(|&i| m.light[i]).unwrap();
        assert!(m.hue[brightest] > 0, "light leans warm");
    }

    #[test]
    fn unshaded_layer_gets_no_shade() {
        let mut d = flat(GREY);
        d.layers[0].shaded = false;
        let m = auto_shade(&d);
        assert!(m.is_empty());
        // Unpainted texels get nothing either.
        let empty = SkinDoc::new("e", Model::Classic);
        assert!(auto_shade(&empty).is_empty());
    }

    #[test]
    fn hand_work_survives_reshade() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = crate::skin::session::Session::new_empty(dir.path(), Model::Classic).unwrap();
        let now = std::time::Instant::now();
        s.edit(now, |d| {
            *d = flat(GREY);
            d.hand[22 * 64 + 22] = -50;
        });
        let hand = s.doc.hand.clone();
        s.edit(now, |d| d.shade = auto_shade(d));
        s.edit(now, |d| {
            crate::skin::tools::recolor(d, 0, [150, 150, 150], [90, 140, 60])
        });
        s.edit(now, |d| d.shade = auto_shade(d));
        assert_eq!(s.doc.hand, hand);
        assert!(!s.doc.shade.is_empty());
    }
}
