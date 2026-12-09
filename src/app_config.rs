//! App-wide config that is not tied to a vault: which vault to open and the
//! window size. Lives in the OS config folder (e.g. `%APPDATA%\pecchi\app.json`).

use crate::vault::{LoadOutcome, load_json, save_json};
use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Path, PathBuf};

/// File name of the app config inside the OS config folder.
const FILE_NAME: &str = "app.json";

/// Config that belongs to this computer rather than to a vault.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    /// The vault opened last time; `None` until the first-run screen is done.
    pub last_vault: Option<PathBuf>,
    /// Window size (logical points) when the app was last closed.
    pub window_size: Option<[f32; 2]>,
}

impl AppConfig {
    /// The OS config folder for Pecchi, e.g. `%APPDATA%\pecchi` on Windows
    /// or `~/.config/pecchi` on Linux. `None` if the OS gives no home folder.
    pub fn config_dir() -> Option<PathBuf> {
        directories::ProjectDirs::from("", "", "pecchi").map(|d| d.config_dir().to_path_buf())
    }

    /// Loads `app.json` from `dir`.
    pub fn load_from(dir: &Path) -> LoadOutcome<AppConfig> {
        load_json(&dir.join(FILE_NAME))
    }

    /// Saves `app.json` into `dir`, creating the folder if needed.
    pub fn save_to(&self, dir: &Path) -> io::Result<()> {
        std::fs::create_dir_all(dir)?;
        save_json(&dir.join(FILE_NAME), self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vault::LoadOutcome;

    #[test]
    fn app_config_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let c = AppConfig { last_vault: Some("/v".into()), window_size: Some([1000.0, 700.0]) };
        c.save_to(dir.path()).unwrap();
        assert!(dir.path().join("app.json").is_file());
        assert_eq!(AppConfig::load_from(dir.path()), LoadOutcome::Loaded(c));
    }

    #[test]
    fn save_to_creates_missing_dir() {
        let dir = tempfile::tempdir().unwrap();
        let sub = dir.path().join("pecchi");
        AppConfig::default().save_to(&sub).unwrap();
        assert!(sub.join("app.json").is_file());
    }
}
