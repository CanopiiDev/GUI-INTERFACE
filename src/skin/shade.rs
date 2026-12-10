//! Auto-shade: LOTC-style shading for a flat-painted skin.
//!
//! Measured on hand-shaded Lord of the Craft skins, the shading is a form
//! gradient per area made of small steps (about 2% lightness each), not
//! sunlight: every side of the player is lit alike, tops are lighter, the
//! light band sits a little above the middle of a part and its lowest third
//! goes darker, each area is darker at its border and corners and lighter
//! inside, shadows turn a touch richer and light a touch paler.
//!
//! The skin is split into *areas*: touching texels of one colour on one
//! layer (and one face). Every area gets a height: higher layers are
//! higher, the overlay (hat, jacket, …) is higher still, and on a single
//! layer some guesses help (skin sits low; a band crossing an area, like a
//! belt, and a spot inside one, like a button, sit on top of it). The
//! user corrects a guess with ↑ / ↓, stored per (layer, colour). Heights
//! give ambient occlusion and the cast shadow.
//!
//! Every area also gets a *material* (skin, hair, leather, fabric, … —
//! guessed, or picked by the user), which sets how it shades: hair gets
//! strands, metal sharp highlights, fur an irregular grain, skin softer
//! and warmer steps.
//!
//! The result is a [`ShadeMap`]; the layers themselves are not touched, and
//! the hand shading is kept separately (see `doc`), so it always survives.

use image::RgbaImage;

use super::doc::{Material, ShadeMap, SkinDoc, TEXELS, rgb_to_hsl};
use super::layout::{
    Face, Model, Part, SKIN, Texel, cuboids, face_normal, surface_point, texel_at,
};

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

/// One shading step, in [`ShadeMap::light`] units: about 2% lightness, the
/// size of one click of PMC's HSL-shift brush that LOTC artists use.
pub const STEP: i32 = 5;

/// How bright each sixth of a side face is, top to bottom, in steps (at
/// contrast 0.5). Measured on LOTC skins: the light band sits a little above
/// the middle and the lowest third goes darker.
const PROFILE: [f32; 6] = [0.0, 1.25, 3.0, 1.5, -2.5, -2.75];

/// The back is shaded much flatter than the front (measured).
const BACK_PROFILE: f32 = 0.35;

/// Top faces are lighter than the sides by this many steps (measured: 8%).
const TOP_LIFT: f32 = 4.0;

/// Darker toward the border of an area, lighter inside: steps by distance
/// from the border (0, 1, 2, 3+), measured.
const BOX: [f32; 4] = [-0.75, 0.0, 0.5, 0.75];

/// Extra darkening of an area's corner texels, in steps.
const CORNER: f32 = 0.5;

/// Two neighbouring texels belong to one area for shading when no colour
/// channel differs by more than this (so a hand-shaded ramp is one area).
const NEAR: i32 = 20;

/// An area for shading: touching texels of near colours on one layer and
/// one face.
struct SoftArea {
    texels: Vec<(u32, u32)>,
    /// Mean colour.
    mean: [f32; 3],
    /// Mean and spread (max − min) of the luminance.
    lum: f32,
    spread: f32,
    /// The share of texels not in the area's most common colour: 0 for a
    /// flat colour, high for an area that is already shaded.
    variety: f32,
    cuboid: usize,
    face: Face,
}

/// Luminance of a pixel, 0..255.
fn lum(p: [u8; 4]) -> f32 {
    0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32
}

/// The shading areas of the flattened skin `img` (with its top layers),
/// and for every texel its area.
fn soft_areas(
    model: Model,
    img: &RgbaImage,
    top: &[Option<usize>],
) -> (Vec<SoftArea>, Vec<Option<usize>>) {
    let boxes = cuboids(model);
    let mut out = Vec::new();
    let mut area_of = vec![None; TEXELS];
    let near = |a: [u8; 4], b: [u8; 4]| (0..3).all(|k| (a[k] as i32 - b[k] as i32).abs() <= NEAR);
    for y in 0..SKIN {
        for x in 0..SKIN {
            let i = (y * SKIN + x) as usize;
            let (Some(t), Some(layer)) = (texel_at(model, x, y), top[i]) else {
                continue;
            };
            if area_of[i].is_some() {
                continue;
            }
            let face = boxes[t.cuboid].face_rect(t.face);
            let id = out.len();
            let mut texels = Vec::new();
            area_of[i] = Some(id);
            let mut todo = vec![(x, y)];
            while let Some((px, py)) = todo.pop() {
                texels.push((px, py));
                let here = img.get_pixel(px, py).0;
                for (dx, dy) in [(1i64, 0i64), (-1, 0), (0, 1), (0, -1)] {
                    let (nx, ny) = (px as i64 + dx, py as i64 + dy);
                    if nx < 0 || ny < 0 || !face.contains(nx as u32, ny as u32) {
                        continue;
                    }
                    let (nx, ny) = (nx as u32, ny as u32);
                    let j = (ny * SKIN + nx) as usize;
                    if area_of[j].is_some() || top[j] != Some(layer) {
                        continue;
                    }
                    if near(here, img.get_pixel(nx, ny).0) {
                        area_of[j] = Some(id);
                        todo.push((nx, ny));
                    }
                }
            }
            let n = texels.len() as f32;
            let mut count: std::collections::HashMap<[u8; 3], usize> =
                std::collections::HashMap::new();
            for &(px, py) in &texels {
                let p = img.get_pixel(px, py).0;
                *count.entry([p[0], p[1], p[2]]).or_default() += 1;
            }
            let most = count.values().copied().max().unwrap_or(0) as f32;
            let mut mean = [0.0; 3];
            let (mut lo, mut hi, mut sum) = (f32::MAX, f32::MIN, 0.0);
            for &(px, py) in &texels {
                let p = img.get_pixel(px, py).0;
                for k in 0..3 {
                    mean[k] += p[k] as f32 / n;
                }
                let l = lum(p);
                lo = lo.min(l);
                hi = hi.max(l);
                sum += l;
            }
            out.push(SoftArea {
                texels,
                mean,
                lum: sum / n,
                spread: hi - lo,
                variety: 1.0 - most / n,
                cuboid: t.cuboid,
                face: t.face,
            });
        }
    }
    (out, area_of)
}

/// For every texel, how far (0..=3) it lies from the border of its area,
/// and whether it is a corner (border on a side and above or below).
fn border_distance(model: Model, area_of: &[Option<usize>]) -> (Vec<u8>, Vec<bool>) {
    let boxes = cuboids(model);
    let mut dist = vec![u8::MAX; TEXELS];
    let mut corner = vec![false; TEXELS];
    let mut queue = std::collections::VecDeque::new();
    let same = |i: usize, x: i64, y: i64, face: &crate::skin::layout::Rect| {
        x >= 0
            && y >= 0
            && face.contains(x as u32, y as u32)
            && area_of[(y as u32 * SKIN + x as u32) as usize] == area_of[i]
    };
    for y in 0..SKIN {
        for x in 0..SKIN {
            let i = (y * SKIN + x) as usize;
            let (Some(_), Some(t)) = (area_of[i], texel_at(model, x, y)) else {
                continue;
            };
            let face = boxes[t.cuboid].face_rect(t.face);
            let (x, y) = (x as i64, y as i64);
            let side = !same(i, x - 1, y, &face) || !same(i, x + 1, y, &face);
            let end = !same(i, x, y - 1, &face) || !same(i, x, y + 1, &face);
            if side || end {
                dist[i] = 0;
                corner[i] = side && end;
                queue.push_back((x as u32, y as u32));
            }
        }
    }
    while let Some((x, y)) = queue.pop_front() {
        let i = (y * SKIN + x) as usize;
        if dist[i] >= 3 {
            continue;
        }
        for (dx, dy) in [(1i64, 0i64), (-1, 0), (0, 1), (0, -1)] {
            let (nx, ny) = (x as i64 + dx, y as i64 + dy);
            if nx < 0 || ny < 0 || nx >= SKIN as i64 || ny >= SKIN as i64 {
                continue;
            }
            let j = (ny as u32 * SKIN + nx as u32) as usize;
            if area_of[j].is_some() && area_of[j] == area_of[i] && dist[j] == u8::MAX {
                dist[j] = dist[i] + 1;
                queue.push_back((nx as u32, ny as u32));
            }
        }
    }
    (dist, corner)
}

/// Whether `rgb` looks like a skin tone.
fn skin_tone(rgb: [f32; 3]) -> bool {
    let (h, s, l) = rgb_to_hsl(rgb.map(|v| v.round() as u8));
    (12.0..=50.0).contains(&h) && (0.15..=0.8).contains(&s) && (0.3..=0.9).contains(&l)
}

/// The material Auto-shade assumes for area `a` (before the user's pick):
/// hair on the head where the top of the head has the same colour, skin
/// for skin tones, leather for dark browns, fabric otherwise. Metal,
/// armour, fur and cloth are only set by hand.
fn guess_material(model: Model, areas: &[SoftArea], a: usize) -> Material {
    let boxes = cuboids(model);
    let area = &areas[a];
    let on_head = |c: usize| boxes[c].part == Part::Head;
    if on_head(area.cuboid) {
        if area.face == Face::Top && !skin_tone(area.mean) {
            return Material::Hair;
        }
        let close = |b: &SoftArea| (0..3).all(|k| (b.mean[k] - area.mean[k]).abs() <= 24.0);
        let like_top = areas
            .iter()
            .any(|b| on_head(b.cuboid) && b.face == Face::Top && close(b) && b.texels.len() >= 4);
        // The face itself (lower front of the head) stays skin.
        let lower_face =
            !boxes[area.cuboid].overlay && area.face == Face::Front && skin_tone(area.mean);
        if like_top && !lower_face {
            return Material::Hair;
        }
    }
    if skin_tone(area.mean) {
        return Material::Skin;
    }
    let (h, s, l) = rgb_to_hsl(area.mean.map(|v| v.round() as u8));
    if (10.0..=45.0).contains(&h) && (0.2..=0.75).contains(&s) && (0.1..=0.42).contains(&l) {
        return Material::Leather;
    }
    Material::Fabric
}

/// How a material shades.
struct Look {
    /// Multiplies the form (light band, area gradient).
    contrast: f32,
    /// Multiplies the colour variation.
    noise: f32,
    /// Multiplies the saturation shift.
    sat: f32,
    /// Multiplies the hue shift.
    hue: f32,
    /// Extra steps on the lightest part: sharp highlights.
    glint: f32,
    /// Hair strands.
    strands: bool,
    /// Irregular, blocky variation.
    fur: bool,
}

fn look(m: Material) -> Look {
    let base = Look {
        contrast: 1.0,
        noise: 1.0,
        sat: 1.0,
        hue: 1.0,
        glint: 0.0,
        strands: false,
        fur: false,
    };
    match m {
        Material::Skin => Look {
            contrast: 0.75,
            noise: 0.4,
            sat: 0.4,
            hue: 0.7,
            ..base
        },
        Material::Hair => Look {
            contrast: 1.15,
            noise: 0.3,
            hue: 0.8,
            strands: true,
            ..base
        },
        Material::Leather => Look {
            contrast: 1.1,
            noise: 0.8,
            sat: 1.5,
            hue: 1.2,
            ..base
        },
        Material::Metal => Look {
            contrast: 1.5,
            noise: 0.3,
            sat: 0.5,
            hue: 0.5,
            glint: 1.5,
            ..base
        },
        Material::Armour => Look {
            contrast: 1.3,
            noise: 0.5,
            sat: 0.6,
            hue: 0.6,
            glint: 1.0,
            ..base
        },
        Material::Fur => Look { fur: true, ..base },
        Material::Cloth => Look {
            contrast: 0.9,
            noise: 0.6,
            ..base
        },
        Material::Fabric | Material::Auto => base,
    }
}

/// The light band and form of a face, in steps (before contrast): where
/// on the part the texel is decides how light it is.
fn form(face: Face, u: u32, v: u32, w: u32, h: u32) -> f32 {
    let fu = (u as f32 + 0.5) / w as f32;
    let fv = (v as f32 + 0.5) / h as f32;
    // A gentle pillow across the face: middle lighter, sides darker.
    let pillow = |f: f32| (1.0 - (2.0 * f - 1.0).powi(2)) * 1.6 - 0.8;
    match face {
        Face::Top => TOP_LIFT + 0.5 * (pillow(fu) + pillow(fv)),
        Face::Bottom => -1.0 + 0.5 * pillow(fu),
        Face::Back => profile(fv) * BACK_PROFILE + pillow(fu),
        Face::Front | Face::Left | Face::Right => profile(fv) + pillow(fu),
    }
}

/// [`PROFILE`] at height `f` (0 top, 1 bottom), smoothly between sixths.
fn profile(f: f32) -> f32 {
    let pos = (f * 6.0 - 0.5).clamp(0.0, 5.0);
    let i = pos.floor() as usize;
    let j = (i + 1).min(5);
    let t = pos - i as f32;
    PROFILE[i] * (1.0 - t) + PROFILE[j] * t
}

/// Fixed per-texel value for hair strands on a face column: −1, 0 or 1,
/// in runs of one or two columns so they read as strands, not noise.
fn strand(cuboid: usize, face: Face, u: u32) -> f32 {
    let n = noise(
        u / 2 * 7 + cuboid as u32 * 31 + face as u32 * 3,
        u % 2 + 101,
    );
    if n > 0.35 {
        1.0
    } else if n < -0.35 {
        -1.0
    } else {
        0.0
    }
}

/// The Auto-shade for `doc` with its current settings.
///
/// Every texel gets a number of *steps* (lighter or darker), made of:
/// the form of its body part (a light band a little above the middle, a
/// darker lower third, lighter tops), its place in its area (darker at
/// the border and corners, lighter inside), its material (hair strands,
/// metal glints, fur), ambient occlusion and cast shadow next to raised
/// areas, a lean toward the light, and a little colour variation. Busy
/// (already detailed) texels get fewer steps, and existing highlights and
/// shadows aren't pushed further. The steps are whole, so the result is
/// crisp pixel art, never a blur. Each step also turns the hue a little
/// (shadows cooler, light warmer) and moves the saturation (shadows richer,
/// light paler).
pub fn auto_shade(doc: &SkinDoc) -> ShadeMap {
    let mut map = ShadeMap::default();
    let model = doc.model;
    let (img, top) = doc.flatten();
    let (regs, region_of) = regions(doc);
    let area_height = heights(doc, &regs, &region_of);
    let height = |x: u32, y: u32| region_of[(y * SKIN + x) as usize].map(|r| area_height[r]);
    let (areas, area_of) = soft_areas(model, &img, &top);
    let (dist, corner) = border_distance(model, &area_of);
    let materials: Vec<Material> = (0..areas.len())
        .map(|a| guess_material(model, &areas, a))
        .collect();
    let boxes = cuboids(model);
    let set = &doc.settings;
    let unit = |v: f32| v.clamp(0.0, 1.0);
    let sun = super::doc::normalize(set.sun);
    let lean = unit(set.light) * 2.0;
    let softness = unit(set.softness);
    for y in 0..SKIN {
        for x in 0..SKIN {
            let i = (y * SKIN + x) as usize;
            let (Some(t), Some(layer), Some(a)) = (texel_at(model, x, y), top[i], area_of[i])
            else {
                continue;
            };
            if !doc.layers[layer].shaded {
                continue;
            }
            let c = boxes[t.cuboid];
            let face = c.face_rect(t.face);
            let px = img.get_pixel(x, y).0;
            let rgb = [px[0], px[1], px[2]];
            let material = doc
                .materials
                .iter()
                .find(|m| m.layer == layer && m.color == rgb && m.material != Material::Auto)
                .map_or(materials[a], |m| m.material);
            let look = look(material);
            let area = &areas[a];

            // Form, area gradient and material pattern.
            let mut shape = form(t.face, t.u, t.v, face.w, face.h);
            let d = dist[i].min(3) as usize;
            shape += BOX[d] * (1.0 - 0.7 * softness);
            if corner[i] {
                shape -= CORNER * (1.0 - 0.7 * softness);
            }
            if look.strands {
                let fv = (t.v as f32 + 0.5) / face.h as f32;
                shape += strand(t.cuboid, t.face, t.u) * (0.8 + 0.4 * fv);
            }
            if look.glint > 0.0 && shape > 1.0 {
                shape += look.glint;
            }
            let mut steps = shape * look.contrast * unit(set.contrast) * 2.0;

            // Lean toward the light: a little lighter on the lit side
            // (front and back count alike).
            let p = surface_point(model, t);
            let (lo, hi) = c.bounds();
            let n = face_normal(t.face);
            let mut rounded = [0.0; 3];
            for k in 0..3 {
                let mid = (lo[k] + hi[k]) / 2.0;
                let half = ((hi[k] - lo[k]) / 2.0).max(0.5);
                let along = if n[k] != 0.0 {
                    0.0
                } else {
                    (p[k] - mid) / half
                };
                rounded[k] = n[k] + BEND * along;
            }
            let rounded = super::doc::normalize(rounded);
            let lit = rounded[0] * sun[0] + rounded[1] * sun[1] + rounded[2].abs() * sun[2].abs();
            steps += lit * 0.75 * lean;

            // Ambient occlusion: darker next to a higher area (either
            // way), and the cast shadow on the side away from the light.
            if let Some(own) = height(x, y) {
                let over = (!c.overlay).then(|| boxes[t.cuboid + 6].face_rect(t.face));
                let higher = |du: i64, dv: i64| {
                    let (nu, nv) = (t.u as i64 + du, t.v as i64 + dv);
                    if nu < 0 || nv < 0 || nu >= face.w as i64 || nv >= face.h as i64 {
                        return false;
                    }
                    let (nu, nv) = (nu as u32, nv as u32);
                    let mut there = height(face.x + nu, face.y + nv);
                    if let Some(o) = over {
                        there = there.max(height(o.x + nu, o.y + nv));
                    }
                    there.is_some_and(|h| h > own)
                };
                let mut ao: f32 = 0.0;
                for (k, dark) in [(1i64, 1.5f32), (2, 0.7)] {
                    if [(k, 0), (-k, 0), (0, k), (0, -k)]
                        .iter()
                        .any(|&(du, dv)| higher(du, dv))
                    {
                        ao = ao.max(dark);
                    }
                }
                steps -= ao * unit(set.ao) * 2.0 * (1.0 - 0.4 * softness);
                if let Some((dx, dy)) = toward_sun(doc, t, sun) {
                    for (k, dark) in SHADOW_FADE {
                        if higher(dx * k, dy * k) {
                            steps -= dark * lean;
                            break;
                        }
                    }
                }
            }

            // Highlights and shadows each have their own slider.
            steps *= if steps > 0.0 {
                0.5 + unit(set.highlight)
            } else {
                0.5 + unit(set.shadow)
            };
            steps *= unit(set.strength);

            // Colour variation: a little fixed texture.
            let grain = if look.fur {
                noise(x / 2 * 2 + y % 2, y / 2) * 1.6
            } else {
                soft_noise(x, y)
            };
            steps += grain * unit(set.texture) * 1.5 * look.noise;

            // Leave existing work alone: busy texels and areas already
            // shaded get less; an existing highlight isn't lightened
            // further, nor an existing shadow darkened.
            steps *= adaptive(&img, &area_of, x, y);
            // An area spread over many close shades is already shaded:
            // shading it again would stack a second layer. A few details
            // in a flat area barely count.
            steps *= (1.0 - area.variety * 1.6).clamp(0.12, 1.0);
            if area.spread > 25.0 {
                steps *= 0.6;
            }
            let rel = lum(px) - area.lum;
            if (rel > 10.0 && steps > 0.0) || (rel < -10.0 && steps < 0.0) {
                steps *= 0.4;
            }
            // Whites keep their highlight small, blacks their shadow.
            let (_, s, l) = rgb_to_hsl(rgb);
            let white = l > 0.8 && s < 0.3;
            let black = l < 0.18;
            if white && steps > 0.0 {
                steps *= 0.5;
            }
            if black && steps < 0.0 {
                steps *= 0.6;
            }

            let steps = steps.round().clamp(-20.0, 20.0);
            if steps == 0.0 {
                continue;
            }
            map.light[i] = (steps as i32 * STEP) as i8;
            // Hue: shadows toward blue (which turns skin and browns toward
            // red, as artists do), light toward yellow; the temperature
            // moves both, and below zero turns them round (cool light,
            // warm shadows). Black's highlights stay cool (charcoal).
            let shift = unit(set.color_shift) * look.hue;
            let temp = set.temperature.clamp(-1.0, 1.0) * 0.5;
            let hue = if steps < 0.0 {
                -(shift + temp) * 8.0 * -steps
            } else if black {
                -(shift * 0.6) * 8.0 * steps
            } else {
                (shift * 0.6 + temp) * 8.0 * steps
            };
            map.hue[i] = hue.round().clamp(-127.0, 127.0) as i8;
            // Saturation: shadows a little richer, light a little paler.
            let sat = -steps * 1.2 * unit(set.saturation) * 2.0 * look.sat;
            map.sat[i] = if white {
                0
            } else {
                sat.round().clamp(-127.0, 127.0) as i8
            };
        }
    }
    map
}

/// How much shading a texel takes by how busy its neighbourhood is: 1 on
/// a flat colour, down to 0.15 where the colours around it already vary
/// a lot. Only neighbours of its own area count, so a hard edge with
/// another colour (a belt) isn't mistaken for detail.
fn adaptive(img: &RgbaImage, area_of: &[Option<usize>], x: u32, y: u32) -> f32 {
    let own = area_of[(y * SKIN + x) as usize];
    let mut vals = Vec::with_capacity(9);
    for dy in -1i64..=1 {
        for dx in -1i64..=1 {
            let (nx, ny) = (x as i64 + dx, y as i64 + dy);
            if nx < 0 || ny < 0 || nx >= SKIN as i64 || ny >= SKIN as i64 {
                continue;
            }
            let (nx, ny) = (nx as u32, ny as u32);
            if area_of[(ny * SKIN + nx) as usize] == own {
                vals.push(lum(img.get_pixel(nx, ny).0));
            }
        }
    }
    let n = vals.len() as f32;
    if n < 2.0 {
        return 1.0;
    }
    let mean = vals.iter().sum::<f32>() / n;
    let sd = (vals.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / n).sqrt();
    (1.0 - sd / 12.0).clamp(0.15, 1.0)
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

/// How far a face bends toward its edges (1: it meets the next face at
/// the same angle, so the light has no step there).
const BEND: f32 = 1.0;

/// How dark a cast shadow is 1, 2 and 3 texels from the higher area, in
/// steps (times the light slider).
const SHADOW_FADE: [(i64, f32); 3] = [(1, 2.0), (2, 1.2), (3, 0.5)];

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
    use crate::skin::doc::{HeightOverride, MaterialOverride, PaintLayer, Preset, ShadeSettings};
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
    fn sides_meet_without_a_jump() {
        let d = default_sun(GREY);
        let m = auto_shade(&d);
        // Body front (x 20..28) meets the body's left side (x 28..32) at
        // x 27 | 28: at most one step apart. (Not the grey head: a head
        // whose top isn't skin reads as hair and gets strands.)
        for v in 20..32 {
            let (a, b) = (light(&m, 27, v) as i32, light(&m, 28, v) as i32);
            assert!((a - b).abs() <= STEP, "row {v}: {a} vs {b}");
        }
    }

    #[test]
    fn top_is_lighter_than_sides() {
        let m = auto_shade(&default_sun(GREY));
        for part in [Part::Head, Part::Body, Part::RightArm, Part::LeftLeg] {
            let top = face_light(&m, part, Face::Top);
            let front = face_light(&m, part, Face::Front);
            assert!(
                top >= front + STEP as f32,
                "{part:?}: top {top} front {front}"
            );
        }
    }

    #[test]
    fn steps_are_whole_pixel_art_steps() {
        let m = auto_shade(&flat(SHIRT));
        assert!(!m.is_empty());
        assert!(m.light.iter().all(|&v| v as i32 % STEP == 0));
    }

    #[test]
    fn limb_bottom_third_is_darker_than_upper_middle() {
        let m = auto_shade(&default_sun(GREY));
        for part in [Part::RightArm, Part::LeftLeg, Part::Body] {
            for face in [Face::Front, Face::Left, Face::Right] {
                let f = rect(part, false, face);
                let row = |y: u32| {
                    (f.x..f.x + f.w)
                        .map(|x| light(&m, x, y) as f32)
                        .sum::<f32>()
                };
                let band = row(f.y + f.h * 5 / 12);
                let low = row(f.y + f.h - 1);
                assert!(
                    band > low + 2.0 * STEP as f32,
                    "{part:?} {face:?}: {band} vs {low}"
                );
            }
        }
    }

    #[test]
    fn area_edges_darker_than_middle() {
        // A large square patch on the body front: its border ring averages
        // darker than its inside (same rows, so the light band cancels).
        let mut d = flat(GREY);
        let f = rect(Part::Body, false, Face::Front);
        let mut patch = PaintLayer::new("Patch");
        for y in f.y + 2..f.y + 9 {
            for x in f.x + 1..f.x + 7 {
                patch.pixels.put_pixel(x, y, Rgba(SHIRT));
            }
        }
        d.layers.push(patch);
        d.settings.texture = 0.0;
        d.settings.ao = 0.0;
        let m = auto_shade(&d);
        let (mut edge, mut inner) = (0.0, 0.0);
        for y in f.y + 3..f.y + 8 {
            edge += light(&m, f.x + 1, y) as f32 + light(&m, f.x + 6, y) as f32;
            inner += light(&m, f.x + 3, y) as f32 + light(&m, f.x + 4, y) as f32;
        }
        assert!(edge < inner, "edge {edge} inner {inner}");
    }

    #[test]
    fn light_changes_gradually_within_a_face() {
        let d = default_sun(GREY);
        let m = auto_shade(&d);
        let f = rect(Part::Body, false, Face::Front);
        for y in f.y..f.y + f.h {
            for x in f.x..f.x + f.w - 1 {
                let step = (light(&m, x, y) as i32 - light(&m, x + 1, y) as i32).abs();
                assert!(step <= 2 * STEP, "{x},{y}: step {step}");
            }
        }
    }

    #[test]
    fn cast_shadow_fades_out() {
        let mut d = flat(SHIRT);
        sun_above(&mut d);
        let plain = auto_shade(&d);
        let mut belt = PaintLayer::new("Belt");
        let f = rect(Part::Body, false, Face::Front);
        for x in f.x..f.x + f.w {
            belt.pixels.put_pixel(x, f.y + 4, Rgba(BELT));
        }
        d.layers.push(belt);
        let m = auto_shade(&d);
        let x = f.x + 3;
        // How much darker than without the belt, 1, 2 and 4 texels below.
        let dark =
            |dy: u32| light(&plain, x, f.y + 4 + dy) as i32 - light(&m, x, f.y + 4 + dy) as i32;
        let (a, b, c) = (dark(1), dark(2), dark(4));
        assert!(a >= b && b >= c && a > c, "fades: {a} {b} {c}");
        assert!(a >= STEP, "a clear shadow right under it: {a}");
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
    fn light_direction_leans_but_never_darkens_a_side() {
        let mut d = flat(GREY);
        d.settings.texture = 0.0;
        d.settings.light = 1.0;
        d.settings.sun = [-1.0, 0.3, 0.0];
        let m = auto_shade(&d);
        // The player's right side (−x, the Right face) faces this light.
        let right = face_light(&m, Part::Body, Face::Right);
        let left = face_light(&m, Part::Body, Face::Left);
        assert!(right > left, "right {right} left {left}");
        assert!(
            left > -3.0 * STEP as f32,
            "the far side stays readable: {left}"
        );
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
                    row(f.y + 1) >= row(f.y + f.h - 2),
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
        // The light counts fully here: the shadow falls below.
        d.settings.light = 1.0;
        let plain = auto_shade(&d);
        let mut belt = PaintLayer::new("Belt");
        let f = rect(Part::Body, false, Face::Front); // 20,20 8×12
        for x in f.x..f.x + f.w {
            belt.pixels.put_pixel(x, f.y + 6, Rgba(BELT));
        }
        d.layers.push(belt);
        let m = auto_shade(&d);
        let (x, below, above, far) = (f.x + 3, f.y + 7, f.y + 5, f.y + 1);
        let darker = |y: u32| light(&plain, x, y) as i32 - light(&m, x, y) as i32;
        assert!(darker(below) >= STEP, "shadow under the belt");
        assert!(
            darker(below) > darker(above),
            "more below (light from above): {} vs {}",
            darker(below),
            darker(above)
        );
        assert_eq!(darker(far), 0, "nothing far from it");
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
        let darker = |y: u32| light(&plain, x, y) as i32 - light(&m, x, y) as i32;
        assert!(darker(edge) >= STEP, "under the jacket's edge");
        assert!(darker(edge) > darker(edge + 3));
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
    fn cold_temperature_gives_cool_light_and_warm_shadows() {
        let mut d = flat(GREY);
        sun_above(&mut d);
        d.settings.temperature = -1.0;
        d.settings.color_shift = 0.0;
        let m = auto_shade(&d);
        let darkest = (0..TEXELS).min_by_key(|&i| m.light[i]).unwrap();
        assert!(m.hue[darkest] > 0, "shadows lean warm");
        let brightest = (0..TEXELS).max_by_key(|&i| m.light[i]).unwrap();
        assert!(m.hue[brightest] < 0, "light leans cool");
    }

    #[test]
    fn shadows_richer_highlights_paler() {
        let m = auto_shade(&flat(SHIRT));
        for i in 0..TEXELS {
            if m.light[i] < 0 {
                assert!(m.sat[i] >= 0, "texel {i}");
            }
            if m.light[i] > 0 {
                assert!(m.sat[i] <= 0, "texel {i}");
            }
        }
        assert!(m.sat.iter().any(|&v| v > 0) && m.sat.iter().any(|&v| v < 0));
    }

    #[test]
    fn white_never_burns_out_black_never_crushes() {
        for preset in Preset::ALL {
            for (color, check) in [([250u8, 250, 250, 255], 0usize), ([12, 12, 14, 255], 1)] {
                let mut d = flat(color);
                d.settings = ShadeSettings::for_preset(preset);
                d.settings.strength = 1.0;
                d.shade = auto_shade(&d);
                let img = d.composite();
                for p in img.pixels().filter(|p| p[3] > 0) {
                    if check == 0 {
                        assert!(
                            p[0].min(p[1]).min(p[2]) < 250 || p.0[..3] == [250, 250, 250],
                            "{p:?}"
                        );
                        assert!(p.0[..3] != [255, 255, 255], "{preset:?}: burnt {p:?}");
                    } else {
                        assert!(p.0[..3] != [0, 0, 0], "{preset:?}: crushed {p:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn detailed_area_is_shaded_less_than_flat() {
        // Same body front, once flat and once checkered with near colours
        // (busy detail, like hand shading): the busy one gets smaller changes.
        let flat_doc = default_sun(SHIRT);
        let mut busy = flat_doc.clone();
        let f = rect(Part::Body, false, Face::Front);
        for y in f.y..f.y + f.h {
            for x in f.x..f.x + f.w {
                if (x + y) % 2 == 0 {
                    busy.layers[0]
                        .pixels
                        .put_pixel(x, y, Rgba([78, 108, 188, 255]));
                }
            }
        }
        let size = |m: &ShadeMap| {
            let mut sum = 0;
            for y in f.y..f.y + f.h {
                for x in f.x..f.x + f.w {
                    sum += (light(m, x, y) as i32).abs();
                }
            }
            sum
        };
        let (a, b) = (size(&auto_shade(&flat_doc)), size(&auto_shade(&busy)));
        assert!(b * 2 < a, "busy {b} flat {a}");
    }

    #[test]
    fn shaded_skin_changes_little() {
        // Shade a flat skin and bake it: shading it again, with any
        // preset, adds at most a quarter of the first pass (it reads as
        // already shaded).
        for preset in Preset::ALL {
            for color in [SHIRT, SKIN_TONE, GREY] {
                let mut d = flat(color);
                d.settings = ShadeSettings::for_preset(preset);
                d.shade = auto_shade(&d);
                let first: i32 = d.shade.light.iter().map(|&v| (v as i32).abs()).sum();
                d.bake();
                let again: i32 = auto_shade(&d).light.iter().map(|&v| (v as i32).abs()).sum();
                assert!(
                    again * 4 <= first,
                    "{preset:?} {color:?}: again {again} first {first}"
                );
            }
        }
    }

    #[test]
    fn hair_gets_strands() {
        // Brown on the whole head: the top of the head makes it hair, and
        // the back of the head gets column-wise strands.
        let hair = [95u8, 60, 40, 255];
        let mut d = flat(SHIRT);
        d.settings.texture = 0.0;
        for face in Face::ALL {
            let r = rect(Part::Head, false, face);
            for y in r.y..r.y + r.h {
                for x in r.x..r.x + r.w {
                    d.layers[0].pixels.put_pixel(x, y, Rgba(hair));
                }
            }
        }
        let with = auto_shade(&d);
        d.materials.push(MaterialOverride {
            layer: 0,
            color: [95, 60, 40],
            material: Material::Fabric,
        });
        let without = auto_shade(&d);
        let back = rect(Part::Head, false, Face::Back);
        let y = back.y + 2;
        let differs = (back.x..back.x + back.w)
            .filter(|&x| light(&with, x, y) != light(&without, x, y))
            .count();
        assert!(differs >= 2, "strands change some columns: {differs}");
    }

    #[test]
    fn metal_has_sharper_highlights_than_fabric() {
        let mut d = flat(GREY);
        d.settings.texture = 0.0;
        let fabric = auto_shade(&d);
        d.materials.push(MaterialOverride {
            layer: 0,
            color: [150, 150, 150],
            material: Material::Metal,
        });
        let metal = auto_shade(&d);
        let max = |m: &ShadeMap| m.light.iter().copied().max().unwrap();
        let min = |m: &ShadeMap| m.light.iter().copied().min().unwrap();
        assert!(max(&metal) > max(&fabric));
        assert!(
            max(&metal) as i32 - min(&metal) as i32 > max(&fabric) as i32 - min(&fabric) as i32
        );
    }

    #[test]
    fn presets_order_by_strength() {
        let size = |p: Preset| {
            let mut d = flat(SHIRT);
            d.settings = ShadeSettings::for_preset(p);
            auto_shade(&d)
                .light
                .iter()
                .map(|&v| (v as i32).abs())
                .sum::<i32>()
        };
        let (s, dt, r) = (
            size(Preset::SoftLotc),
            size(Preset::DetailedLotc),
            size(Preset::RichArtistic),
        );
        assert!(s < dt && dt < r, "{s} {dt} {r}");
        assert_eq!(
            ShadeSettings::default(),
            ShadeSettings::for_preset(Preset::SoftLotc)
        );
    }

    #[test]
    fn skin_and_leather_are_guessed() {
        let mut d = flat(SKIN_TONE);
        let f = rect(Part::Body, false, Face::Front);
        for x in f.x..f.x + f.w {
            for y in f.y + 5..f.y + 7 {
                d.layers[0].pixels.put_pixel(x, y, Rgba([80, 50, 30, 255]));
            }
        }
        let (img, top) = d.flatten();
        let (areas, of) = soft_areas(d.model, &img, &top);
        let at =
            |x: u32, y: u32| guess_material(d.model, &areas, of[(y * SKIN + x) as usize].unwrap());
        assert_eq!(at(f.x + 2, f.y + 1), Material::Skin);
        assert_eq!(at(f.x + 2, f.y + 5), Material::Leather);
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

/// Calibration against real hand-shaded skins (not in the repository: they
/// belong to their artists). Run with
/// `PECCHI_REFS=<dir of 64×64 PNGs> PECCHI_OUT=<dir> cargo test calibrate -- --ignored --nocapture`.
///
/// Each skin is made flat (near colours per face merged into their mean),
/// shaded again with every preset, and compared with what the artist did:
/// the correlation and size of our change against the artist's change
/// (original − flat), per face kind and top to bottom. A sheet per skin
/// (original | flat | Soft | Detailed | Rich) is written to `PECCHI_OUT`.
#[cfg(test)]
mod calibrate {
    use super::*;
    use crate::skin::doc::{Preset, ShadeSettings};
    use image::Rgba;

    /// `orig` with every shading area painted in its mean colour.
    fn flatten_colours(model: Model, orig: &RgbaImage) -> RgbaImage {
        let top: Vec<Option<usize>> = orig.pixels().map(|p| (p[3] > 0).then_some(0)).collect();
        let (areas, _) = soft_areas(model, orig, &top);
        let mut flat = orig.clone();
        for a in &areas {
            let c = a.mean.map(|v| v.round() as u8);
            for &(x, y) in &a.texels {
                let alpha = orig.get_pixel(x, y)[3];
                flat.put_pixel(x, y, Rgba([c[0], c[1], c[2], alpha]));
            }
        }
        flat
    }

    fn stats(a: &[f32], b: &[f32]) -> (f32, f32) {
        let n = a.len() as f32;
        let (ma, mb) = (a.iter().sum::<f32>() / n, b.iter().sum::<f32>() / n);
        let (mut sab, mut saa, mut sbb) = (0.0, 0.0, 0.0);
        for (x, y) in a.iter().zip(b) {
            sab += (x - ma) * (y - mb);
            saa += (x - ma).powi(2);
            sbb += (y - mb).powi(2);
        }
        (
            sab / (saa * sbb).sqrt().max(1e-6),
            (sbb / saa.max(1e-6)).sqrt(),
        )
    }

    #[test]
    #[ignore]
    fn calibrate() {
        let (Ok(refs), Ok(out)) = (std::env::var("PECCHI_REFS"), std::env::var("PECCHI_OUT"))
        else {
            return;
        };
        let mut files: Vec<_> = std::fs::read_dir(&refs)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "png"))
            .collect();
        files.sort();
        let mut total: Vec<(Vec<f32>, Vec<f32>)> = vec![(vec![], vec![]); 3];
        let mut kinds: Vec<std::collections::BTreeMap<String, (f32, f32, f32)>> =
            vec![Default::default(); 3];
        for path in files {
            let bytes = std::fs::read(&path).unwrap();
            let Ok(doc) = crate::skin::store::import_png(&bytes, "ref") else {
                continue;
            };
            let orig = doc.layers[0].pixels.clone();
            let flat = flatten_colours(doc.model, &orig);
            let mut sheet = RgbaImage::new(64 * 5, 64);
            image::imageops::overlay(&mut sheet, &orig, 0, 0);
            image::imageops::overlay(&mut sheet, &flat, 64, 0);
            for (k, preset) in Preset::ALL.into_iter().enumerate() {
                let mut d = doc.clone();
                d.layers[0].pixels = flat.clone();
                d.settings = ShadeSettings::for_preset(preset);
                d.shade = auto_shade(&d);
                let shaded = d.composite();
                image::imageops::overlay(&mut sheet, &shaded, 64 * (k as i64 + 2), 0);
                for y in 0..SKIN {
                    for x in 0..SKIN {
                        let Some(t) = texel_at(d.model, x, y) else {
                            continue;
                        };
                        let (o, f, s) = (
                            orig.get_pixel(x, y).0,
                            flat.get_pixel(x, y).0,
                            shaded.get_pixel(x, y).0,
                        );
                        if o[3] < 200 {
                            continue;
                        }
                        let (a, b) = (lum(o) - lum(f), lum(s) - lum(f));
                        total[k].0.push(a);
                        total[k].1.push(b);
                        let face = cuboids(d.model)[t.cuboid].face_rect(t.face);
                        let sixth = if matches!(t.face, Face::Top | Face::Bottom) {
                            String::new()
                        } else {
                            format!(" row{}", t.v * 6 / face.h)
                        };
                        for key in [format!("{:?}", t.face), format!("side{sixth}")] {
                            let e = kinds[k].entry(key).or_default();
                            e.0 += a;
                            e.1 += b;
                            e.2 += 1.0;
                        }
                    }
                }
            }
            let name = path.file_name().unwrap().to_string_lossy().to_string();
            let big = image::imageops::resize(
                &sheet,
                64 * 5 * 4,
                64 * 4,
                image::imageops::FilterType::Nearest,
            );
            big.save(std::path::Path::new(&out).join(name)).unwrap();
        }
        for (k, preset) in Preset::ALL.into_iter().enumerate() {
            let (corr, ratio) = stats(&total[k].0, &total[k].1);
            println!(
                "{:14} corr {corr:+.3}  size ours/artist {ratio:.2}",
                preset.name()
            );
            for (key, (a, b, n)) in &kinds[k] {
                if key.starts_with("side") && !key.contains("row") {
                    continue;
                }
                println!("    {key:10} artist {:+6.1}  ours {:+6.1}", a / n, b / n);
            }
        }
    }
}
