//! Reading and writing theme folders under `<vault>/.pecchi/themes/`.

use crate::settings::ThemeMode;
use crate::theme::Theme;
use crate::vault::{LoadOutcome, load_json, safe_child, save_json};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// File name of the theme description inside each theme folder.
const THEME_FILE: &str = "theme.json";

/// Whether `id` is one of the built-in themes (`dark`, `light`), which
/// "Reset to default" applies to.
pub fn is_builtin(id: &str) -> bool {
    matches!(id, "dark" | "light")
}

/// One row of the theme picker.
#[derive(Clone, Debug, PartialEq)]
pub struct ThemeEntry {
    /// Folder name, used as the id in settings.
    pub id: String,
    /// Display name from `theme.json`.
    pub name: String,
}

/// Access to the theme folders of one vault.
#[derive(Clone, Debug)]
pub struct ThemeStore {
    dir: PathBuf,
}

impl ThemeStore {
    /// A store over `themes_dir` (normally `Vault::themes_dir()`).
    pub fn new(themes_dir: PathBuf) -> Self {
        Self { dir: themes_dir }
    }

    /// The folder of theme `id`.
    pub fn folder(&self, id: &str) -> PathBuf {
        self.dir.join(id)
    }

    /// The folder of theme `id`, or an error when `id` is not a plain folder
    /// name (ids come from `settings.json`, which can be edited by hand).
    fn checked_folder(&self, id: &str) -> io::Result<PathBuf> {
        safe_child(&self.dir, id).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("\"{id}\" is not a valid theme folder name"),
            )
        })
    }

    /// The `themes/` folder itself (for "Open themes folder").
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Writes the built-in `dark` and `light` themes if their `theme.json` is
    /// missing, or still holds the first version's defaults untouched (so
    /// existing vaults get the new look). A built-in the user changed in any
    /// way is never overwritten.
    pub fn ensure_builtins(&self) -> io::Result<()> {
        let builtins = [
            ("dark", Theme::dark(), Theme::v1_dark()),
            ("light", Theme::light(), Theme::v1_light()),
        ];
        for (id, theme, v1) in builtins {
            let outdated = match self.load(id) {
                LoadOutcome::Missing(_) => true,
                LoadOutcome::Loaded(stored) => stored == v1,
                LoadOutcome::Broken { .. } => false, // leave broken files alone
            };
            if outdated {
                self.save(id, &theme)?;
            }
        }
        Ok(())
    }

    /// All themes with a readable `theme.json`, sorted by name.
    /// Broken or empty folders are skipped.
    pub fn list(&self) -> Vec<ThemeEntry> {
        let Ok(read) = fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        let mut entries: Vec<ThemeEntry> = read
            .flatten()
            .filter(|e| e.path().is_dir())
            .filter_map(|e| {
                let id = e.file_name().to_string_lossy().into_owned();
                match self.load(&id) {
                    LoadOutcome::Loaded(theme) => Some(ThemeEntry {
                        id,
                        name: theme.name,
                    }),
                    _ => None,
                }
            })
            .collect();
        entries.sort_by_key(|e| e.name.to_lowercase());
        entries
    }

    /// Loads theme `id` (values clamped to safe ranges).
    pub fn load(&self, id: &str) -> LoadOutcome<Theme> {
        let folder = match self.checked_folder(id) {
            Ok(folder) => folder,
            Err(e) => {
                return LoadOutcome::Broken {
                    value: Theme::dark(),
                    error: e.to_string(),
                };
            }
        };
        match load_json::<Theme>(&folder.join(THEME_FILE)) {
            LoadOutcome::Loaded(t) => LoadOutcome::Loaded(t.clamped()),
            other => other,
        }
    }

    /// Saves theme `id`, creating its folder if needed.
    pub fn save(&self, id: &str, theme: &Theme) -> io::Result<()> {
        let folder = self.checked_folder(id)?;
        fs::create_dir_all(&folder)?;
        save_json(&folder.join(THEME_FILE), theme)
    }

    /// Loads the theme to use for `id`. If it is missing or broken, falls back
    /// to the built-in theme for `mode`; the third value then explains why
    /// (for a notice).
    pub fn resolve(&self, id: &str, mode: ThemeMode) -> (String, Theme, Option<String>) {
        let problem = match self.load(id) {
            LoadOutcome::Loaded(theme) => return (id.to_string(), theme, None),
            LoadOutcome::Missing(_) => format!("Theme \"{id}\" was not found"),
            LoadOutcome::Broken { error, .. } => {
                format!("Theme \"{id}\" could not be read ({error})")
            }
        };
        let (builtin_id, builtin) = match mode {
            ThemeMode::Dark => ("dark", Theme::dark()),
            ThemeMode::Light => ("light", Theme::light()),
        };
        // Prefer the user's (possibly edited) copy of the built-in.
        let theme = match self.load(builtin_id) {
            LoadOutcome::Loaded(t) => t,
            _ => builtin,
        };
        (
            builtin_id.to_string(),
            theme,
            Some(format!("{problem}; using \"{builtin_id}\" instead.")),
        )
    }

    /// Turns a display name into a folder-safe id that is not taken yet:
    /// lower-case letters and digits, other characters become `-`;
    /// `-2`, `-3`, … are appended on clashes. An empty result becomes `theme`.
    pub fn unique_id(&self, name: &str) -> String {
        let mut slug = String::new();
        for c in name.trim().to_lowercase().chars() {
            if c.is_ascii_alphanumeric() {
                slug.push(c);
            } else if !slug.ends_with('-') && !slug.is_empty() {
                slug.push('-');
            }
        }
        let slug = slug.trim_end_matches('-');
        let base = if slug.is_empty() { "theme" } else { slug };
        let mut id = base.to_string();
        let mut n = 2;
        while self.folder(&id).exists() {
            id = format!("{base}-{n}");
            n += 1;
        }
        id
    }

    /// Copies `src` into theme `id`'s folder as `<stem>.<ext>` (extension
    /// lower-cased) and returns that file name, for storing in `theme.json`.
    /// `previous` is the file it replaces, which is removed if its name
    /// differs.
    pub fn import_file(
        &self,
        id: &str,
        src: &Path,
        stem: &str,
        previous: Option<&str>,
    ) -> io::Result<String> {
        let ext = src
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let name = if ext.is_empty() {
            stem.to_string()
        } else {
            format!("{stem}.{ext}")
        };
        let folder = self.checked_folder(id)?;
        fs::create_dir_all(&folder)?;
        fs::copy(src, folder.join(&name))?;
        // The file picked before (e.g. background.png when a .jpg replaces
        // it) is no longer used.
        if let Some(old) = previous
            .filter(|old| *old != name)
            .and_then(|old| safe_child(&folder, old))
        {
            let _ = fs::remove_file(old);
        }
        Ok(name)
    }

    /// Copies every file of theme `from` into a new folder `to`
    /// (for "Duplicate" and "Save as new theme").
    pub fn copy_theme(&self, from: &str, to: &str) -> io::Result<()> {
        let (from, to) = (self.checked_folder(from)?, self.checked_folder(to)?);
        fs::create_dir_all(&to)?;
        for entry in fs::read_dir(from)?.flatten() {
            if entry.path().is_file() {
                fs::copy(entry.path(), to.join(entry.file_name()))?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::ThemeMode;
    use crate::theme::Theme;
    use std::fs;

    fn store() -> (tempfile::TempDir, ThemeStore) {
        let dir = tempfile::tempdir().unwrap();
        let store = ThemeStore::new(dir.path().to_path_buf());
        (dir, store)
    }

    #[test]
    fn ensure_builtins_writes_once() {
        let (_d, s) = store();
        s.ensure_builtins().unwrap();
        let edited = Theme {
            name: "My dark".into(),
            ..Theme::dark()
        };
        s.save("dark", &edited).unwrap();
        s.ensure_builtins().unwrap();
        assert_eq!(s.load("dark").into_value().name, "My dark");
        assert!(s.folder("light").join("theme.json").is_file());
    }

    #[test]
    fn ensure_builtins_recreates_deleted() {
        let (_d, s) = store();
        s.ensure_builtins().unwrap();
        fs::remove_dir_all(s.folder("light")).unwrap();
        s.ensure_builtins().unwrap();
        assert!(s.folder("light").join("theme.json").is_file());
    }

    #[test]
    fn list_skips_broken_and_sorts() {
        let (_d, s) = store();
        s.save(
            "zed",
            &Theme {
                name: "Zed".into(),
                ..Theme::dark()
            },
        )
        .unwrap();
        s.save(
            "alpha",
            &Theme {
                name: "Alpha".into(),
                ..Theme::dark()
            },
        )
        .unwrap();
        fs::create_dir_all(s.folder("broken")).unwrap();
        fs::write(s.folder("broken").join("theme.json"), "{oops").unwrap();
        fs::create_dir_all(s.folder("empty")).unwrap();
        let names: Vec<String> = s.list().into_iter().map(|e| e.name).collect();
        assert_eq!(names, ["Alpha", "Zed"]);
    }

    #[test]
    fn resolve_missing_theme_falls_back_to_builtin() {
        let (_d, s) = store();
        s.ensure_builtins().unwrap();
        let (id, theme, problem) = s.resolve("deleted-one", ThemeMode::Light);
        assert_eq!(id, "light");
        assert_eq!(theme.name, Theme::light().name);
        assert!(problem.is_some());

        let (id, _, problem) = s.resolve("dark", ThemeMode::Dark);
        assert_eq!(id, "dark");
        assert!(problem.is_none());
    }

    #[test]
    fn resolve_broken_theme_falls_back_to_builtin() {
        let (_d, s) = store();
        s.ensure_builtins().unwrap();
        fs::create_dir_all(s.folder("bad")).unwrap();
        fs::write(s.folder("bad").join("theme.json"), "{oops").unwrap();
        let (id, _, problem) = s.resolve("bad", ThemeMode::Dark);
        assert_eq!(id, "dark");
        assert!(problem.is_some());
    }

    #[test]
    fn theme_id_slug_and_unique() {
        let (_d, s) = store();
        assert_eq!(s.unique_id("My/Theme: v2?"), "my-theme-v2");
        s.save("my-theme-v2", &Theme::dark()).unwrap();
        assert_eq!(s.unique_id("My/Theme: v2?"), "my-theme-v2-2");
        assert_eq!(s.unique_id("  ??? "), "theme");
    }

    #[test]
    fn import_file_copies_with_stem() {
        let (d, s) = store();
        s.save("mine", &Theme::dark()).unwrap();
        let src = d.path().join("x.PNG");
        fs::write(&src, b"png-bytes").unwrap();
        let name = s.import_file("mine", &src, "background", None).unwrap();
        assert_eq!(name, "background.png");
        assert_eq!(
            fs::read(s.folder("mine").join("background.png")).unwrap(),
            b"png-bytes"
        );
    }

    #[test]
    fn copy_theme_copies_folder() {
        let (d, s) = store();
        s.save("mine", &Theme::dark()).unwrap();
        let src = d.path().join("b.jpg");
        fs::write(&src, b"jpg").unwrap();
        s.import_file("mine", &src, "background", None).unwrap();
        s.copy_theme("mine", "copy").unwrap();
        assert!(s.folder("copy").join("background.jpg").is_file());
        assert!(s.folder("copy").join("theme.json").is_file());
    }

    #[test]
    fn path_like_ids_are_rejected() {
        let (dir, s) = store();
        let outside = "../pecchi-test-outside";
        let (id, _, problem) = s.resolve(outside, ThemeMode::Dark);
        assert_eq!(id, "dark");
        assert!(problem.is_some());
        assert!(s.save(outside, &Theme::dark()).is_err());
        assert!(s.save("/tmp/pecchi-evil", &Theme::dark()).is_err());
        assert!(s.copy_theme("dark", outside).is_err());
        assert!(
            !dir.path()
                .parent()
                .unwrap()
                .join("pecchi-test-outside")
                .exists()
        );
    }

    #[test]
    fn import_file_removes_the_previous_file() {
        let (dir, s) = store();
        let png = dir.path().join("a.png");
        let jpg = dir.path().join("b.JPG");
        fs::write(&png, b"png").unwrap();
        fs::write(&jpg, b"jpg").unwrap();
        let first = s.import_file("mine", &png, "background", None).unwrap();
        let second = s
            .import_file("mine", &jpg, "background", Some(&first))
            .unwrap();
        assert_eq!(second, "background.jpg");
        assert!(!s.folder("mine").join("background.png").exists());
        // A previous name that isn't a plain file name is never deleted.
        fs::write(dir.path().join("keep.txt"), b"keep").unwrap();
        s.import_file("mine", &png, "background", Some("../keep.txt"))
            .unwrap();
        assert!(dir.path().join("keep.txt").exists());
    }

    #[test]
    fn ensure_builtins_upgrades_untouched_v1_defaults() {
        let (_d, s) = store();
        s.save("dark", &Theme::v1_dark()).unwrap();
        s.save("light", &Theme::v1_light()).unwrap();
        s.ensure_builtins().unwrap();
        assert_eq!(s.load("dark").into_value(), Theme::dark());
        assert_eq!(s.load("light").into_value(), Theme::light());
    }

    #[test]
    fn ensure_builtins_keeps_edited_builtins() {
        let (_d, s) = store();
        let edited = Theme {
            accent: crate::theme::HexColor::parse("#00ff00").unwrap(),
            ..Theme::v1_dark()
        };
        s.save("dark", &edited).unwrap();
        s.ensure_builtins().unwrap();
        assert_eq!(s.load("dark").into_value(), edited);
    }
}
