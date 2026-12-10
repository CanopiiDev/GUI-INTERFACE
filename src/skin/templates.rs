//! The templates Pecchi ships with: plain bases to start a skin from
//! (no Mojang skins). They are written to the vault's `skins/templates/`
//! the first time the templates are listed, so they are ordinary template
//! folders from then on.

use std::io;
use std::path::Path;

use image::Rgba;

use super::doc::{PaintLayer, SkinDoc};
use super::layout::{Face, Model, Part, cuboids};
use super::store;

/// Skin tone, shirt and trousers of the bases.
const SKIN_TONE: [u8; 4] = [222, 172, 132, 255];
const SHIRT: [u8; 4] = [76, 142, 160, 255];
const TROUSERS: [u8; 4] = [58, 66, 112, 255];
const EYE_WHITE: [u8; 4] = [245, 245, 245, 255];
const EYE: [u8; 4] = [48, 64, 120, 255];

/// "Base – Classic" and "Base – Slim": one flat colour per body part and
/// a skin-tone head with simple eyes, on one layer.
pub fn builtin() -> Vec<SkinDoc> {
    [
        (Model::Classic, "Base – Classic"),
        (Model::Slim, "Base – Slim"),
    ]
    .into_iter()
    .map(|(model, name)| {
        let mut doc = SkinDoc::new(name, model);
        let mut layer = PaintLayer::new("Base");
        for c in cuboids(model).into_iter().filter(|c| !c.overlay) {
            let color = match c.part {
                Part::Head | Part::RightArm | Part::LeftArm => SKIN_TONE,
                Part::Body => SHIRT,
                Part::RightLeg | Part::LeftLeg => TROUSERS,
            };
            for face in Face::ALL {
                let r = c.face_rect(face);
                for y in r.y..r.y + r.h {
                    for x in r.x..r.x + r.w {
                        layer.pixels.put_pixel(x, y, Rgba(color));
                    }
                }
            }
        }
        // Eyes on the face (the head's front is x 8..16, y 8..16).
        for (x, color) in [(9, EYE_WHITE), (10, EYE), (13, EYE), (14, EYE_WHITE)] {
            layer.pixels.put_pixel(x, 12, Rgba(color));
        }
        doc.layers = vec![layer];
        doc.palette = vec![SKIN_TONE, SHIRT, TROUSERS, EYE_WHITE, EYE];
        doc
    })
    .collect()
}

/// Writes each built-in template that `templates` doesn't have yet;
/// returns how many were written.
pub fn ensure_builtin(templates: &Path) -> io::Result<usize> {
    let mut written = 0;
    for doc in builtin() {
        let dir = templates.join(&doc.name);
        if !dir.join("skin.json").is_file() {
            std::fs::create_dir_all(&dir)?;
            store::save(&dir, &doc)?;
            written += 1;
        }
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skin::layout::{Model, SKIN, texel_at};

    #[test]
    fn builtin_templates_are_valid() {
        let all = builtin();
        let models: Vec<_> = all.iter().map(|d| d.model).collect();
        assert!(models.contains(&Model::Classic) && models.contains(&Model::Slim));
        for d in &all {
            let img = d.composite();
            assert_eq!((img.width(), img.height()), (SKIN, SKIN));
            // Every base texel of the model is painted, nothing outside it.
            for (x, y, p) in img.enumerate_pixels() {
                match texel_at(d.model, x, y) {
                    Some(t) if !crate::skin::layout::cuboids(d.model)[t.cuboid].overlay => {
                        assert_eq!(p[3], 255, "{} base texel {x},{y}", d.name)
                    }
                    _ => assert_eq!(p[3], 0, "{} texel {x},{y} stays empty", d.name),
                }
            }
            let lower = d.name.to_lowercase();
            for mojang in [
                "steve", "alex", "noor", "sunny", "ari", "zuri", "makena", "kai", "efe",
            ] {
                assert!(!lower.split_whitespace().any(|w| w == mojang), "{}", d.name);
            }
        }
        assert_eq!(all[0].name, "Base – Classic");
        assert_eq!(all[1].name, "Base – Slim");
    }

    #[test]
    fn builtins_written_once() {
        let dir = tempfile::tempdir().unwrap();
        let t = dir.path().join("templates");
        assert_eq!(ensure_builtin(&t).unwrap(), 2);
        assert_eq!(crate::skin::store::list(&t).len(), 2);
        assert_eq!(ensure_builtin(&t).unwrap(), 0, "not written again");
    }
}
