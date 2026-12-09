//! An opened vault together with everything loaded from it: settings,
//! profile, active theme and the pages.

use crate::notices::{NoticeKind, Notices};
use crate::pages::{AppContext, Dirty, Page, PageId, default_pages};
use crate::profile::Profile;
use crate::settings::VaultSettings;
use crate::theme::Theme;
use crate::theme::store::ThemeStore;
use crate::vault::{Vault, load_json, save_json};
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
    pub theme: Theme,
    pub pages: Vec<Box<dyn Page>>,
    pub current: PageId,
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
            notices.push(NoticeKind::Error, format!("Couldn't write the built-in themes: {e}"));
        }
        let settings = load_json::<VaultSettings>(&vault.settings_path());
        let profile = load_json::<Profile>(&vault.profile_path());
        for problem in [settings.problem(), profile.problem()].into_iter().flatten() {
            notices.push(NoticeKind::Error, format!("Using defaults: {problem}"));
        }
        let mut ws = Workspace {
            vault,
            store,
            settings: settings.into_value(),
            profile: profile.into_value(),
            theme_id: String::new(),
            theme: Theme::dark(),
            pages: default_pages(),
            current: PageId::Home,
            dirty: Dirty::default(),
        };
        ws.load_active_theme(notices);
        Ok(ws)
    }

    /// Loads the theme the settings ask for (falling back to a built-in).
    pub fn load_active_theme(&mut self, notices: &mut Notices) {
        let (id, theme, problem) = self.store.resolve(self.settings.active_theme_id(), self.settings.mode);
        if let Some(problem) = problem {
            notices.push(NoticeKind::Error, problem);
        }
        self.theme_id = id;
        self.theme = theme;
    }

    /// Absolute path of the active theme's background image, if it has one.
    pub fn background_path(&self) -> Option<PathBuf> {
        let name = self.theme.background_image.as_deref()?;
        Some(self.store.folder(&self.theme_id).join(name))
    }

    /// Absolute path of the active theme's custom font, if it has one.
    pub fn font_path(&self) -> Option<PathBuf> {
        let name = self.theme.font.as_deref()?;
        Some(self.store.folder(&self.theme_id).join(name))
    }

    /// Splits the workspace into the page list and the [`AppContext`] the
    /// pages receive, so both can be used at the same time.
    pub fn parts<'a>(
        &'a mut self,
        notices: &'a mut Notices,
        navigate: &'a mut Option<PageId>,
    ) -> (&'a mut Vec<Box<dyn Page>>, PageId, AppContext<'a>) {
        let cx = AppContext {
            vault: &self.vault,
            store: &self.store,
            theme_id: &self.theme_id,
            theme: &mut self.theme,
            settings: &mut self.settings,
            profile: &mut self.profile,
            notices,
            navigate,
            dirty: &mut self.dirty,
        };
        (&mut self.pages, self.current, cx)
    }

    /// Writes everything marked dirty to disk. Failures become notices and
    /// the flags stay set, so the next autosave tries again.
    pub fn save_dirty(&mut self, notices: &mut Notices) {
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
