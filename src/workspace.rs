//! An opened vault together with everything loaded from it: settings,
//! profile, active theme and the pages.

use crate::notices::{NoticeKind, Notices};
use crate::pages::{Action, AppContext, Dirty, Location, Page, PageId, default_pages};
use crate::profile::Profile;
use crate::settings::{ThemeMode, VaultSettings};
use crate::theme::Theme;
use crate::theme::store::ThemeStore;
use crate::vault::{Vault, load_json, safe_child, save_json};
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};

/// The state of one open vault.
pub struct Workspace {
    pub vault: Vault,
    pub store: ThemeStore,
    pub settings: VaultSettings,
    pub profile: Profile,
    /// Id of the theme being shown (may differ from settings if it fell back).
    pub theme_id: String,
    /// The theme id the settings asked for when the theme was last loaded.
    /// A theme switch is detected by comparing against this, not against
    /// `theme_id`, so a fallback doesn't reload the theme every frame.
    requested_theme_id: String,
    pub theme: Theme,
    pub pages: Vec<Box<dyn Page>>,
    /// The page and sub-view being shown. Change it with [`Workspace::go`].
    pub current: Location,
    /// The sub-view each page showed last, so going back to a page
    /// re-opens it where you left it.
    last_view: HashMap<PageId, usize>,
    pub dirty: Dirty,
}

impl Workspace {
    /// Opens (or creates) the vault at `root` and loads everything from it.
    /// Problems with individual files become notices; only an unusable
    /// folder is an error.
    pub fn open(root: &Path, notices: &mut Notices) -> io::Result<Workspace> {
        let vault = Vault::open_or_create(root)?;
        let store = ThemeStore::new(vault.themes_dir());
        if let Err(e) = store.ensure_builtins() {
            notices.push(
                NoticeKind::Error,
                format!("Couldn't write the built-in themes: {e}"),
            );
        }
        let settings = load_json::<VaultSettings>(&vault.settings_path());
        let profile = load_json::<Profile>(&vault.profile_path());
        for problem in [settings.problem(), profile.problem()]
            .into_iter()
            .flatten()
        {
            notices.push(NoticeKind::Error, format!("Using defaults: {problem}"));
        }
        let mut ws = Workspace {
            vault,
            store,
            settings: settings.into_value(),
            profile: profile.into_value(),
            theme_id: String::new(),
            requested_theme_id: String::new(),
            theme: Theme::dark(),
            pages: default_pages(),
            current: Location::page(PageId::Home),
            last_view: HashMap::new(),
            dirty: Dirty::default(),
        };
        if let Some(name) = ws.profile.avatar.as_deref()
            && ws.avatar_path().is_none()
        {
            notices.push(
                NoticeKind::Error,
                format!(
                    "Ignoring the profile picture \"{name}\": it must be a file in the .pecchi folder."
                ),
            );
        }
        ws.load_active_theme(notices);
        Ok(ws)
    }

    /// Loads the theme the settings ask for (falling back to a built-in).
    pub fn load_active_theme(&mut self, notices: &mut Notices) {
        self.requested_theme_id = self.settings.active_theme_id().to_string();
        let (id, theme, problem) = self
            .store
            .resolve(&self.requested_theme_id, self.settings.mode);
        if let Some(problem) = problem {
            notices.push(NoticeKind::Error, problem);
        }
        self.theme_id = id;
        self.theme = theme;
        // File names in theme.json must stay inside the theme's folder.
        let files = [
            ("background image", self.theme.background_image.as_deref()),
            ("font", self.theme.font.as_deref()),
        ];
        for (what, name) in files {
            if let Some(name) = name
                && self.theme_file(Some(name)).is_none()
            {
                notices.push(
                    NoticeKind::Error,
                    format!("Ignoring the theme's {what} \"{name}\": it must be a file in the theme's folder."),
                );
            }
        }
    }

    /// Path of a file named in the active theme, if it is a plain file name.
    fn theme_file(&self, name: Option<&str>) -> Option<PathBuf> {
        safe_child(&self.store.folder(&self.theme_id), name?)
    }

    /// Absolute path of the active theme's background image, if it has one.
    pub fn background_path(&self) -> Option<PathBuf> {
        self.theme_file(self.theme.background_image.as_deref())
    }

    /// Absolute path of the avatar picture, if the profile has one.
    pub fn avatar_path(&self) -> Option<PathBuf> {
        safe_child(&self.vault.data_dir(), self.profile.avatar.as_deref()?)
    }

    /// Absolute path of the active theme's custom font, if it has one.
    pub fn font_path(&self) -> Option<PathBuf> {
        self.theme_file(self.theme.font.as_deref())
    }

    /// Goes to `to`. A view index past the page's last view is clamped to
    /// the last one. The view is remembered for [`Workspace::go_page`].
    pub fn go(&mut self, to: Location) {
        let count = self
            .pages
            .iter()
            .find(|p| p.id() == to.page)
            .map_or(0, |p| p.views().len());
        let view = to.view.min(count.saturating_sub(1));
        self.current = Location {
            page: to.page,
            view,
        };
        self.last_view.insert(to.page, view);
    }

    /// Goes to `page`, re-opening the view it showed last (the first one if
    /// it was never opened).
    pub fn go_page(&mut self, page: PageId) {
        let view = self.last_view.get(&page).copied().unwrap_or(0);
        self.go(Location { page, view });
    }

    /// Splits the workspace into the page list and the [`AppContext`] the
    /// pages receive, so both can be used at the same time.
    ///
    /// `changed` collects what pages changed during this frame (the app then
    /// adds it to [`Workspace::dirty`] and restarts the autosave timer);
    /// `actions` collects requests the app carries out after the frame.
    pub fn parts<'a>(
        &'a mut self,
        notices: &'a mut Notices,
        navigate: &'a mut Option<Location>,
        changed: &'a mut Dirty,
        actions: &'a mut Vec<Action>,
        avatar: Option<&'a eframe::egui::TextureHandle>,
    ) -> (&'a mut Vec<Box<dyn Page>>, Location, AppContext<'a>) {
        let cx = AppContext {
            vault: &self.vault,
            store: &self.store,
            theme_id: &self.theme_id,
            theme: &mut self.theme,
            settings: &mut self.settings,
            profile: &mut self.profile,
            notices,
            navigate,
            dirty: changed,
            actions,
            avatar,
        };
        (&mut self.pages, self.current, cx)
    }

    /// Saves the current theme (with its edits) as a new theme called
    /// `name`, copying its files (background, font), and selects it for the
    /// current mode. Returns the new theme's id.
    pub fn save_theme_as(&mut self, name: &str, notices: &mut Notices) -> io::Result<String> {
        let id = self.store.unique_id(name);
        self.store.copy_theme(&self.theme_id, &id)?;
        self.theme.name = name.trim().to_string();
        self.store.save(&id, &self.theme)?;
        match self.settings.mode {
            ThemeMode::Dark => self.settings.dark_theme = id.clone(),
            ThemeMode::Light => self.settings.light_theme = id.clone(),
        }
        self.theme_id = id.clone();
        self.requested_theme_id = id.clone();
        self.dirty.settings = true;
        self.dirty.theme = false; // just written
        notices.push(
            NoticeKind::Info,
            format!("Saved theme \"{}\"", self.theme.name),
        );
        Ok(id)
    }

    /// Whether the current theme is a built-in one that "Reset to default" applies to.
    pub fn can_reset_theme(&self) -> bool {
        crate::theme::store::is_builtin(&self.theme_id)
    }

    /// Puts a built-in theme back to its original values. Does nothing for
    /// other themes.
    pub fn reset_theme(&mut self) {
        if !self.can_reset_theme() {
            return;
        }
        let fresh = match self.theme_id.as_str() {
            "dark" => Theme::dark(),
            "light" => Theme::light(),
            _ => return,
        };
        self.theme = fresh;
        self.dirty.theme = true;
    }

    /// Carries out something a page asked for (see [`Action`]).
    pub fn apply_action(&mut self, action: Action, notices: &mut Notices) {
        let result = match action {
            Action::SaveThemeAs(name) => self.save_theme_as(&name, notices).map(|_| ()),
            Action::DuplicateTheme => {
                let name = format!("{} copy", self.theme.name);
                self.save_theme_as(&name, notices).map(|_| ())
            }
            Action::ResetTheme => {
                self.reset_theme();
                Ok(())
            }
        };
        if let Err(e) = result {
            notices.push(NoticeKind::Error, format!("Couldn't create the theme: {e}"));
        }
    }

    /// Handles what the pages reported this frame. Returns `true` when there
    /// is new unsaved work, so the caller restarts the autosave timer.
    pub fn end_frame(
        &mut self,
        changed: Dirty,
        actions: Vec<Action>,
        notices: &mut Notices,
    ) -> bool {
        let had_actions = !actions.is_empty();
        for action in actions {
            self.apply_action(action, notices);
        }
        self.dirty.merge(changed);
        // Switching theme: save edits to the old theme first.
        if self.settings.active_theme_id() != self.requested_theme_id {
            self.save_dirty(notices);
            self.load_active_theme(notices);
        }
        changed.any() || (had_actions && self.dirty.any())
    }

    /// Writes everything marked dirty to disk. Failures become notices and
    /// the flags stay set, so the next autosave tries again.
    pub fn save_dirty(&mut self, notices: &mut Notices) {
        // Pages with their own files (the skin editor) save theirs too.
        for page in &mut self.pages {
            page.save_now(notices);
        }
        if self.dirty.settings {
            match save_json(&self.vault.settings_path(), &self.settings) {
                Ok(()) => self.dirty.settings = false,
                Err(e) => notices.push(NoticeKind::Error, format!("Couldn't save settings: {e}")),
            }
        }
        if self.dirty.profile {
            match save_json(&self.vault.profile_path(), &self.profile) {
                Ok(()) => self.dirty.profile = false,
                Err(e) => notices.push(NoticeKind::Error, format!("Couldn't save profile: {e}")),
            }
        }
        if self.dirty.theme {
            match self.store.save(&self.theme_id, &self.theme) {
                Ok(()) => self.dirty.theme = false,
                Err(e) => notices.push(NoticeKind::Error, format!("Couldn't save theme: {e}")),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open() -> (tempfile::TempDir, Workspace, Notices) {
        let dir = tempfile::tempdir().unwrap();
        let mut notices = Notices::default();
        let ws = Workspace::open(dir.path(), &mut notices).unwrap();
        (dir, ws, notices)
    }

    #[test]
    fn going_back_to_a_page_restores_its_view() {
        let (_dir, mut ws, _) = open();
        ws.go(Location {
            page: PageId::Drive,
            view: 2,
        });
        ws.go_page(PageId::Home);
        assert_eq!(ws.current, Location::page(PageId::Home));
        ws.go_page(PageId::Drive);
        assert_eq!(
            ws.current,
            Location {
                page: PageId::Drive,
                view: 2
            }
        );
    }

    #[test]
    fn go_clamps_view_index() {
        let (_dir, mut ws, _) = open();
        ws.go(Location {
            page: PageId::Send,
            view: 99,
        });
        assert_eq!(
            ws.current,
            Location {
                page: PageId::Send,
                view: 2
            }
        );
    }

    #[test]
    fn save_dirty_writes_and_clears() {
        let (_d, mut ws, mut n) = open();
        ws.theme.accent = crate::theme::HexColor::parse("#ff0000").unwrap();
        ws.profile.name = "Me".into();
        ws.dirty = Dirty {
            settings: true,
            profile: true,
            theme: true,
        };
        ws.save_dirty(&mut n);
        assert!(!ws.dirty.any());
        assert_eq!(
            ws.store.load("dark").into_value().accent.to_hex(),
            "#ff0000"
        );
        assert_eq!(
            load_json::<Profile>(&ws.vault.profile_path())
                .into_value()
                .name,
            "Me"
        );
    }

    #[test]
    fn save_dirty_failure_keeps_flag_and_notices() {
        let (dir, mut ws, mut n) = open();
        std::fs::remove_dir_all(dir.path().join(".pecchi")).unwrap();
        ws.dirty.profile = true;
        ws.save_dirty(&mut n);
        assert!(ws.dirty.profile);
        assert!(n.iter().any(|x| x.text.contains("Couldn't save profile")));
    }

    #[test]
    fn save_theme_as_creates_folder_and_selects_it() {
        let (_d, mut ws, mut n) = open();
        let id = ws.save_theme_as("Night Owl", &mut n).unwrap();
        assert_eq!(id, "night-owl");
        assert_eq!(ws.store.load("night-owl").into_value().name, "Night Owl");
        assert_eq!(ws.settings.dark_theme, "night-owl");
        assert_eq!(ws.theme_id, "night-owl");
        assert!(ws.dirty.settings);
    }

    #[test]
    fn save_theme_as_in_light_mode_sets_light_theme() {
        let (_d, mut ws, mut n) = open();
        ws.settings.mode = ThemeMode::Light;
        ws.load_active_theme(&mut n);
        ws.save_theme_as("Paper", &mut n).unwrap();
        assert_eq!(ws.settings.light_theme, "paper");
        assert_eq!(ws.settings.dark_theme, "dark");
        assert!(!ws.store.load("paper").into_value().is_dark);
    }

    #[test]
    fn reset_builtin_restores_defaults() {
        let (_d, mut ws, mut n) = open();
        ws.theme.rounding = 0.0;
        ws.reset_theme();
        assert_eq!(ws.theme, Theme::dark());
        assert!(ws.dirty.theme);
        // Non-built-ins can't be reset.
        ws.save_theme_as("Mine", &mut n).unwrap();
        assert!(!ws.can_reset_theme());
    }

    /// How many notices mention `text`.
    fn count(notices: &Notices, text: &str) -> usize {
        notices.iter().filter(|n| n.text.contains(text)).count()
    }

    #[test]
    fn a_missing_theme_is_reported_once_not_every_frame() {
        let dir = tempfile::tempdir().unwrap();
        let mut n = Notices::default();
        let mut ws = Workspace::open(dir.path(), &mut n).unwrap();
        ws.settings.dark_theme = "midnight".into(); // no such folder
        ws.dirty.settings = true;
        ws.save_dirty(&mut n);

        let mut n = Notices::default();
        let mut ws = Workspace::open(dir.path(), &mut n).unwrap();
        assert_eq!(ws.theme_id, "dark");
        assert_eq!(count(&n, "midnight"), 1);
        for _ in 0..3 {
            assert!(!ws.end_frame(Dirty::default(), Vec::new(), &mut n));
        }
        assert_eq!(count(&n, "midnight"), 1);
    }

    #[test]
    fn end_frame_switches_theme_when_settings_change() {
        let (_d, mut ws, mut n) = open();
        ws.settings.mode = ThemeMode::Light;
        let changed = Dirty {
            settings: true,
            ..Dirty::default()
        };
        assert!(ws.end_frame(changed, Vec::new(), &mut n));
        assert_eq!(ws.theme_id, "light");
    }

    #[test]
    fn actions_start_the_autosave_timer() {
        let (_d, mut ws, mut n) = open();
        assert!(!ws.end_frame(Dirty::default(), Vec::new(), &mut n));
        assert!(ws.end_frame(Dirty::default(), vec![Action::ResetTheme], &mut n));
        assert!(ws.dirty.theme);
    }

    #[test]
    fn file_names_from_json_must_stay_inside_their_folder() {
        let dir = tempfile::tempdir().unwrap();
        let mut n = Notices::default();
        let mut ws = Workspace::open(dir.path(), &mut n).unwrap();
        ws.profile.avatar = Some("/home/me/Pictures/me.png".into());
        ws.theme.font = Some("/dev/zero".into());
        ws.theme.background_image = Some("../../secret.png".into());
        assert_eq!(ws.avatar_path(), None);
        assert_eq!(ws.font_path(), None);
        assert_eq!(ws.background_path(), None);

        // Saved like that and opened again: each one is reported.
        ws.dirty = Dirty {
            settings: false,
            profile: true,
            theme: true,
        };
        ws.save_dirty(&mut n);
        let mut n = Notices::default();
        Workspace::open(dir.path(), &mut n).unwrap();
        assert_eq!(count(&n, "me.png"), 1);
        assert_eq!(count(&n, "/dev/zero"), 1);
        assert_eq!(count(&n, "secret.png"), 1);
    }
}
