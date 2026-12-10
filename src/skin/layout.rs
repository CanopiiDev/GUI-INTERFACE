//! Where every pixel of a 64×64 Minecraft (Java) skin sits on the player.
//!
//! A skin is 12 boxes ("cuboids"): head, body, two arms and two legs, each
//! with a slightly bigger copy on top (hat, jacket, sleeves, pants: the
//! "overlay"). Each box has six faces, and each face is a rectangle in the
//! texture, laid out the way Minecraft does it ("box UV").
//!
//! Model space is in skin pixels: y points up, the player faces −z, the
//! player's right arm is at −x, and feet stand on y = 0 (32 px tall).

use image::RgbaImage;
use serde::{Deserialize, Serialize};

/// A skin is `SKIN`×`SKIN` pixels.
pub const SKIN: u32 = 64;

/// Arm width: Classic ("Steve-like") arms are 4 px wide, Slim ones 3 px.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Model {
    #[default]
    Classic,
    Slim,
}

/// A body part.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    Head,
    Body,
    RightArm,
    LeftArm,
    RightLeg,
    LeftLeg,
}

impl Part {
    /// All parts, in the order [`cuboids`] uses.
    pub const ALL: [Part; 6] = [
        Part::Head,
        Part::Body,
        Part::RightArm,
        Part::LeftArm,
        Part::RightLeg,
        Part::LeftLeg,
    ];

    /// The same part on the other side of the body (head and body stay).
    pub fn mirrored(self) -> Part {
        match self {
            Part::RightArm => Part::LeftArm,
            Part::LeftArm => Part::RightArm,
            Part::RightLeg => Part::LeftLeg,
            Part::LeftLeg => Part::RightLeg,
            other => other,
        }
    }
}

/// A side of a box. Right and Left are the player's right and left.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face {
    Top,
    Bottom,
    Right,
    Front,
    Left,
    Back,
}

impl Face {
    /// All faces.
    pub const ALL: [Face; 6] = [
        Face::Top,
        Face::Bottom,
        Face::Right,
        Face::Front,
        Face::Left,
        Face::Back,
    ];
}

/// A rectangle of texels in the skin texture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

impl Rect {
    /// Whether texel (`x`, `y`) lies inside.
    pub fn contains(&self, x: u32, y: u32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
}

/// One box of the player model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cuboid {
    pub part: Part,
    /// Part of the outer layer (hat, jacket, sleeves, pants)?
    pub overlay: bool,
    /// Width (x), height (y) and depth (z) in skin pixels.
    pub size: [u32; 3],
    /// Top-left corner of its area in the texture.
    pub uv: [u32; 2],
    /// The corner with the smallest x, y and z, in model space.
    pub min: [f32; 3],
    /// How far the overlay sticks out on every side (0 for the base).
    pub inflate: f32,
}

/// The 12 boxes of `model`: the six base parts, then their six overlays in
/// the same order.
pub fn cuboids(model: Model) -> [Cuboid; 12] {
    let arm = if model == Model::Slim { 3 } else { 4 };
    let arm_f = arm as f32;
    // (part, size, base uv, overlay uv, min corner)
    type Spec = (Part, [u32; 3], [u32; 2], [u32; 2], [f32; 3]);
    let parts: [Spec; 6] = [
        (Part::Head, [8, 8, 8], [0, 0], [32, 0], [-4.0, 24.0, -4.0]),
        (
            Part::Body,
            [8, 12, 4],
            [16, 16],
            [16, 32],
            [-4.0, 12.0, -2.0],
        ),
        (
            Part::RightArm,
            [arm, 12, 4],
            [40, 16],
            [40, 32],
            [-4.0 - arm_f, 12.0, -2.0],
        ),
        (
            Part::LeftArm,
            [arm, 12, 4],
            [32, 48],
            [48, 48],
            [4.0, 12.0, -2.0],
        ),
        (
            Part::RightLeg,
            [4, 12, 4],
            [0, 16],
            [0, 32],
            [-4.0, 0.0, -2.0],
        ),
        (
            Part::LeftLeg,
            [4, 12, 4],
            [16, 48],
            [0, 48],
            [0.0, 0.0, -2.0],
        ),
    ];
    std::array::from_fn(|i| {
        let (part, size, base_uv, over_uv, min) = parts[i % 6];
        let overlay = i >= 6;
        Cuboid {
            part,
            overlay,
            size,
            uv: if overlay { over_uv } else { base_uv },
            min,
            inflate: match (overlay, part) {
                (false, _) => 0.0,
                (true, Part::Head) => 0.5,
                (true, _) => 0.25,
            },
        }
    })
}

impl Cuboid {
    /// Where `face` sits in the texture (Minecraft's box UV layout).
    pub fn face_rect(&self, face: Face) -> Rect {
        let [w, h, d] = self.size;
        let [u, v] = self.uv;
        let (x, y, w, h) = match face {
            Face::Top => (u + d, v, w, d),
            Face::Bottom => (u + d + w, v, w, d),
            Face::Right => (u, v + d, d, h),
            Face::Front => (u + d, v + d, w, h),
            Face::Left => (u + d + w, v + d, d, h),
            Face::Back => (u + 2 * d + w, v + d, w, h),
        };
        Rect { x, y, w, h }
    }

    /// The box's corners grown by its overlay distance.
    pub fn bounds(&self) -> ([f32; 3], [f32; 3]) {
        let s = self.size.map(|v| v as f32);
        let i = self.inflate;
        let min = [self.min[0] - i, self.min[1] - i, self.min[2] - i];
        let max = [
            self.min[0] + s[0] + i,
            self.min[1] + s[1] + i,
            self.min[2] + s[2] + i,
        ];
        (min, max)
    }

    /// The point on `face` at texture position (`fu`, `fv`), measured in
    /// texels from the face's top-left corner (fractions allowed, so
    /// (0.5, 0.5) is the middle of the first texel). Follows Minecraft's
    /// box UV: the front reads left to right across +x, the sides wrap
    /// around, top and bottom put their first row at the back.
    pub fn face_point(&self, face: Face, fu: f32, fv: f32) -> [f32; 3] {
        let (lo, hi) = self.bounds();
        let s = self.size.map(|v| v as f32);
        // Texels → model units (overlays are a little bigger than their texels).
        let k = [
            (hi[0] - lo[0]) / s[0],
            (hi[1] - lo[1]) / s[1],
            (hi[2] - lo[2]) / s[2],
        ];
        let (x0, y0, z0, x1, y1, z1) = (lo[0], lo[1], lo[2], hi[0], hi[1], hi[2]);
        match face {
            Face::Front => [x0 + fu * k[0], y1 - fv * k[1], z0],
            Face::Back => [x1 - fu * k[0], y1 - fv * k[1], z1],
            Face::Right => [x0, y1 - fv * k[1], z1 - fu * k[2]],
            Face::Left => [x1, y1 - fv * k[1], z0 + fu * k[2]],
            Face::Top => [x0 + fu * k[0], y1, z1 - fv * k[2]],
            Face::Bottom => [x0 + fu * k[0], y0, z1 - fv * k[2]],
        }
    }

    /// The opposite of [`Cuboid::face_point`]: which texel of `face` holds
    /// model point `p` (clamped onto the face).
    pub fn texel_of(&self, face: Face, p: [f32; 3]) -> (u32, u32) {
        let (lo, hi) = self.bounds();
        let s = self.size.map(|v| v as f32);
        let k = [
            (hi[0] - lo[0]) / s[0],
            (hi[1] - lo[1]) / s[1],
            (hi[2] - lo[2]) / s[2],
        ];
        let (fu, fv) = match face {
            Face::Front => ((p[0] - lo[0]) / k[0], (hi[1] - p[1]) / k[1]),
            Face::Back => ((hi[0] - p[0]) / k[0], (hi[1] - p[1]) / k[1]),
            Face::Right => ((hi[2] - p[2]) / k[2], (hi[1] - p[1]) / k[1]),
            Face::Left => ((p[2] - lo[2]) / k[2], (hi[1] - p[1]) / k[1]),
            Face::Top | Face::Bottom => ((p[0] - lo[0]) / k[0], (hi[2] - p[2]) / k[2]),
        };
        let r = self.face_rect(face);
        let clamp = |f: f32, n: u32| (f.floor().max(0.0) as u32).min(n - 1);
        (clamp(fu, r.w), clamp(fv, r.h))
    }
}

/// Which way `face` points (outward).
pub fn face_normal(face: Face) -> [f32; 3] {
    match face {
        Face::Top => [0.0, 1.0, 0.0],
        Face::Bottom => [0.0, -1.0, 0.0],
        Face::Right => [-1.0, 0.0, 0.0],
        Face::Left => [1.0, 0.0, 0.0],
        Face::Front => [0.0, 0.0, -1.0],
        Face::Back => [0.0, 0.0, 1.0],
    }
}

/// A texel that belongs to the model: which box, which face, and where on
/// that face (`u` across, `v` down, from the face's top-left).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Texel {
    pub cuboid: usize,
    pub face: Face,
    pub u: u32,
    pub v: u32,
}

/// What texture texel (`x`, `y`) paints, or `None` for the unused parts of
/// the texture (including the two spare columns of Slim arms).
pub fn texel_at(model: Model, x: u32, y: u32) -> Option<Texel> {
    let boxes = cuboids(model);
    for (i, c) in boxes.iter().enumerate() {
        for face in Face::ALL {
            let r = c.face_rect(face);
            if r.contains(x, y) {
                return Some(Texel {
                    cuboid: i,
                    face,
                    u: x - r.x,
                    v: y - r.y,
                });
            }
        }
    }
    None
}

/// The texture position of `t`.
pub fn texel_xy(model: Model, t: Texel) -> (u32, u32) {
    let r = cuboids(model)[t.cuboid].face_rect(t.face);
    (r.x + t.u, r.y + t.v)
}

/// The middle of texel `t` on its (overlay-grown) box, in model space.
pub fn surface_point(model: Model, t: Texel) -> [f32; 3] {
    cuboids(model)[t.cuboid].face_point(t.face, t.u as f32 + 0.5, t.v as f32 + 0.5)
}

/// The texel on the other side of the body: right arm ↔ left arm, right
/// leg ↔ left leg (sleeves and pants too); head and body mirror onto
/// themselves around their middle. `None` for unused texels.
pub fn mirror(model: Model, x: u32, y: u32) -> Option<(u32, u32)> {
    let t = texel_at(model, x, y)?;
    let boxes = cuboids(model);
    let c = boxes[t.cuboid];
    // The other side's box: same layer, mirrored part.
    let other = boxes
        .iter()
        .position(|o| o.overlay == c.overlay && o.part == c.part.mirrored())?;
    let face = match t.face {
        Face::Right => Face::Left,
        Face::Left => Face::Right,
        f => f,
    };
    let mut p = c.face_point(t.face, t.u as f32 + 0.5, t.v as f32 + 0.5);
    p[0] = -p[0];
    let (u, v) = boxes[other].texel_of(face, p);
    Some(texel_xy(
        model,
        Texel {
            cuboid: other,
            face,
            u,
            v,
        },
    ))
}

/// Turns an old 64×32 skin into a 64×64 one the way Minecraft does: the
/// top half is kept, and the left arm and leg (which old skins don't have)
/// become mirror images of the right ones. Any other size is returned as is.
pub fn upgrade_legacy(img: &RgbaImage) -> RgbaImage {
    if img.dimensions() != (SKIN, SKIN / 2) {
        return img.clone();
    }
    let mut out = RgbaImage::new(SKIN, SKIN);
    for (x, y, p) in img.enumerate_pixels() {
        out.put_pixel(x, y, *p);
    }
    let boxes = cuboids(Model::Classic);
    for y in 0..SKIN {
        for x in 0..SKIN {
            let Some(t) = texel_at(Model::Classic, x, y) else {
                continue;
            };
            let c = boxes[t.cuboid];
            if c.overlay || !matches!(c.part, Part::LeftArm | Part::LeftLeg) {
                continue;
            }
            if let Some((sx, sy)) = mirror(Model::Classic, x, y) {
                out.put_pixel(x, y, *img.get_pixel(sx, sy));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rect of `face` on the box of `part` (base or overlay).
    fn rect(model: Model, part: Part, overlay: bool, face: Face) -> Rect {
        let c = cuboids(model)
            .into_iter()
            .find(|c| c.part == part && c.overlay == overlay)
            .unwrap();
        c.face_rect(face)
    }

    fn r(x: u32, y: u32, w: u32, h: u32) -> Rect {
        Rect { x, y, w, h }
    }

    #[test]
    fn head_and_hat_front_rects() {
        let m = Model::Classic;
        assert_eq!(rect(m, Part::Head, false, Face::Front), r(8, 8, 8, 8));
        assert_eq!(rect(m, Part::Head, true, Face::Front), r(40, 8, 8, 8));
        assert_eq!(rect(m, Part::Head, false, Face::Top), r(8, 0, 8, 8));
        assert_eq!(rect(m, Part::Head, false, Face::Back), r(24, 8, 8, 8));
    }

    #[test]
    fn body_and_limbs_front_rects() {
        let (c, s) = (Model::Classic, Model::Slim);
        assert_eq!(rect(c, Part::Body, false, Face::Front), r(20, 20, 8, 12));
        assert_eq!(rect(c, Part::Body, true, Face::Front), r(20, 36, 8, 12));
        assert_eq!(
            rect(c, Part::RightArm, false, Face::Front),
            r(44, 20, 4, 12)
        );
        assert_eq!(
            rect(s, Part::RightArm, false, Face::Front),
            r(44, 20, 3, 12)
        );
        assert_eq!(rect(c, Part::LeftArm, false, Face::Front), r(36, 52, 4, 12));
        assert_eq!(rect(c, Part::LeftArm, true, Face::Front), r(52, 52, 4, 12));
        assert_eq!(rect(c, Part::RightLeg, false, Face::Front), r(4, 20, 4, 12));
        assert_eq!(rect(c, Part::LeftLeg, false, Face::Front), r(20, 52, 4, 12));
        assert_eq!(rect(c, Part::RightLeg, true, Face::Front), r(4, 36, 4, 12));
        assert_eq!(rect(c, Part::LeftLeg, true, Face::Front), r(4, 52, 4, 12));
    }

    #[test]
    fn texel_round_trip() {
        for model in [Model::Classic, Model::Slim] {
            let mut owned = 0;
            for y in 0..SKIN {
                for x in 0..SKIN {
                    if let Some(t) = texel_at(model, x, y) {
                        owned += 1;
                        assert_eq!(texel_xy(model, t), (x, y));
                    }
                }
            }
            // Classic uses 2 × (head 384 + body 352 + 4 limbs × 224).
            if model == Model::Classic {
                assert_eq!(owned, 2 * (384 + 352 + 4 * 224));
            }
        }
    }

    #[test]
    fn slim_arm_unused_texels_have_no_owner() {
        for y in 20..32 {
            assert_eq!(texel_at(Model::Slim, 54, y), None);
            assert_eq!(texel_at(Model::Slim, 55, y), None);
            assert!(texel_at(Model::Classic, 54, y).is_some());
        }
        // The left arm's back column 46..48 is spare on Slim too.
        assert_eq!(texel_at(Model::Slim, 47, 60), None);
        assert!(texel_at(Model::Classic, 47, 60).is_some());
    }

    #[test]
    fn mirror_maps_right_arm_to_left_arm() {
        assert_eq!(mirror(Model::Classic, 44, 20), Some((39, 52)));
        // Head front: first column ↔ last column.
        assert_eq!(mirror(Model::Classic, 8, 10), Some((15, 10)));
        // Right leg's outer side ↔ left leg's outer side.
        let right_side = rect(Model::Classic, Part::RightLeg, false, Face::Right);
        let left_side = rect(Model::Classic, Part::LeftLeg, false, Face::Left);
        let (mx, my) = mirror(Model::Classic, right_side.x, right_side.y).unwrap();
        assert!(left_side.contains(mx, my));
        for model in [Model::Classic, Model::Slim] {
            for y in 0..SKIN {
                for x in 0..SKIN {
                    if let Some(m) = mirror(model, x, y) {
                        assert_eq!(mirror(model, m.0, m.1), Some((x, y)), "{model:?} {x},{y}");
                    } else {
                        assert!(texel_at(model, x, y).is_none());
                    }
                }
            }
        }
    }

    #[test]
    fn legacy_skin_is_upgraded() {
        let mut old = RgbaImage::new(64, 32);
        for (x, y, p) in old.enumerate_pixels_mut() {
            *p = image::Rgba([x as u8 * 4, y as u8 * 8, 7, 255]);
        }
        let new = upgrade_legacy(&old);
        assert_eq!(new.dimensions(), (64, 64));
        assert_eq!(new.get_pixel(10, 10), old.get_pixel(10, 10));
        // Left leg front (20,52 4×12) = right leg front (4,20) flipped.
        for v in 0..12 {
            for u in 0..4 {
                assert_eq!(
                    new.get_pixel(20 + u, 52 + v),
                    old.get_pixel(4 + 3 - u, 20 + v)
                );
            }
        }
        // The overlay of the new left arm stays empty.
        assert_eq!(new.get_pixel(52, 52)[3], 0);
    }
}
