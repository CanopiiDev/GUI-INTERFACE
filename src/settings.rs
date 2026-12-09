//! Per-vault settings: which theme is used for dark and for light mode,
//! and which mode is active. Stored in `<vault>/.pecchi/settings.json`.

use serde::{Deserialize, Serialize};

/// Whether the dark or the light theme is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
}

impl ThemeMode {
    /// The other mode (what the light/dark toggle switches to).
    pub fn toggled(self) -> ThemeMode {
        match self {
            ThemeMode::Dark => ThemeMode::Light,
            ThemeMode::Light => ThemeMode::Dark,
        }
    }
}

/// Settings stored per vault.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VaultSettings {
    /// Which mode is active right now.
    pub mode: ThemeMode,
    /// Theme id (folder name) used in dark mode.
    pub dark_theme: String,
    /// Theme id (folder name) used in light mode.
    pub light_theme: String,
}

impl Default for VaultSettings {
    fn default() -> Self {
        Self {
            mode: ThemeMode::Dark,
            dark_theme: "dark".into(),
            light_theme: "light".into(),
        }
    }
}

impl VaultSettings {
    /// The theme id for the current mode.
    pub fn active_theme_id(&self) -> &str {
        match self.mode {
            ThemeMode::Dark => &self.dark_theme,
            ThemeMode::Light => &self.light_theme,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vault::{LoadOutcome, load_json, save_json};

    #[test]
    fn mode_serializes_lowercase() {
        assert_eq!(
            serde_json::to_string(&ThemeMode::Light).unwrap(),
            "\"light\""
        );
        assert_eq!(ThemeMode::default(), ThemeMode::Dark);
        assert_eq!(ThemeMode::Dark.toggled(), ThemeMode::Light);
    }

    #[test]
    fn active_theme_follows_mode() {
        let mut s = VaultSettings::default();
        assert_eq!(s.active_theme_id(), "dark");
        s.mode = ThemeMode::Light;
        assert_eq!(s.active_theme_id(), "light");
    }

    #[test]
    fn settings_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let s = VaultSettings {
            mode: ThemeMode::Light,
            dark_theme: "midnight".into(),
            light_theme: "light".into(),
        };
        save_json(&path, &s).unwrap();
        assert_eq!(load_json::<VaultSettings>(&path), LoadOutcome::Loaded(s));
    }
}
