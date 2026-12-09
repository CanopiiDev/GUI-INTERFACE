//! The vault: the one folder on disk where Pecchi keeps all user data.
//!
//! Like Obsidian, everything is plain files. Pecchi's own settings live in a
//! hidden `.pecchi/` folder inside the vault:
//!
//! ```text
//! <vault>/.pecchi/settings.json
//! <vault>/.pecchi/profile.json
//! <vault>/.pecchi/themes/<id>/theme.json
//! ```

use serde::Serialize;
use serde::de::DeserializeOwned;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

/// Name of the hidden settings folder inside every vault.
pub const DATA_DIR_NAME: &str = ".pecchi";

/// An opened vault folder. Only knows paths; reading and writing goes
/// through [`load_json`] and [`save_json`].
#[derive(Clone, Debug)]
pub struct Vault {
    root: PathBuf,
}

impl Vault {
    /// Opens the vault at `root`, creating `root/.pecchi/themes/` if needed.
    pub fn open_or_create(root: impl Into<PathBuf>) -> io::Result<Vault> {
        let vault = Vault { root: root.into() };
        fs::create_dir_all(vault.themes_dir())?;
        Ok(vault)
    }

    /// The vault folder the user picked.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// `<vault>/.pecchi` — Pecchi's own settings folder.
    pub fn data_dir(&self) -> PathBuf {
        self.root.join(DATA_DIR_NAME)
    }

    /// `<vault>/.pecchi/themes` — one sub-folder per theme.
    pub fn themes_dir(&self) -> PathBuf {
        self.data_dir().join("themes")
    }

    /// `<vault>/.pecchi/settings.json`
    pub fn settings_path(&self) -> PathBuf {
        self.data_dir().join("settings.json")
    }

    /// `<vault>/.pecchi/profile.json`
    pub fn profile_path(&self) -> PathBuf {
        self.data_dir().join("profile.json")
    }
}

/// `dir/name`, but only when `name` is a plain file or folder name (no
/// slashes, `..`, drive letters or absolute paths), so that a value read
/// from a JSON file can't point outside `dir`.
pub fn safe_child(dir: &Path, name: &str) -> Option<PathBuf> {
    // Separators of every platform are refused, because a vault can be
    // copied between Windows, macOS and Linux.
    if name.contains(['/', '\\', ':']) {
        return None;
    }
    let mut parts = Path::new(name).components();
    match (parts.next(), parts.next()) {
        (Some(Component::Normal(_)), None) => Some(dir.join(name)),
        _ => None,
    }
}

/// Identifies a file's current contents cheaply: its path plus its last
/// modified time. Used to reload a texture or font when the file is
/// replaced under the same name.
pub type FileKey = (PathBuf, Option<std::time::SystemTime>);

/// The [`FileKey`] of `path` right now.
pub fn file_key(path: &Path) -> FileKey {
    let modified = fs::metadata(path).and_then(|m| m.modified()).ok();
    (path.to_path_buf(), modified)
}

/// What happened when a JSON file was loaded. In every case there is a
/// usable value, so callers never have to crash on bad files.
#[derive(Debug, PartialEq)]
pub enum LoadOutcome<T> {
    /// The file existed and parsed.
    Loaded(T),
    /// The file did not exist; this is the default value.
    Missing(T),
    /// The file exists but could not be read or parsed; this is the
    /// default value. The file itself is left untouched.
    Broken { value: T, error: String },
}

impl<T> LoadOutcome<T> {
    /// The value, whatever happened.
    pub fn into_value(self) -> T {
        match self {
            LoadOutcome::Loaded(v) | LoadOutcome::Missing(v) => v,
            LoadOutcome::Broken { value, .. } => value,
        }
    }

    /// The error text if the file was broken, for showing a notice.
    pub fn problem(&self) -> Option<&str> {
        match self {
            LoadOutcome::Broken { error, .. } => Some(error),
            _ => None,
        }
    }
}

/// Reads `path` as JSON. Missing or broken files fall back to `T::default()`.
/// Structs should use `#[serde(default)]` so partial files fill in the gaps.
pub fn load_json<T: DeserializeOwned + Default>(path: &Path) -> LoadOutcome<T> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return LoadOutcome::Missing(T::default()),
        Err(e) => {
            return LoadOutcome::Broken {
                value: T::default(),
                error: format!("{}: {e}", path.display()),
            };
        }
    };
    match serde_json::from_str(&text) {
        Ok(value) => LoadOutcome::Loaded(value),
        Err(e) => LoadOutcome::Broken {
            value: T::default(),
            error: format!("{}: {e}", path.display()),
        },
    }
}

/// Writes `value` to `path` as pretty JSON.
///
/// Writes to `<path>.tmp` first and then renames it over the real file, so a
/// crash halfway never leaves a half-written settings file behind.
pub fn save_json<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    let text = serde_json::to_string_pretty(value).map_err(io::Error::other)?;
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    fs::write(&tmp, text)?;
    fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::{Deserialize, Serialize};
    use std::fs;

    #[derive(Default, Serialize, Deserialize, PartialEq, Debug)]
    #[serde(default)]
    struct Sample {
        a: u32,
        b: String,
    }

    #[test]
    fn open_or_create_makes_dirs() {
        let dir = tempfile::tempdir().unwrap();
        let vault = Vault::open_or_create(dir.path()).unwrap();
        assert!(vault.themes_dir().is_dir());
        assert_eq!(vault.data_dir(), dir.path().join(".pecchi"));
    }

    #[test]
    fn json_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("s.json");
        let value = Sample {
            a: 3,
            b: "x".into(),
        };
        save_json(&path, &value).unwrap();
        assert_eq!(load_json::<Sample>(&path), LoadOutcome::Loaded(value));
    }

    #[test]
    fn missing_file_gives_default() {
        let dir = tempfile::tempdir().unwrap();
        let out = load_json::<Sample>(&dir.path().join("nope.json"));
        assert_eq!(out, LoadOutcome::Missing(Sample::default()));
    }

    #[test]
    fn broken_file_gives_default_and_is_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("s.json");
        fs::write(&path, "{nope").unwrap();
        let out = load_json::<Sample>(&path);
        assert!(matches!(&out, LoadOutcome::Broken { value, .. } if *value == Sample::default()));
        assert!(out.problem().is_some());
        assert_eq!(fs::read_to_string(&path).unwrap(), "{nope");
    }

    #[test]
    fn partial_json_fills_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("s.json");
        fs::write(&path, r#"{"a":7}"#).unwrap();
        assert_eq!(
            load_json::<Sample>(&path),
            LoadOutcome::Loaded(Sample {
                a: 7,
                b: String::new()
            })
        );
    }

    #[test]
    fn save_json_into_missing_dir_errors_not_panics() {
        let dir = tempfile::tempdir().unwrap();
        let gone = dir.path().join("gone");
        let result = save_json(&gone.join("s.json"), &Sample::default());
        assert!(result.is_err());
    }

    #[test]
    fn safe_child_accepts_only_plain_names() {
        let dir = Path::new("/vault/.pecchi");
        assert_eq!(safe_child(dir, "avatar.png"), Some(dir.join("avatar.png")));
        assert_eq!(safe_child(dir, "my-theme"), Some(dir.join("my-theme")));
        for bad in [
            "",
            ".",
            "..",
            "../x.png",
            "a/b.png",
            "/etc/passwd",
            "C:\\x.png",
            "a\\b",
            "C:x",
        ] {
            assert_eq!(safe_child(dir, bad), None, "{bad:?} must be rejected");
        }
    }

    #[test]
    fn file_key_changes_when_the_file_is_rewritten() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("f.bin");
        fs::write(&path, b"one").unwrap();
        let first = file_key(&path);
        assert_eq!(first, file_key(&path));
        fs::write(&path, b"two").unwrap();
        let later = std::time::SystemTime::now() + std::time::Duration::from_secs(10);
        fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(later)
            .unwrap();
        assert_ne!(first, file_key(&path));
        assert_eq!(file_key(&dir.path().join("missing")).1, None);
    }
}
