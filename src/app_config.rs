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
    /// Use the operating system's window frame instead of Pecchi's own
    /// title bar (a fallback in case the custom one misbehaves somewhere).
    pub system_title_bar: bool,
    /// When Pecchi was started by the computer at login, start minimised.
    pub start_minimized: bool,
    /// The exe that was added to the OS start-up list, so a moved exe can
    /// be registered again (see `autostart::sync_on_start`). Whether
    /// autostart is on is always read from the OS, not from here.
    pub autostart_path: Option<PathBuf>,
    /// Whether the Desktop and Start-menu shortcuts were made (see
    /// `shortcut`). Set once, so a shortcut the user deletes stays deleted.
    pub shortcuts_created: bool,
    /// The version that ran last time, to say "Pecchi was updated" once
    /// after an update. `None` before the first GitHub build ran.
    pub last_version: Option<String>,
}

impl AppConfig {
    /// The OS config folder for Pecchi, e.g. `%APPDATA%\pecchi` on Windows
    /// or `~/.config/pecchi` on Linux. `None` if the OS gives no home folder.
    pub fn config_dir() -> Option<PathBuf> {
        directories::ProjectDirs::from("", "", "pecchi").map(|d| d.config_dir().to_path_buf())
    }

    /// The vault to open at start-up: the last one, if its folder still
    /// exists. `None` means "show the first-run screen".
    pub fn vault_to_open(&self) -> Option<&Path> {
        self.last_vault.as_deref().filter(|p| p.is_dir())
    }

    /// The command-line flag the autostart entry passes, so Pecchi can tell
    /// a start at login from one by hand.
    pub const AUTOSTART_FLAG: &'static str = "--autostart";

    /// Whether these command-line `args` mean "started at login".
    pub fn launched_at_login(args: &[String]) -> bool {
        args.iter().any(|a| a == Self::AUTOSTART_FLAG)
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
        let c = AppConfig {
            last_vault: Some("/v".into()),
            window_size: Some([1000.0, 700.0]),
            ..AppConfig::default()
        };
        c.save_to(dir.path()).unwrap();
        assert!(dir.path().join("app.json").is_file());
        assert_eq!(AppConfig::load_from(dir.path()), LoadOutcome::Loaded(c));
    }

    #[test]
    fn vault_to_open_needs_existing_folder() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(AppConfig::default().vault_to_open(), None);
        let gone = AppConfig {
            last_vault: Some(dir.path().join("deleted")),
            ..Default::default()
        };
        assert_eq!(gone.vault_to_open(), None);
        let ok = AppConfig {
            last_vault: Some(dir.path().to_path_buf()),
            ..Default::default()
        };
        assert_eq!(ok.vault_to_open(), Some(dir.path()));
    }

    #[test]
    fn save_to_creates_missing_dir() {
        let dir = tempfile::tempdir().unwrap();
        let sub = dir.path().join("pecchi");
        AppConfig::default().save_to(&sub).unwrap();
        assert!(sub.join("app.json").is_file());
    }

    #[test]
    fn app_config_old_file_defaults_window_prefs() {
        let c: AppConfig = serde_json::from_str("{}").unwrap();
        assert!(!c.system_title_bar);
        assert!(!c.start_minimized);
    }

    #[test]
    fn launched_at_login_detects_flag() {
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(AppConfig::launched_at_login(&args(&[
            "pecchi",
            "--autostart"
        ])));
        assert!(!AppConfig::launched_at_login(&args(&["pecchi"])));
        assert!(!AppConfig::launched_at_login(&args(&[])));
    }
}
