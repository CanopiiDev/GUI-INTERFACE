//! Skins on disk, as plain files in the vault:
//!
//! ```text
//! <vault>/skins/<name>/skin.json      name, model, layer settings, shading settings
//! <vault>/skins/<name>/layer-0.png …  one PNG per paint layer (bottom first)
//! <vault>/skins/<name>/shade.png      the Auto-shade result
//! <vault>/skins/<name>/hand.png       the hand shading
//! <vault>/skins/<name>/skin.png       the finished skin, ready for Minecraft
//! <vault>/skins/templates/<name>/…    templates, the same files
//! ```
//!
//! `skin.json` and the layer PNGs are what counts; `skin.png` is written
//! again on every save. `shade.png` / `hand.png` keep lightness in red and
//! hue in green, with 128 meaning "unchanged".

use std::io;
use std::path::{Path, PathBuf};

use image::{Rgba, RgbaImage};
use serde::{Deserialize, Serialize};

use super::doc::{
    HeightOverride, MaterialOverride, PaintLayer, ShadeMap, ShadeSettings, SkinDoc, TEXELS,
};
use super::layout::{Face, Model, Part, SKIN, cuboids, upgrade_legacy};
use crate::vault::{Vault, save_json};

/// The folder holding every skin of `vault`.
pub fn skins_dir(vault: &Vault) -> PathBuf {
    vault.root().join("skins")
}

/// The folder holding the templates of `vault`.
pub fn templates_dir(vault: &Vault) -> PathBuf {
    skins_dir(vault).join("templates")
}

/// Saves `doc` into folder `dir` (made if missing).
pub fn save(dir: &Path, doc: &SkinDoc) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    for (i, layer) in doc.layers.iter().enumerate() {
        write_png(&dir.join(format!("layer-{i}.png")), &layer.pixels)?;
    }
    // Layers that were deleted since the last save.
    for i in doc.layers.len().. {
        let stale = dir.join(format!("layer-{i}.png"));
        if !stale.exists() {
            break;
        }
        std::fs::remove_file(stale)?;
    }
    write_png(
        &dir.join("shade.png"),
        &encode_map(&doc.shade.light, &doc.shade.hue, &doc.shade.sat),
    )?;
    write_png(
        &dir.join("hand.png"),
        &encode_map(&doc.hand, &[0; TEXELS], &[0; TEXELS]),
    )?;
    write_png(&dir.join("skin.png"), &doc.composite())?;
    // Written last: a folder with skin.json has all its pictures.
    save_json(&dir.join(META), &Meta::of(doc))
}

/// The settings file's name.
const META: &str = "skin.json";

/// What `skin.json` holds.
#[derive(Serialize, Deserialize)]
struct Meta {
    name: String,
    model: Model,
    active: usize,
    layers: Vec<LayerMeta>,
    #[serde(default)]
    settings: ShadeSettings,
    #[serde(default)]
    heights: Vec<HeightOverride>,
    #[serde(default)]
    materials: Vec<MaterialOverride>,
    #[serde(default)]
    palette: Vec<[u8; 4]>,
    #[serde(default)]
    shade_stale: bool,
    #[serde(default = "yes")]
    shade_on: bool,
}

/// `true`, for fields that default to on.
fn yes() -> bool {
    true
}

/// One layer's settings (its pixels are in `layer-<n>.png`).
#[derive(Serialize, Deserialize)]
struct LayerMeta {
    name: String,
    visible: bool,
    opacity: f32,
    shaded: bool,
    #[serde(default)]
    locked: bool,
}

impl Meta {
    fn of(doc: &SkinDoc) -> Meta {
        Meta {
            name: doc.name.clone(),
            model: doc.model,
            active: doc.active,
            layers: doc
                .layers
                .iter()
                .map(|l| LayerMeta {
                    name: l.name.clone(),
                    visible: l.visible,
                    opacity: l.opacity,
                    shaded: l.shaded,
                    locked: l.locked,
                })
                .collect(),
            settings: doc.settings.clone(),
            heights: doc.heights.clone(),
            materials: doc.materials.clone(),
            palette: doc.palette.clone(),
            shade_stale: doc.shade_stale,
            shade_on: doc.shade_on,
        }
    }
}

/// Writes `img` as a PNG via a temporary file, so a crash never leaves
/// half a picture.
fn write_png(path: &Path, img: &RgbaImage) -> io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    img.save_with_format(&tmp, image::ImageFormat::Png)
        .map_err(io::Error::other)?;
    std::fs::rename(&tmp, path)
}

/// Shifts as a picture: red = lightness, green = hue, blue = saturation,
/// 128 = unchanged.
fn encode_map(light: &[i8], hue: &[i8], sat: &[i8]) -> RgbaImage {
    RgbaImage::from_fn(SKIN, SKIN, |x, y| {
        let i = (y * SKIN + x) as usize;
        let enc = |v: i8| (v as i16 + 128) as u8;
        Rgba([enc(light[i]), enc(hue[i]), enc(sat[i]), 255])
    })
}

/// The opposite of [`encode_map`]: (light, hue, saturation).
fn decode_map(img: &RgbaImage) -> (Vec<i8>, Vec<i8>, Vec<i8>) {
    let dec = |v: u8| (v as i16 - 128).clamp(-127, 127) as i8;
    let (mut light, mut hue, mut sat) = (Vec::new(), Vec::new(), Vec::new());
    for p in img.pixels() {
        light.push(dec(p[0]));
        hue.push(dec(p[1]));
        sat.push(dec(p[2]));
    }
    (light, hue, sat)
}

/// Reads a 64×64 PNG from `path`.
fn read_png(path: &Path) -> Result<RgbaImage, String> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let img = image::open(path)
        .map_err(|e| format!("{name}: {e}"))?
        .to_rgba8();
    if img.dimensions() != (SKIN, SKIN) {
        return Err(format!("{name} isn't 64×64 pixels"));
    }
    Ok(img)
}

/// Loads the skin in folder `dir`.
pub fn load(dir: &Path) -> Result<SkinDoc, String> {
    let text = std::fs::read_to_string(dir.join(META)).map_err(|e| format!("{META}: {e}"))?;
    let meta: Meta = serde_json::from_str(&text).map_err(|e| format!("{META}: {e}"))?;
    if meta.layers.is_empty() {
        return Err(format!("{META} lists no layers"));
    }
    let layers = meta
        .layers
        .into_iter()
        .enumerate()
        .map(|(i, l)| {
            Ok(PaintLayer {
                name: l.name,
                visible: l.visible,
                opacity: l.opacity.clamp(0.0, 1.0),
                shaded: l.shaded,
                locked: l.locked,
                pixels: read_png(&dir.join(format!("layer-{i}.png")))?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    // The shading pictures are optional: missing means "no shading".
    let map = |file: &str| {
        let path = dir.join(file);
        path.exists()
            .then(|| read_png(&path).map(|img| decode_map(&img)))
            .transpose()
            .map(|m| m.unwrap_or_else(|| (vec![0; TEXELS], vec![0; TEXELS], vec![0; TEXELS])))
    };
    let (light, hue, sat) = map("shade.png")?;
    let (hand, _, _) = map("hand.png")?;
    Ok(SkinDoc {
        name: meta.name,
        model: meta.model,
        active: meta.active.min(layers.len() - 1),
        layers,
        shade: ShadeMap { light, hue, sat },
        hand,
        settings: meta.settings,
        heights: meta.heights,
        materials: meta.materials,
        palette: meta.palette,
        shade_stale: meta.shade_stale,
        shade_on: meta.shade_on,
    })
}

/// A new skin document from the PNG file bytes `bytes` (a 64×64 skin, or
/// an old 64×32 one), named `name`, with the picture as its one layer.
pub fn import_png(bytes: &[u8], name: &str) -> Result<SkinDoc, String> {
    const NOT_A_SKIN: &str = "This isn't a Minecraft skin: it must be a 64×64 (or old 64×32) PNG";
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .map_err(|_| NOT_A_SKIN.to_string())?
        .to_rgba8();
    let model = match img.dimensions() {
        (64, 64) => guess_model(&img),
        (64, 32) => Model::Classic,
        _ => return Err(NOT_A_SKIN.to_string()),
    };
    let mut doc = SkinDoc::new(name, model);
    doc.layers[0].name = "Imported".into();
    doc.layers[0].pixels = upgrade_legacy(&img);
    Ok(doc)
}

/// Slim or Classic? A painted right arm whose two outer back columns
/// (x 54–55) are empty is Slim; anything else is Classic.
fn guess_model(img: &RgbaImage) -> Model {
    let empty = |x, y| img.get_pixel(x, y)[3] == 0;
    let spare_empty = (20..32).all(|y| empty(54, y) && empty(55, y));
    let arm_painted = (20..32).any(|y| (40..54).any(|x| !empty(x, y)));
    if spare_empty && arm_painted {
        Model::Slim
    } else {
        Model::Classic
    }
}

/// Writes the finished skin of `doc` to `path` as a PNG with `model`'s
/// arms (converted when that isn't the skin's own model).
pub fn export_png(doc: &SkinDoc, path: &Path, model: Model) -> io::Result<()> {
    convert_model(&doc.composite(), doc.model, model)
        .save_with_format(path, image::ImageFormat::Png)
        .map_err(io::Error::other)
}

/// `img` painted for `from`'s arms, redrawn for `to`'s.
///
/// Only the arms differ: their front, back, top and bottom are 4 texels
/// wide on Classic and 3 on Slim, which also shifts where the faces sit.
/// Each arm face is redrawn column by column: to Slim the third column
/// is left out, to Classic the second is drawn twice, so the outer
/// columns (where the edge detail is) always survive.
pub fn convert_model(img: &RgbaImage, from: Model, to: Model) -> RgbaImage {
    if from == to {
        return img.clone();
    }
    let (src, dst) = (cuboids(from), cuboids(to));
    let is_arm = |p: Part| matches!(p, Part::RightArm | Part::LeftArm);
    let mut out = img.clone();
    // Clear the old arms first, so Slim's two spare columns end up empty.
    for c in src.iter().filter(|c| is_arm(c.part)) {
        for face in Face::ALL {
            let r = c.face_rect(face);
            for y in r.y..r.y + r.h {
                for x in r.x..r.x + r.w {
                    out.put_pixel(x, y, Rgba([0, 0, 0, 0]));
                }
            }
        }
    }
    // The boxes are in the same order for both models.
    for (s, d) in src.iter().zip(&dst).filter(|(s, _)| is_arm(s.part)) {
        for face in Face::ALL {
            let (sr, dr) = (s.face_rect(face), d.face_rect(face));
            for v in 0..dr.h {
                for u in 0..dr.w {
                    let su = source_column(u, dr.w, sr.w);
                    out.put_pixel(dr.x + u, dr.y + v, *img.get_pixel(sr.x + su, sr.y + v));
                }
            }
        }
    }
    out
}

/// Which of `from` columns column `u` of a face `to` wide is drawn from.
fn source_column(u: u32, to: u32, from: u32) -> u32 {
    match (from, to) {
        // 4 → 3: columns 0, 1, 3.
        (4, 3) => [0, 1, 3][u as usize],
        // 3 → 4: columns 0, 1, 1, 2.
        (3, 4) => [0, 1, 1, 2][u as usize],
        _ => u.min(from - 1),
    }
}

/// Something in a skins folder.
#[derive(Clone, Debug, PartialEq)]
pub struct SkinEntry {
    pub name: String,
    /// A Pecchi skin folder (with `skin.json`).
    pub dir: Option<PathBuf>,
    /// A plain PNG dropped into the folder, not yet imported.
    pub loose_png: Option<PathBuf>,
}

/// The finished picture and the arm width of a listed skin, for a
/// thumbnail: a skin folder's `skin.png` and `skin.json` (not its layers),
/// or a loose PNG read as an import would read it.
pub fn preview(entry: &SkinEntry) -> Result<(RgbaImage, Model), String> {
    if let Some(dir) = &entry.dir {
        let text = std::fs::read_to_string(dir.join(META)).map_err(|e| format!("{META}: {e}"))?;
        let meta: Meta = serde_json::from_str(&text).map_err(|e| format!("{META}: {e}"))?;
        return Ok((read_png(&dir.join("skin.png"))?, meta.model));
    }
    let png = entry.loose_png.as_ref().ok_or("nothing to show")?;
    let bytes = std::fs::read(png).map_err(|e| e.to_string())?;
    let doc = import_png(&bytes, &entry.name)?;
    Ok((doc.composite(), doc.model))
}

/// The skin folders and loose PNGs in `parent`, by name (the `templates`
/// folder is not a skin).
pub fn list(parent: &Path) -> Vec<SkinEntry> {
    let Ok(read) = std::fs::read_dir(parent) else {
        return Vec::new();
    };
    let mut entries: Vec<SkinEntry> = read
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            if path.is_dir() {
                (name != "templates" && path.join(META).is_file()).then_some(SkinEntry {
                    name,
                    dir: Some(path),
                    loose_png: None,
                })
            } else {
                let is_png = path
                    .extension()
                    .is_some_and(|x| x.eq_ignore_ascii_case("png"));
                is_png.then(|| SkinEntry {
                    name: path
                        .file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                    dir: None,
                    loose_png: Some(path),
                })
            }
        })
        .collect();
    entries.sort_by_key(|e| e.name.to_lowercase());
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> SkinDoc {
        let mut d = SkinDoc::new("Knight", Model::Slim);
        let mut top = PaintLayer::new("Armour");
        top.opacity = 0.75;
        top.shaded = false;
        top.visible = false;
        top.locked = true;
        top.pixels.put_pixel(20, 20, Rgba([10, 20, 30, 255]));
        d.layers[0]
            .pixels
            .put_pixel(8, 8, Rgba([200, 150, 100, 255]));
        d.layers.push(top);
        d.active = 1;
        d.shade.light[8 * 64 + 8] = -40;
        d.shade.hue[8 * 64 + 8] = 25;
        d.shade.sat[8 * 64 + 8] = -9;
        d.hand[8 * 64 + 8] = 12;
        d.materials.push(crate::skin::doc::MaterialOverride {
            layer: 0,
            color: [200, 150, 100],
            material: crate::skin::doc::Material::Leather,
        });
        d.settings.strength = 0.9;
        d.heights.push(HeightOverride {
            layer: 1,
            color: [10, 20, 30],
            height: 2,
        });
        d.palette.push([1, 2, 3, 255]);
        d.shade_stale = true;
        d
    }

    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut img = RgbaImage::new(w, h);
        img.put_pixel(8, 8, Rgba([1, 2, 3, 255]));
        let mut out = io::Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    #[test]
    fn save_load_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let d = sample();
        save(dir.path(), &d).unwrap();
        assert_eq!(load(dir.path()).unwrap(), d);
        let png = image::open(dir.path().join("skin.png")).unwrap().to_rgba8();
        assert_eq!(png, d.composite());
    }

    #[test]
    fn old_settings_load_with_defaults() {
        // A skin saved before presets, materials and the saturation map.
        let dir = tempfile::tempdir().unwrap();
        let d = sample();
        save(dir.path(), &d).unwrap();
        let old = r#"{"name":"Old","model":"Classic","active":0,
            "layers":[{"name":"Layer 1","visible":true,"opacity":1.0,"shaded":true}],
            "settings":{"sun":[0.0,1.0,0.0],"strength":0.4,"texture":0.1,"color_shift":0.3}}"#;
        std::fs::write(dir.path().join(META), old).unwrap();
        // The old shade picture had 128 (unchanged) in blue.
        let mut map = image::open(dir.path().join("shade.png"))
            .unwrap()
            .to_rgba8();
        for p in map.pixels_mut() {
            p[2] = 128;
        }
        map.save(dir.path().join("shade.png")).unwrap();
        let back = load(dir.path()).unwrap();
        assert_eq!(back.settings.strength, 0.4);
        assert_eq!(back.settings.ao, ShadeSettings::default().ao);
        assert!(back.materials.is_empty());
        assert!(back.shade_on, "shading shows by default");
        assert!(back.shade.sat.iter().all(|&v| v == 0));
        assert_eq!(back.shade.light, d.shade.light);
    }

    #[test]
    fn save_removes_stale_layer_files() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = sample();
        d.layers.push(PaintLayer::new("third"));
        save(dir.path(), &d).unwrap();
        assert!(dir.path().join("layer-2.png").is_file());
        d.layers.truncate(1);
        d.active = 0;
        d.heights.clear();
        save(dir.path(), &d).unwrap();
        assert!(dir.path().join("layer-0.png").is_file());
        assert!(!dir.path().join("layer-1.png").exists());
        assert!(!dir.path().join("layer-2.png").exists());
        assert_eq!(load(dir.path()).unwrap().layers.len(), 1);
    }

    #[test]
    fn import_rejects_wrong_size_and_garbage() {
        for bad in [png(32, 32), Vec::new(), b"hello".to_vec()] {
            let err = import_png(&bad, "x").unwrap_err();
            assert!(err.contains("64×64"), "{err}");
        }
        let ok = import_png(&png(64, 64), "Mine").unwrap();
        assert_eq!(ok.name, "Mine");
        assert_eq!(ok.layers.len(), 1);
        assert_eq!(ok.layers[0].pixels.get_pixel(8, 8), &Rgba([1, 2, 3, 255]));
    }

    #[test]
    fn import_64x32_upgrades() {
        let d = import_png(&png(64, 32), "old").unwrap();
        assert_eq!(d.layers[0].pixels.dimensions(), (64, 64));
        assert_eq!(d.model, Model::Classic);
    }

    #[test]
    fn import_guesses_slim_arms() {
        // Classic arms fill column 54; slim ones leave it empty.
        let mut classic = RgbaImage::new(64, 64);
        for y in 16..32 {
            for x in 40..56 {
                classic.put_pixel(x, y, Rgba([9, 9, 9, 255]));
            }
        }
        let mut slim = classic.clone();
        for y in 20..32 {
            slim.put_pixel(54, y, Rgba([0, 0, 0, 0]));
            slim.put_pixel(55, y, Rgba([0, 0, 0, 0]));
        }
        let enc = |img: &RgbaImage| {
            let mut out = io::Cursor::new(Vec::new());
            img.write_to(&mut out, image::ImageFormat::Png).unwrap();
            out.into_inner()
        };
        assert_eq!(
            import_png(&enc(&classic), "c").unwrap().model,
            Model::Classic
        );
        assert_eq!(import_png(&enc(&slim), "s").unwrap().model, Model::Slim);
    }

    #[test]
    fn load_reports_broken_json() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("skin.json"), "{ not json").unwrap();
        let err = load(dir.path()).unwrap_err();
        assert!(err.contains("skin.json"), "{err}");
        let empty = tempfile::tempdir().unwrap();
        assert!(load(empty.path()).unwrap_err().contains("skin.json"));
    }

    #[test]
    fn export_writes_the_finished_skin() {
        let dir = tempfile::tempdir().unwrap();
        let d = sample();
        let path = dir.path().join("out.png");
        export_png(&d, &path, d.model).unwrap();
        let png = image::open(&path).unwrap().to_rgba8();
        assert_eq!(png, d.composite());
    }

    /// A Classic skin with every arm texel a colour of its own.
    fn painted_arms() -> RgbaImage {
        let mut img = RgbaImage::new(SKIN, SKIN);
        for c in cuboids(Model::Classic) {
            if matches!(c.part, Part::RightArm | Part::LeftArm) {
                for face in Face::ALL {
                    let r = c.face_rect(face);
                    for y in r.y..r.y + r.h {
                        for x in r.x..r.x + r.w {
                            img.put_pixel(x, y, Rgba([x as u8, y as u8, 200, 255]));
                        }
                    }
                }
            }
        }
        // Something that isn't an arm stays as it is.
        img.put_pixel(9, 9, Rgba([1, 2, 3, 255]));
        img
    }

    #[test]
    fn classic_to_slim_to_classic_keeps_the_outer_columns() {
        let classic = painted_arms();
        let slim = convert_model(&classic, Model::Classic, Model::Slim);
        assert_eq!(guess_model(&slim), Model::Slim, "spare columns empty");
        assert_eq!(slim.get_pixel(9, 9).0, [1, 2, 3, 255]);
        let back = convert_model(&slim, Model::Slim, Model::Classic);
        for c in cuboids(Model::Classic) {
            if !matches!(c.part, Part::RightArm | Part::LeftArm) {
                continue;
            }
            for face in Face::ALL {
                let r = c.face_rect(face);
                // The outer columns of every face, and all of the
                // 4-wide side faces, come back unchanged.
                let cols: Vec<u32> = if r.w == 4 && matches!(face, Face::Right | Face::Left) {
                    (0..4).collect()
                } else {
                    vec![0, r.w - 1]
                };
                for y in r.y..r.y + r.h {
                    for &u in &cols {
                        let x = r.x + u;
                        assert_eq!(
                            back.get_pixel(x, y),
                            classic.get_pixel(x, y),
                            "{:?} {face:?} at ({x},{y})",
                            c.part
                        );
                    }
                }
            }
        }
        assert_eq!(
            convert_model(&classic, Model::Classic, Model::Classic),
            classic
        );
    }

    #[test]
    fn export_is_64x64_rgba_with_alpha() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = sample();
        d.layers[0].pixels = painted_arms();
        d.model = Model::Classic;
        let path = dir.path().join("slim.png");
        export_png(&d, &path, Model::Slim).unwrap();
        let png = image::open(&path).unwrap();
        assert_eq!(png.color(), image::ColorType::Rgba8);
        let png = png.to_rgba8();
        assert_eq!(png.dimensions(), (64, 64));
        assert_eq!(png.get_pixel(0, 0)[3], 0, "unused areas stay transparent");
        assert_eq!(guess_model(&png), Model::Slim, "written with Slim arms");
        assert_eq!(
            png,
            convert_model(&d.composite(), Model::Classic, Model::Slim)
        );
    }

    #[test]
    fn preview_reads_saved_skin_and_loose_png() {
        let dir = tempfile::tempdir().unwrap();
        let skin = dir.path().join("Knight");
        let doc = sample();
        std::fs::create_dir_all(&skin).unwrap();
        save(&skin, &doc).unwrap();
        let entry = SkinEntry {
            name: "Knight".into(),
            dir: Some(skin.clone()),
            loose_png: None,
        };
        let (img, model) = preview(&entry).unwrap();
        assert_eq!(model, Model::Slim);
        assert_eq!(img, doc.composite());
        let png = dir.path().join("loose.png");
        export_png(&doc, &png, doc.model).unwrap();
        let loose = SkinEntry {
            name: "loose".into(),
            dir: None,
            loose_png: Some(png),
        };
        assert_eq!(preview(&loose).unwrap().0, doc.composite());
        let broken = SkinEntry {
            name: "x".into(),
            dir: Some(dir.path().join("missing")),
            loose_png: None,
        };
        assert!(preview(&broken).is_err());
    }

    #[test]
    fn list_finds_folders_and_loose_pngs() {
        let dir = tempfile::tempdir().unwrap();
        save(
            &dir.path().join("Zed"),
            &SkinDoc::new("Zed", Model::Classic),
        )
        .unwrap();
        save(
            &dir.path().join("alpha"),
            &SkinDoc::new("alpha", Model::Classic),
        )
        .unwrap();
        save(
            &dir.path().join("templates").join("t"),
            &SkinDoc::new("t", Model::Classic),
        )
        .unwrap();
        std::fs::create_dir(dir.path().join("not a skin")).unwrap();
        std::fs::write(dir.path().join("Friend.png"), png(64, 64)).unwrap();
        std::fs::write(dir.path().join("notes.txt"), "x").unwrap();
        let names: Vec<_> = list(dir.path()).into_iter().map(|e| e.name).collect();
        assert_eq!(names, vec!["alpha", "Friend", "Zed"]);
        let entries = list(dir.path());
        assert!(entries[1].loose_png.is_some() && entries[1].dir.is_none());
        assert!(entries[0].dir.is_some());
        assert!(list(&dir.path().join("missing")).is_empty());
    }
}
