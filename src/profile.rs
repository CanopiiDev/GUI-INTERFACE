//! The local profile ("account"): name, bio and avatar.
//! Stored in `<vault>/.pecchi/profile.json`; the avatar image sits next to it.

use serde::{Deserialize, Serialize};
use std::path::Path;

/// The file name a chosen avatar image is stored under in `.pecchi/`:
/// `avatar.<ext>`, keeping the picked file's (lower-cased) extension.
pub fn avatar_file_name(src: &Path) -> String {
    let ext = src
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .filter(|e| !e.is_empty())
        .unwrap_or_else(|| "png".into());
    format!("avatar.{ext}")
}

/// The user's local profile. There is no online account: this is all of it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    /// Display name, used in "Welcome back, …".
    pub name: String,
    /// A short free-text bio.
    pub bio: String,
    /// File name of the avatar image inside `<vault>/.pecchi/`, if any.
    pub avatar: Option<String>,
}

impl Profile {
    /// The name to greet the user with; "there" when no name is set
    /// (so the greeting reads "Welcome back, there").
    pub fn display_name(&self) -> &str {
        let name = self.name.trim();
        if name.is_empty() { "there" } else { name }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vault::{LoadOutcome, load_json, save_json};

    #[test]
    fn display_name_falls_back() {
        assert_eq!(Profile::default().display_name(), "there");
        let p = Profile {
            name: "  ".into(),
            ..Default::default()
        };
        assert_eq!(p.display_name(), "there");
        let p = Profile {
            name: "Pecchi fan".into(),
            ..Default::default()
        };
        assert_eq!(p.display_name(), "Pecchi fan");
    }

    #[test]
    fn avatar_file_name_keeps_lowercase_extension() {
        assert_eq!(
            avatar_file_name(std::path::Path::new("/x/Photo.JPG")),
            "avatar.jpg"
        );
        assert_eq!(
            avatar_file_name(std::path::Path::new("me.webp")),
            "avatar.webp"
        );
        assert_eq!(
            avatar_file_name(std::path::Path::new("noext")),
            "avatar.png"
        );
    }

    #[test]
    fn profile_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("profile.json");
        let p = Profile {
            name: "N".into(),
            bio: "b".into(),
            avatar: Some("avatar.png".into()),
        };
        save_json(&path, &p).unwrap();
        assert_eq!(load_json::<Profile>(&path), LoadOutcome::Loaded(p));
    }
}
