//! The skin open in the editor: the document, the folder it is saved in,
//! its undo history and when it needs saving.

use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::doc::SkinDoc;
use super::history::History;
use super::layout::Model;
use super::store;

/// Autosave waits this long after the last edit.
pub const AUTOSAVE_DELAY: Duration = Duration::from_secs(1);

/// A skin being edited.
#[derive(Debug)]
pub struct Session {
    pub doc: SkinDoc,
    /// The skin's folder.
    pub dir: PathBuf,
    history: History,
    /// When the last unsaved edit happened (`None`: all saved).
    last_edit: Option<Instant>,
    /// The document as it was when the current brush stroke started.
    stroke: Option<SkinDoc>,
}

impl Session {
    /// A blank skin called "Untitled skin" (or "Untitled skin 2", …) in
    /// `skins`, saved straight away.
    pub fn new_empty(skins: &Path, model: Model) -> io::Result<Session> {
        let dir = unique_dir(skins, UNTITLED)
            .ok_or_else(|| io::Error::other("no free name for a new skin"))?;
        let doc = SkinDoc::new(folder_name(&dir), model);
        store::save(&dir, &doc)?;
        Ok(Session::with(doc, dir))
    }

    /// A new skin in `skins` that starts as a copy of the template in
    /// `template_dir`.
    pub fn from_template(skins: &Path, template_dir: &Path) -> Result<Session, String> {
        let mut doc = store::load(template_dir)?;
        let dir = unique_dir(skins, UNTITLED).ok_or("no free name for a new skin")?;
        doc.name = folder_name(&dir);
        store::save(&dir, &doc).map_err(|e| e.to_string())?;
        Ok(Session::with(doc, dir))
    }

    /// Opens the skin saved in `dir`.
    pub fn open(dir: &Path) -> Result<Session, String> {
        Ok(Session::with(store::load(dir)?, dir.to_path_buf()))
    }

    /// Imports the PNG file `png` as a new skin in `skins` (named after the
    /// file). The PNG itself is left alone.
    pub fn import(skins: &Path, png: &Path) -> Result<Session, String> {
        let bytes = std::fs::read(png).map_err(|e| e.to_string())?;
        let stem = png.file_stem().unwrap_or_default().to_string_lossy();
        // Checked before a folder is made, so a bad file leaves nothing behind.
        let mut doc = store::import_png(&bytes, &stem)?;
        let dir = unique_dir(skins, &stem)
            .or_else(|| unique_dir(skins, "Imported skin"))
            .ok_or("no free name for the skin")?;
        doc.name = folder_name(&dir);
        store::save(&dir, &doc).map_err(|e| e.to_string())?;
        Ok(Session::with(doc, dir))
    }

    /// A session for `doc` saved in `dir`, with nothing to undo.
    fn with(doc: SkinDoc, dir: PathBuf) -> Session {
        Session {
            doc,
            dir,
            history: History::default(),
            last_edit: None,
            stroke: None,
        }
    }

    /// Changes the document with `f` as one undo step. Marks the skin
    /// unsaved, and the Auto-shade out of date when the layers changed.
    pub fn edit(&mut self, now: Instant, f: impl FnOnce(&mut SkinDoc)) {
        let before = self.doc.clone();
        f(&mut self.doc);
        if self.doc == before {
            return;
        }
        // Shading made for the old layers is now out of date (nothing is
        // out of date while there is no shading, e.g. right after Bake).
        if self.doc.layers != before.layers && !self.doc.shade.is_empty() {
            self.doc.shade_stale = true;
        }
        if self.stroke.is_none() {
            self.history.push(before);
        }
        self.last_edit = Some(now);
    }

    /// Starts a brush stroke: every edit until [`Session::end_stroke`] is
    /// one undo step.
    pub fn begin_stroke(&mut self) {
        self.end_stroke();
        self.stroke = Some(self.doc.clone());
    }

    /// Ends the brush stroke started by [`Session::begin_stroke`].
    pub fn end_stroke(&mut self) {
        if let Some(before) = self.stroke.take()
            && before != self.doc
        {
            self.history.push(before);
        }
    }

    /// Undoes the last step.
    pub fn undo(&mut self, now: Instant) -> bool {
        self.end_stroke();
        let done = self.keep_name(|h, d| h.undo(d));
        if done {
            self.last_edit = Some(now);
        }
        done
    }

    /// Redoes the last undone step.
    pub fn redo(&mut self, now: Instant) -> bool {
        self.end_stroke();
        let done = self.keep_name(|h, d| h.redo(d));
        if done {
            self.last_edit = Some(now);
        }
        done
    }

    /// Whether there is something to undo / redo.
    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }
    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    /// Saves into the skin's folder (made again if it was deleted).
    pub fn save(&mut self) -> io::Result<()> {
        store::save(&self.dir, &self.doc)?;
        self.last_edit = None;
        Ok(())
    }

    /// Undo or redo without changing the skin's name: the name follows the
    /// folder (Rename / Save as…), which undo doesn't move back.
    fn keep_name(&mut self, step: impl FnOnce(&mut History, &mut SkinDoc) -> bool) -> bool {
        let name = std::mem::take(&mut self.doc.name);
        let done = step(&mut self.history, &mut self.doc);
        self.doc.name = name;
        done
    }

    /// Autosave: like [`Session::save`], but when saving fails (a removed
    /// USB stick, a locked file) it waits [`AUTOSAVE_DELAY`] before trying
    /// again, instead of retrying every frame.
    pub fn autosave(&mut self, now: Instant) -> io::Result<()> {
        let result = self.save();
        if result.is_err() {
            self.last_edit = Some(now);
        }
        result
    }

    /// Saves a copy called `name` in `skins` and goes on editing the copy.
    pub fn save_as(&mut self, skins: &Path, name: &str) -> Result<(), String> {
        let dir = unique_dir(skins, name).ok_or(BAD_NAME)?;
        let mut doc = self.doc.clone();
        doc.name = folder_name(&dir);
        store::save(&dir, &doc).map_err(|e| e.to_string())?;
        self.doc = doc;
        self.dir = dir;
        self.last_edit = None;
        Ok(())
    }

    /// Renames the skin (and its folder) to `name`.
    pub fn rename(&mut self, skins: &Path, name: &str) -> Result<(), String> {
        if name.trim() == self.doc.name {
            return Ok(());
        }
        let dir = unique_dir(skins, name).ok_or(BAD_NAME)?;
        if self.dir.exists() {
            std::fs::rename(&self.dir, &dir).map_err(|e| e.to_string())?;
        }
        self.dir = dir;
        self.doc.name = folder_name(&self.dir);
        self.save().map_err(|e| e.to_string())
    }

    /// Saves a copy as a template called `name` in `templates`.
    pub fn save_as_template(&self, templates: &Path, name: &str) -> Result<PathBuf, String> {
        let dir = unique_dir(templates, name).ok_or(BAD_NAME)?;
        let mut doc = self.doc.clone();
        doc.name = folder_name(&dir);
        store::save(&dir, &doc).map_err(|e| e.to_string())?;
        Ok(dir)
    }

    /// How long until autosave is due (`Some(ZERO)`: now), or `None` when
    /// everything is saved.
    pub fn autosave_in(&self, now: Instant) -> Option<Duration> {
        self.last_edit
            .map(|t| AUTOSAVE_DELAY.saturating_sub(now.saturating_duration_since(t)))
    }
}

/// A folder for a skin called `wanted` in `parent`: the name made safe for
/// every system (no slashes or other reserved characters), with " 2",
/// " 3", … added if it is taken. `None` if nothing usable is left of it.
pub fn unique_dir(parent: &Path, wanted: &str) -> Option<PathBuf> {
    // Characters Windows refuses in names become '-'.
    let cleaned: String = wanted
        .trim()
        .chars()
        .map(|c| {
            if c.is_control() || r#"<>:"/\|?*"#.contains(c) {
                '-'
            } else {
                c
            }
        })
        .take(80)
        .collect();
    // Windows also refuses names ending in a dot or space.
    let base = cleaned.trim_end_matches(['.', ' ']).trim();
    let stem = base.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.len() == 4
            && stem.as_bytes()[3].is_ascii_digit());
    if base.is_empty() || reserved {
        return None;
    }
    // Names already used, ignoring case (Windows and macOS ignore it too).
    let taken: Vec<String> = std::fs::read_dir(parent)
        .map(|r| {
            r.flatten()
                .map(|e| e.file_name().to_string_lossy().to_lowercase())
                .collect()
        })
        .unwrap_or_default();
    let free = |name: &str| {
        let lower = name.to_lowercase();
        lower != "templates" && !taken.contains(&lower)
    };
    let name = (1..10_000)
        .map(|n| {
            if n == 1 {
                base.to_string()
            } else {
                format!("{base} {n}")
            }
        })
        .find(|n| free(n))?;
    crate::vault::safe_child(parent, &name)
}

/// The name a skin's folder gives it.
fn folder_name(dir: &Path) -> String {
    dir.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// What a new skin is called.
const UNTITLED: &str = "Untitled skin";

/// The message for a name that can't be a folder name.
const BAD_NAME: &str = "That name can't be used for a skin";

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn paint(d: &mut SkinDoc, x: u32, rgba: [u8; 4]) {
        d.layers[0].pixels.put_pixel(x, 8, Rgba(rgba));
    }

    fn session() -> (tempfile::TempDir, Session) {
        let dir = tempfile::tempdir().unwrap();
        let s = Session::new_empty(dir.path(), Model::Classic).unwrap();
        (dir, s)
    }

    #[test]
    fn new_empty_creates_untitled_folders() {
        let dir = tempfile::tempdir().unwrap();
        let a = Session::new_empty(dir.path(), Model::Classic).unwrap();
        let b = Session::new_empty(dir.path(), Model::Slim).unwrap();
        assert_eq!(a.doc.name, "Untitled skin");
        assert_eq!(b.doc.name, "Untitled skin 2");
        assert!(a.dir.join("skin.json").is_file());
        assert!(b.dir.join("skin.json").is_file());
        assert_eq!(Session::open(&b.dir).unwrap().doc.model, Model::Slim);
    }

    #[test]
    fn edit_is_one_undo_step() {
        let (_dir, mut s) = session();
        let now = Instant::now();
        s.edit(now, |d| {
            d.layers.push(crate::skin::doc::PaintLayer::new("Layer 2"));
            paint(d, 8, [9, 9, 9, 255]);
            d.layers[1].pixels.put_pixel(9, 9, Rgba([1, 1, 1, 255]));
            d.shade.light[0] = -20;
        });
        assert!(s.undo(now));
        assert_eq!(s.doc, SkinDoc::new("Untitled skin", Model::Classic));
        assert!(!s.undo(now));
    }

    #[test]
    fn stroke_is_one_undo_step() {
        let (_dir, mut s) = session();
        let now = Instant::now();
        s.begin_stroke();
        for x in 0..10 {
            s.edit(now, |d| paint(d, x, [5, 5, 5, 255]));
        }
        s.end_stroke();
        assert!(s.undo(now));
        assert!(s.doc.layers[0].pixels.pixels().all(|p| p[3] == 0));
        assert!(!s.can_undo());
    }

    #[test]
    fn layer_edit_marks_existing_shade_stale() {
        let (_dir, mut s) = session();
        let now = Instant::now();
        s.edit(now, |d| paint(d, 1, [5, 5, 5, 255]));
        assert!(!s.doc.shade_stale, "no shading yet: nothing out of date");
        s.edit(now, |d| d.shade.light[0] = -10);
        assert!(!s.doc.shade_stale);
        s.edit(now, |d| paint(d, 2, [5, 5, 5, 255]));
        assert!(s.doc.shade_stale);
    }

    #[test]
    fn names_are_safe_and_unique() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path();
        assert_eq!(unique_dir(p, "a/b"), Some(p.join("a-b")));
        assert_eq!(unique_dir(p, " Knight? "), Some(p.join("Knight-")));
        for bad in ["", "   ", ".", "..", "CON", "nul", "templates"] {
            let got = unique_dir(p, bad);
            assert!(
                got.is_none() || got.as_ref().unwrap().file_name().unwrap() != bad,
                "{bad:?} → {got:?}"
            );
        }
        std::fs::create_dir(p.join("Knight")).unwrap();
        assert_eq!(unique_dir(p, "Knight"), Some(p.join("Knight 2")));
        std::fs::create_dir(p.join("Knight 2")).unwrap();
        assert_eq!(unique_dir(p, "knight"), Some(p.join("knight 3")));
    }

    #[test]
    fn save_as_switches_to_copy() {
        let (dir, mut s) = session();
        let old = s.dir.clone();
        s.save_as(dir.path(), "Copy").unwrap();
        assert_eq!(s.dir, dir.path().join("Copy"));
        assert_eq!(s.doc.name, "Copy");
        assert!(old.join("skin.json").is_file());
        assert!(s.dir.join("skin.json").is_file());
    }

    #[test]
    fn rename_moves_folder() {
        let (dir, mut s) = session();
        let old = s.dir.clone();
        s.rename(dir.path(), "Knight").unwrap();
        assert!(!old.exists());
        assert_eq!(s.dir, dir.path().join("Knight"));
        assert_eq!(Session::open(&s.dir).unwrap().doc.name, "Knight");
        // Renaming to its own name keeps it.
        s.rename(dir.path(), "Knight").unwrap();
        assert_eq!(s.dir, dir.path().join("Knight"));
        assert!(s.rename(dir.path(), "..").is_err());
    }

    #[test]
    fn undo_after_rename_keeps_the_new_name() {
        let (dir, mut s) = session();
        let now = Instant::now();
        s.edit(now, |d| paint(d, 1, [5, 5, 5, 255]));
        s.rename(dir.path(), "Knight").unwrap();
        assert!(s.undo(now));
        assert_eq!(s.doc.name, "Knight");
        assert!(s.redo(now));
        assert_eq!(s.doc.name, "Knight");
        s.save().unwrap();
        assert_eq!(Session::open(&s.dir).unwrap().doc.name, "Knight");
    }

    #[test]
    fn failed_autosave_waits_before_trying_again() {
        let (_dir, mut s) = session();
        let t0 = Instant::now();
        s.edit(t0, |d| paint(d, 1, [5, 5, 5, 255]));
        // A file where the folder should be: every save fails.
        std::fs::remove_dir_all(&s.dir).unwrap();
        std::fs::write(&s.dir, b"in the way").unwrap();
        let t1 = t0 + AUTOSAVE_DELAY * 2;
        assert!(s.autosave(t1).is_err());
        assert_eq!(s.autosave_in(t1), Some(AUTOSAVE_DELAY));
    }

    #[test]
    fn save_as_template_appears_in_templates() {
        let (dir, s) = session();
        let templates = dir.path().join("templates");
        let t = s.save_as_template(&templates, "Base").unwrap();
        assert_eq!(t, templates.join("Base"));
        let from = Session::from_template(dir.path(), &t).unwrap();
        assert_eq!(from.doc.name, "Untitled skin 2");
        assert_eq!(from.doc.layers, s.doc.layers);
    }

    #[test]
    fn save_recreates_missing_folder() {
        let (_dir, mut s) = session();
        std::fs::remove_dir_all(&s.dir).unwrap();
        s.save().unwrap();
        assert!(s.dir.join("skin.json").is_file());
    }

    #[test]
    fn autosave_due_one_second_after_edit() {
        let (_dir, mut s) = session();
        let t0 = Instant::now();
        assert_eq!(s.autosave_in(t0), None);
        s.edit(t0, |d| paint(d, 1, [5, 5, 5, 255]));
        assert_eq!(s.autosave_in(t0), Some(AUTOSAVE_DELAY));
        assert_eq!(s.autosave_in(t0 + AUTOSAVE_DELAY * 2), Some(Duration::ZERO));
        s.save().unwrap();
        assert_eq!(s.autosave_in(t0), None);
    }

    #[test]
    fn import_copies_png_into_a_new_folder() {
        let dir = tempfile::tempdir().unwrap();
        let png = dir.path().join("Friend.png");
        image::RgbaImage::new(64, 64).save(&png).unwrap();
        let skins = dir.path().join("skins");
        let s = Session::import(&skins, &png).unwrap();
        assert_eq!(s.dir, skins.join("Friend"));
        assert!(png.is_file());
        let txt = dir.path().join("x.png");
        std::fs::write(&txt, "nope").unwrap();
        assert!(Session::import(&skins, &txt).is_err());
        assert!(!skins.join("x").exists());
    }
}
