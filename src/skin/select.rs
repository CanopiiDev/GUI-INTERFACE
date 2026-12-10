//! Selections: which texels the paint tools may change. Picked by colour,
//! by drawing a lasso, or a whole block (head, arm, …) at a time. A
//! selection belongs to the editor, not the skin: it isn't saved and isn't
//! an undo step (like Blockbench).

use super::doc::SkinDoc;
use super::layout::{Cuboid, Face, Model, SKIN, cuboids, texel_at};

/// How a new pick combines with the selection there is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Combine {
    /// The pick becomes the selection.
    Replace,
    /// Shift: added to it.
    Add,
    /// Ctrl: taken out of it.
    Subtract,
}

/// A set of texels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Selection {
    bits: Vec<bool>,
}

impl Default for Selection {
    fn default() -> Self {
        Selection {
            bits: vec![false; (SKIN * SKIN) as usize],
        }
    }
}

impl Selection {
    /// Every texel the model paints.
    pub fn all(model: Model) -> Selection {
        let mut s = Selection::default();
        for c in cuboids(model) {
            s.add_box(&c);
        }
        s
    }

    /// Selects every face of box `c`.
    fn add_box(&mut self, c: &Cuboid) {
        for face in Face::ALL {
            let r = c.face_rect(face);
            for y in r.y..r.y + r.h {
                for x in r.x..r.x + r.w {
                    self.insert(x, y);
                }
            }
        }
    }

    /// Whether texel (`x`, `y`) is selected.
    pub fn contains(&self, x: u32, y: u32) -> bool {
        x < SKIN && y < SKIN && self.bits[(y * SKIN + x) as usize]
    }

    /// Selects texel (`x`, `y`).
    pub fn insert(&mut self, x: u32, y: u32) {
        if x < SKIN && y < SKIN {
            self.bits[(y * SKIN + x) as usize] = true;
        }
    }

    /// Nothing selected?
    pub fn is_empty(&self) -> bool {
        !self.bits.contains(&true)
    }

    /// The selected texels, row by row.
    pub fn texels(&self) -> Vec<(u32, u32)> {
        (0..SKIN * SKIN)
            .filter(|&i| self.bits[i as usize])
            .map(|i| (i % SKIN, i / SKIN))
            .collect()
    }

    /// Combines `pick` into this selection.
    pub fn combine(&mut self, pick: &Selection, how: Combine) {
        match how {
            Combine::Replace => self.bits.clone_from(&pick.bits),
            Combine::Add => {
                for (a, &b) in self.bits.iter_mut().zip(&pick.bits) {
                    *a |= b;
                }
            }
            Combine::Subtract => {
                for (a, &b) in self.bits.iter_mut().zip(&pick.bits) {
                    *a &= !b;
                }
            }
        }
    }

    /// Every texel the model paints that isn't selected now.
    pub fn invert(&mut self, model: Model) {
        let mut all = Selection::all(model);
        all.combine(self, Combine::Subtract);
        *self = all;
    }
}

/// The texels on the active layer with exactly the colour of (`x`, `y`).
pub fn by_color(doc: &SkinDoc, x: u32, y: u32) -> Selection {
    let mut s = Selection::default();
    let layer = &doc.layers[doc.active.min(doc.layers.len() - 1)].pixels;
    if x >= SKIN || y >= SKIN {
        return s;
    }
    let want = layer.get_pixel(x, y).0;
    for (tx, ty) in Selection::all(doc.model).texels() {
        if layer.get_pixel(tx, ty).0 == want {
            s.insert(tx, ty);
        }
    }
    s
}

/// Every texel of the block (head, body, an arm, a leg, or one of their
/// overlays) that (`x`, `y`) is on.
pub fn by_block(model: Model, x: u32, y: u32) -> Selection {
    let mut s = Selection::default();
    if let Some(t) = texel_at(model, x, y) {
        s.add_box(&cuboids(model)[t.cuboid]);
    }
    s
}

/// The texels whose middle lies inside `polygon` (in texture coordinates,
/// one unit per texel), for the lasso in the 2D view.
pub fn in_polygon(model: Model, polygon: &[(f32, f32)]) -> Selection {
    let mut s = Selection::default();
    for (x, y) in Selection::all(model).texels() {
        if inside(polygon, (x as f32 + 0.5, y as f32 + 0.5)) {
            s.insert(x, y);
        }
    }
    s
}

/// Whether point `p` lies inside `polygon` (even-odd rule).
pub fn inside(polygon: &[(f32, f32)], (px, py): (f32, f32)) -> bool {
    // Count the edges a ray to the right crosses.
    let mut hit = false;
    let n = polygon.len();
    for i in 0..n {
        let (x1, y1) = polygon[i];
        let (x2, y2) = polygon[(i + 1) % n];
        if (y1 > py) != (y2 > py) && px < x1 + (py - y1) / (y2 - y1) * (x2 - x1) {
            hit = !hit;
        }
    }
    hit
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn owned(model: Model) -> usize {
        (0..SKIN)
            .flat_map(|y| (0..SKIN).map(move |x| (x, y)))
            .filter(|&(x, y)| texel_at(model, x, y).is_some())
            .count()
    }

    #[test]
    fn all_is_every_painted_texel() {
        for model in [Model::Classic, Model::Slim] {
            let s = Selection::all(model);
            assert_eq!(s.texels().len(), owned(model));
            assert!(!s.contains(0, 0), "top-left corner is unused");
        }
    }

    #[test]
    fn combine_replaces_adds_and_subtracts() {
        let mut a = Selection::default();
        a.insert(9, 9);
        let mut b = Selection::default();
        b.insert(10, 9);
        let mut s = a.clone();
        s.combine(&b, Combine::Replace);
        assert_eq!(s, b);
        s.combine(&a, Combine::Add);
        assert_eq!(s.texels(), vec![(9, 9), (10, 9)]);
        s.combine(&b, Combine::Subtract);
        assert_eq!(s, a);
    }

    #[test]
    fn invert_keeps_to_painted_texels() {
        let mut s = Selection::default();
        s.insert(9, 9);
        s.invert(Model::Slim);
        assert!(!s.contains(9, 9));
        assert!(!s.contains(0, 0));
        assert_eq!(s.texels().len(), owned(Model::Slim) - 1);
    }

    #[test]
    fn by_color_selects_that_colour_on_the_active_layer() {
        let mut d = SkinDoc::new("t", Model::Classic);
        let red = Rgba([200, 0, 0, 255]);
        for (x, y) in [(9, 9), (40, 22), (20, 25)] {
            d.layers[0].pixels.put_pixel(x, y, red);
        }
        d.layers[0].pixels.put_pixel(10, 9, Rgba([201, 0, 0, 255]));
        let s = by_color(&d, 9, 9);
        assert_eq!(s.texels(), vec![(9, 9), (40, 22), (20, 25)]);
    }

    #[test]
    fn by_block_selects_every_face_of_the_box() {
        // A texel on the head's front: all 6 faces of the head, 8×8 each.
        let s = by_block(Model::Classic, 9, 9);
        assert_eq!(s.texels().len(), 6 * 64);
        assert!(s.contains(8, 0) && s.contains(31, 15));
        assert!(!s.contains(40, 9), "the hat is its own block");
        // An unused texel picks nothing.
        assert!(by_block(Model::Classic, 0, 0).is_empty());
    }

    #[test]
    fn polygon_selects_texels_with_their_middle_inside() {
        // A square around the head's front 8..16 × 8..16, reaching into
        // the unused corner at 0..8 × 0..8.
        let square = [(4.0, 4.0), (16.0, 4.0), (16.0, 16.0), (4.0, 16.0)];
        let s = in_polygon(Model::Classic, &square);
        assert!(s.contains(8, 8) && s.contains(15, 15) && s.contains(4, 8));
        assert!(!s.contains(5, 5), "unused texels aren't selected");
        assert!(!s.contains(16, 9));
        assert!(inside(&square, (10.0, 10.0)));
        assert!(!inside(&square, (17.0, 10.0)));
    }
}
