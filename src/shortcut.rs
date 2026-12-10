//! A "Pecchi" shortcut on the Desktop and in the Start menu.
//!
//! The first time a Pecchi downloaded from GitHub starts on Windows, it puts
//! `Pecchi.lnk` on the Desktop and in Start menu → Programs, so it can be
//! found again after the download folder is cleaned up. It does this once:
//! a shortcut the user deletes is not put back.

use std::path::{Path, PathBuf};

use crate::app_config::AppConfig;

/// The shortcut's file name.
const LINK_NAME: &str = "Pecchi.lnk";

/// Where the shortcuts go: the Desktop and Start menu → Programs (which
/// lives under the roaming AppData folder). A folder the OS doesn't know is
/// skipped.
pub fn shortcut_paths(desktop: Option<&Path>, appdata: Option<&Path>) -> Vec<PathBuf> {
    let start_menu = appdata.map(|a| {
        a.join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
    });
    desktop
        .map(Path::to_path_buf)
        .into_iter()
        .chain(start_menu)
        .map(|dir| dir.join(LINK_NAME))
        .collect()
}

/// Whether to create the shortcuts now: only for GitHub builds on Windows,
/// and only once.
pub fn should_create(config: &AppConfig, is_release: bool, is_windows: bool) -> bool {
    is_release && is_windows && !config.shortcuts_created
}

/// Creates the shortcuts to `exe` (Windows only; elsewhere nothing happens).
/// Folders that don't exist yet are made. Stops at the first failure.
pub fn create_all(exe: &Path) -> Result<(), String> {
    let user = directories::UserDirs::new();
    let base = directories::BaseDirs::new();
    let desktop = user.as_ref().and_then(|u| u.desktop_dir());
    let appdata = base.as_ref().map(|b| b.config_dir()); // roaming AppData
    for link in shortcut_paths(desktop, appdata) {
        create_one(exe, &link).map_err(|e| format!("{}: {e}", link.display()))?;
    }
    Ok(())
}

/// Writes one `.lnk` file pointing at `exe`.
#[cfg(windows)]
fn create_one(exe: &Path, link: &Path) -> Result<(), String> {
    if let Some(dir) = link.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    // mslnk sets the working folder to the exe's folder, like double-clicking
    // it does. It unwraps a non-Unicode path, so a panic is caught here
    // rather than stopping Pecchi at start-up.
    let made = std::panic::catch_unwind(|| -> Result<(), String> {
        let shell_link = mslnk::ShellLink::new(exe).map_err(|e| e.to_string())?;
        shell_link.create_lnk(link).map_err(|e| e.to_string())
    });
    made.unwrap_or_else(|_| Err("the program's path can't be written into a shortcut".into()))
}

/// Other systems get no shortcut files (only Windows builds are published).
#[cfg(not(windows))]
fn create_one(_exe: &Path, _link: &Path) -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcut_paths_desktop_and_start_menu() {
        let paths = shortcut_paths(Some(Path::new("/d")), Some(Path::new("/a")));
        assert_eq!(
            paths,
            vec![
                PathBuf::from("/d/Pecchi.lnk"),
                Path::new("/a")
                    .join("Microsoft")
                    .join("Windows")
                    .join("Start Menu")
                    .join("Programs")
                    .join("Pecchi.lnk"),
            ]
        );
        assert_eq!(shortcut_paths(None, Some(Path::new("/a"))).len(), 1);
        assert_eq!(
            shortcut_paths(Some(Path::new("/d")), None),
            vec![PathBuf::from("/d/Pecchi.lnk")]
        );
        assert!(shortcut_paths(None, None).is_empty());
    }

    #[test]
    fn only_release_windows_builds_once() {
        let fresh = AppConfig::default();
        let done = AppConfig {
            shortcuts_created: true,
            ..AppConfig::default()
        };
        assert!(should_create(&fresh, true, true));
        assert!(!should_create(&done, true, true));
        assert!(!should_create(&fresh, false, true));
        assert!(!should_create(&fresh, true, false));
    }

    #[test]
    fn app_config_shortcuts_created_defaults_false() {
        let c: AppConfig = serde_json::from_str(r#"{"last_vault":"/v"}"#).unwrap();
        assert!(!c.shortcuts_created);
        assert_eq!(c.last_version, None);
    }

    /// The exe's icon (`assets/pecchi.ico`) is made from Pecchi's mark.
    /// `PECCHI_WRITE_ICO=1 cargo test logo_ico` writes it again.
    #[test]
    fn logo_ico_matches_committed_file() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/pecchi.ico");
        let fresh = crate::shell::logo::icon_ico(&[16, 32, 48, 256]);
        if std::env::var("PECCHI_WRITE_ICO").is_ok() {
            std::fs::write(&path, &fresh).unwrap();
        }
        let committed = std::fs::read(&path).expect("assets/pecchi.ico is missing");
        assert_eq!(
            committed, fresh,
            "run PECCHI_WRITE_ICO=1 cargo test logo_ico"
        );
        // ICO header: reserved 0, type 1 (icon), 4 images.
        assert_eq!(&committed[..6], &[0, 0, 1, 0, 4, 0]);
        // Sizes in the directory: 16, 32, 48 and 0 (meaning 256).
        let sizes: Vec<u8> = (0..4).map(|i| committed[6 + i * 16]).collect();
        assert_eq!(sizes, vec![16, 32, 48, 0]);
    }
}
