//! Colour palettes for the skin editor.
//!
//! Each palette is a small JSON file in `<vault>/skins/.palettes/`:
//!
//! ```json
//! { "name": "Leather", "colors": ["#5a3a22", "#7b5233"] }
//! ```
//!
//! Plain files, so a palette can be copied between vaults or edited by hand.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};

use image::RgbaImage;
use serde::{Deserialize, Serialize};

use crate::vault::{safe_child, save_json};

/// The most colours a palette made from a skin gets.
pub const MAX_FROM_SKIN: usize = 32;

/// A named list of colours.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Palette {
    pub name: String,
    pub colors: Vec<[u8; 3]>,
}

/// How a palette is written to disk: colours as `#rrggbb`.
#[derive(Serialize, Deserialize)]
struct File {
    name: String,
    #[serde(default)]
    colors: Vec<String>,
}

impl Palette {
    /// Adds `color` unless the palette has it already.
    pub fn add(&mut self, color: [u8; 3]) {
        if !self.colors.contains(&color) {
            self.colors.push(color);
        }
    }

    /// Removes the colour at `i`, if there is one.
    pub fn remove(&mut self, i: usize) {
        if i < self.colors.len() {
            self.colors.remove(i);
        }
    }
}

/// The palette folder inside the skins folder.
pub fn dir(skins: &Path) -> PathBuf {
    skins.join(".palettes")
}

/// The file of palette `name` in `dir`, or `None` for a name that isn't a
/// plain file name.
fn path(dir: &Path, name: &str) -> Option<PathBuf> {
    let name = name.trim();
    if name.is_empty() || name.starts_with('.') {
        return None;
    }
    safe_child(dir, &format!("{name}.json"))
}

/// Saves `palette` into `dir` (made if missing), replacing a palette of
/// the same name.
pub fn save(dir: &Path, palette: &Palette) -> io::Result<()> {
    let path = path(dir, &palette.name)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Not a valid palette name"))?;
    std::fs::create_dir_all(dir)?;
    let file = File {
        name: palette.name.trim().to_string(),
        colors: palette.colors.iter().map(|&c| hex(c)).collect(),
    };
    save_json(&path, &file)
}

/// Every readable palette in `dir`, by name. Broken files are skipped.
pub fn list(dir: &Path) -> Vec<Palette> {
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<Palette> = read
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| std::fs::read_to_string(e.path()).ok())
        .filter_map(|text| serde_json::from_str::<File>(&text).ok())
        .map(|f| Palette {
            name: f.name,
            colors: f.colors.iter().filter_map(|c| parse_hex(c)).collect(),
        })
        .collect();
    out.sort_by_key(|p| p.name.to_lowercase());
    out
}

/// Deletes palette `name` from `dir`. A missing palette is not an error.
pub fn delete(dir: &Path, name: &str) -> io::Result<()> {
    let Some(path) = path(dir, name) else {
        return Ok(());
    };
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// A palette of the colours of `img`, most used first, at most
/// [`MAX_FROM_SKIN`]. Transparent pixels are left out.
pub fn from_image(name: &str, img: &RgbaImage) -> Palette {
    let mut count: HashMap<[u8; 3], usize> = HashMap::new();
    for p in img.pixels() {
        if p[3] > 0 {
            *count.entry([p[0], p[1], p[2]]).or_default() += 1;
        }
    }
    let mut colors: Vec<([u8; 3], usize)> = count.into_iter().collect();
    // Most used first; ties by colour so the order is always the same.
    colors.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    Palette {
        name: name.to_string(),
        colors: colors
            .into_iter()
            .take(MAX_FROM_SKIN)
            .map(|(c, _)| c)
            .collect(),
    }
}

/// "#RRGGBB" for `rgb`.
pub fn hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// Reads "#rrggbb" or "rrggbb".
pub fn parse_hex(text: &str) -> Option<[u8; 3]> {
    let t = text.trim().trim_start_matches('#');
    if t.len() != 6 || !t.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&t[i..i + 2], 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn palette_save_load_delete() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = dir(tmp.path());
        let mut p = Palette {
            name: "Leather".into(),
            ..Palette::default()
        };
        p.add([90, 58, 34]);
        p.add([123, 82, 51]);
        p.add([90, 58, 34]);
        assert_eq!(p.colors.len(), 2, "no duplicates");
        save(&dir, &p).unwrap();
        let other = Palette {
            name: "aaa".into(),
            colors: vec![[1, 2, 3]],
        };
        save(&dir, &other).unwrap();
        assert_eq!(list(&dir), vec![other.clone(), p.clone()], "by name");

        // Saving again under the same name replaces it.
        p.remove(0);
        save(&dir, &p).unwrap();
        assert_eq!(list(&dir)[1].colors, vec![[123, 82, 51]]);

        delete(&dir, "Leather").unwrap();
        assert_eq!(list(&dir), vec![other]);
        delete(&dir, "Leather").unwrap();
    }

    #[test]
    fn names_that_leave_the_folder_are_refused() {
        let tmp = tempfile::tempdir().unwrap();
        let bad = Palette {
            name: "../x".into(),
            ..Palette::default()
        };
        assert!(save(&dir(tmp.path()), &bad).is_err());
        assert!(save(&dir(tmp.path()), &Palette::default()).is_err());
    }

    #[test]
    fn broken_files_are_skipped() {
        let tmp = tempfile::tempdir().unwrap();
        let d = dir(tmp.path());
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("bad.json"), "{ not json").unwrap();
        std::fs::write(
            d.join("ok.json"),
            r##"{"name":"ok","colors":["#ff0000","nope"]}"##,
        )
        .unwrap();
        let l = list(&d);
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].colors, vec![[255, 0, 0]]);
    }

    #[test]
    fn palette_from_skin_is_most_used_first() {
        let mut img = RgbaImage::new(64, 64);
        for x in 0..10 {
            img.put_pixel(x, 0, Rgba([1, 1, 1, 255]));
        }
        img.put_pixel(0, 1, Rgba([2, 2, 2, 255]));
        let p = from_image("x", &img);
        assert_eq!(p.colors, vec![[1, 1, 1], [2, 2, 2]], "transparent left out");
    }

    #[test]
    fn hex_round_trips() {
        assert_eq!(parse_hex(&hex([1, 171, 255])), Some([1, 171, 255]));
        assert_eq!(parse_hex("abc"), None);
    }
}
