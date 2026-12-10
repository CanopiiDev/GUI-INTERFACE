//! "Start Pecchi when my computer starts".
//!
//! The operating system's own list of start-up programs is the truth: the
//! Settings toggle shows what the OS says, never a copy kept by Pecchi.
//! On Windows that is the current user's `Run` registry key, on macOS a
//! launch agent, on Linux `~/.config/autostart/Pecchi.desktop`. The entry
//! starts Pecchi with `--autostart`, so it can start minimised.

use crate::app_config::AppConfig;
use std::path::{Path, PathBuf};

/// Name of the start-up entry.
const APP_NAME: &str = "Pecchi";

/// Reads and changes whether Pecchi starts with the computer. A trait so
/// tests can use a fake instead of the real OS list.
pub trait Autostart {
    /// Whether the OS has Pecchi in its start-up list.
    fn is_enabled(&self) -> Result<bool, String>;
    /// Adds Pecchi to (or removes it from) the start-up list.
    fn set_enabled(&mut self, on: bool) -> Result<(), String>;
}

/// The real start-up list, for the exe that is running now.
pub struct OsAutostart {
    /// `Err` when the entry couldn't be set up (e.g. no exe path).
    inner: Result<auto_launch::AutoLaunch, String>,
}

impl OsAutostart {
    /// An entry that starts `exe` with `--autostart`.
    pub fn new(exe: &Path) -> Self {
        let inner = match exe.to_str() {
            Some(path) => {
                let mut builder = auto_launch::AutoLaunchBuilder::new();
                builder
                    .set_app_name(APP_NAME)
                    .set_app_path(path)
                    .set_args(&[AppConfig::AUTOSTART_FLAG]);
                // Only for this user: no admin rights, no other accounts.
                #[cfg(windows)]
                builder.set_windows_enable_mode(auto_launch::WindowsEnableMode::CurrentUser);
                builder.build().map_err(|e| e.to_string())
            }
            None => {
                Err("Pecchi's location contains characters the start-up list can't hold".into())
            }
        };
        Self { inner }
    }
}

impl OsAutostart {
    /// A start-up list that can't be used, saying why.
    pub fn unavailable(reason: &str) -> Self {
        Self {
            inner: Err(reason.to_string()),
        }
    }
}

impl Autostart for OsAutostart {
    fn is_enabled(&self) -> Result<bool, String> {
        let auto = self.inner.as_ref().map_err(Clone::clone)?;
        auto.is_enabled().map_err(|e| e.to_string())
    }

    fn set_enabled(&mut self, on: bool) -> Result<(), String> {
        let auto = self.inner.as_ref().map_err(Clone::clone)?;
        let result = if on { auto.enable() } else { auto.disable() };
        result.map_err(|e| e.to_string())
    }
}

/// Turns starting with the computer on or off for the exe at `current`,
/// and remembers in `config` which exe was registered. On failure the
/// config is left as it was and the error is returned for a notice.
pub fn set(
    autostart: &mut dyn Autostart,
    config: &mut AppConfig,
    on: bool,
    current: &Path,
) -> Result<(), String> {
    autostart.set_enabled(on)?;
    config.autostart_path = on.then(|| current.to_path_buf());
    Ok(())
}

/// At start-up: if Pecchi is in the start-up list for another exe (it was
/// moved or updated to a new folder), registers the current one instead.
/// Returns `Ok(true)` when it re-registered.
pub fn sync_on_start(
    autostart: &mut dyn Autostart,
    registered_path: Option<&Path>,
    current: &Path,
) -> Result<bool, String> {
    if !autostart.is_enabled()? || registered_path == Some(current) {
        return Ok(false);
    }
    // Writing the entry again points it at the exe that is running now.
    autostart.set_enabled(true)?;
    Ok(true)
}

/// The path of the running exe, if the OS can tell.
pub fn current_exe() -> Option<PathBuf> {
    std::env::current_exe().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A start-up list in memory. `fail` makes every change fail.
    #[derive(Default)]
    struct FakeAutostart {
        enabled: bool,
        fail: bool,
        /// How many times Pecchi was (re-)added.
        registrations: usize,
    }

    impl Autostart for FakeAutostart {
        fn is_enabled(&self) -> Result<bool, String> {
            Ok(self.enabled)
        }
        fn set_enabled(&mut self, on: bool) -> Result<(), String> {
            if self.fail {
                return Err("access denied".into());
            }
            self.enabled = on;
            if on {
                self.registrations += 1;
            }
            Ok(())
        }
    }

    #[test]
    fn autostart_toggle_reports_failure_and_keeps_os_state() {
        let mut fake = FakeAutostart {
            fail: true,
            ..FakeAutostart::default()
        };
        let mut config = AppConfig::default();
        let result = set(&mut fake, &mut config, true, Path::new("/apps/pecchi"));
        assert_eq!(result, Err("access denied".to_string()));
        assert_eq!(fake.is_enabled(), Ok(false));
        assert_eq!(config.autostart_path, None);
    }

    #[test]
    fn autostart_toggle_records_registered_exe() {
        let mut fake = FakeAutostart::default();
        let mut config = AppConfig::default();
        set(&mut fake, &mut config, true, Path::new("/apps/pecchi")).unwrap();
        assert_eq!(fake.is_enabled(), Ok(true));
        assert_eq!(config.autostart_path, Some(PathBuf::from("/apps/pecchi")));
        set(&mut fake, &mut config, false, Path::new("/apps/pecchi")).unwrap();
        assert_eq!(fake.is_enabled(), Ok(false));
        assert_eq!(config.autostart_path, None);
    }

    #[test]
    fn autostart_reregisters_moved_exe() {
        let mut fake = FakeAutostart {
            enabled: true,
            ..FakeAutostart::default()
        };
        let moved = sync_on_start(
            &mut fake,
            Some(Path::new("/old/pecchi")),
            Path::new("/new/pecchi"),
        );
        assert_eq!(moved, Ok(true));
        assert_eq!(fake.registrations, 1);
        // Same exe: nothing to do.
        let same = sync_on_start(
            &mut fake,
            Some(Path::new("/new/pecchi")),
            Path::new("/new/pecchi"),
        );
        assert_eq!(same, Ok(false));
        assert_eq!(fake.registrations, 1);
    }

    #[test]
    fn autostart_sync_leaves_disabled_alone() {
        let mut fake = FakeAutostart::default();
        let result = sync_on_start(
            &mut fake,
            Some(Path::new("/old/pecchi")),
            Path::new("/new/pecchi"),
        );
        assert_eq!(result, Ok(false));
        assert!(!fake.enabled);
    }
}
