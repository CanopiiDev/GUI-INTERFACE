//! Pages: every section of Pecchi (Home, Drive, Skins, …) is a [`Page`].
//!
//! The sidebar and the Home dashboard are built from the list returned by
//! [`default_pages`], so adding a new feature means writing one `Page` and
//! adding it to that list — no shell code changes.

pub mod first_run;
pub mod home;
pub mod placeholder;
pub mod profile;
pub mod settings;

use crate::notices::Notices;
use crate::profile::Profile;
use crate::settings::VaultSettings;
use crate::theme::Theme;
use crate::theme::store::ThemeStore;
use crate::vault::Vault;
use eframe::egui;
use egui_phosphor::regular as icon;

/// Identifies a page. Used for navigation and for remembering the current page.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum PageId {
    Home,
    Drive,
    Characters,
    Images,
    Skins,
    Send,
    Settings,
    Profile,
}

/// Which kinds of data changed this frame and need saving (autosave picks
/// these up after a short pause).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Dirty {
    pub settings: bool,
    pub profile: bool,
    pub theme: bool,
}

impl Dirty {
    /// `true` if anything needs saving.
    pub fn any(&self) -> bool {
        self.settings || self.profile || self.theme
    }

    /// Adds the flags set in `other`.
    pub fn merge(&mut self, other: Dirty) {
        self.settings |= other.settings;
        self.profile |= other.profile;
        self.theme |= other.theme;
    }
}

/// Something a page asks the app to do that needs more than the page can
/// reach (e.g. switching the active theme). Carried out after the frame.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// Save the current theme as a new theme with this name and use it.
    SaveThemeAs(String),
    /// Same as `SaveThemeAs("<name> copy")`.
    DuplicateTheme,
    /// Put a built-in theme back to its original values.
    ResetTheme,
}

/// Everything a page may read or change. Handed to every page each frame.
pub struct AppContext<'a> {
    /// The open vault (paths only).
    pub vault: &'a Vault,
    /// The vault's theme folders.
    pub store: &'a ThemeStore,
    /// Id (folder name) of the theme currently shown.
    pub theme_id: &'a str,
    /// The theme currently shown. Pages may edit it (then set `dirty.theme`).
    pub theme: &'a mut Theme,
    /// Per-vault settings (light/dark mode and theme choice).
    pub settings: &'a mut VaultSettings,
    /// The local profile.
    pub profile: &'a mut Profile,
    /// Where to post "Couldn't save …"-style messages.
    pub notices: &'a mut Notices,
    /// Set this to switch to another page after the current frame.
    pub navigate: &'a mut Option<PageId>,
    /// Mark what changed, so it gets saved.
    pub dirty: &'a mut Dirty,
    /// Requests for the app, carried out after this frame.
    pub actions: &'a mut Vec<Action>,
    /// The avatar picture, if the profile has one and it loaded.
    pub avatar: Option<&'a egui::TextureHandle>,
}

/// One section of the app.
pub trait Page {
    /// Unique id of this page.
    fn id(&self) -> PageId;
    /// Name shown in the sidebar and as the page heading.
    fn title(&self) -> &str;
    /// Phosphor icon character shown next to the title.
    fn icon(&self) -> &'static str;
    /// Whether the page is listed in the sidebar's main list. Settings and
    /// Profile are reached from the bottom of the sidebar instead.
    fn in_sidebar(&self) -> bool {
        true
    }
    /// Draws the page's content.
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut AppContext);
    /// Position of this page's card on the Home dashboard, or `None` for no card.
    fn home_card_rank(&self) -> Option<u32> {
        None
    }
    /// Draws this page's Home dashboard card (only called when
    /// [`Page::home_card_rank`] is `Some`).
    fn home_card(&mut self, _ui: &mut egui::Ui, _cx: &mut AppContext) {}
}

/// Indices into `pages` of the pages that have a Home card, in card order.
pub fn home_card_order(pages: &[Box<dyn Page>]) -> Vec<usize> {
    let mut ranked: Vec<(u32, usize)> = pages
        .iter()
        .enumerate()
        .filter_map(|(i, p)| p.home_card_rank().map(|r| (r, i)))
        .collect();
    ranked.sort();
    ranked.into_iter().map(|(_, i)| i).collect()
}

/// All pages, in sidebar order. Home must stay first.
pub fn default_pages() -> Vec<Box<dyn Page>> {
    use placeholder::PlaceholderPage as P;
    vec![
        Box::new(home::HomePage::default()),
        Box::new(P::new(PageId::Drive, "Drive", icon::FILE_TEXT).with_card(
            0,
            "Recent files",
            "Nothing here yet. Your documents, spreadsheets and linked notes will show up here.",
        )),
        Box::new(
            P::new(PageId::Characters, "Characters", icon::USER).with_card(
                1,
                "Characters",
                "No characters yet. Your own wiki of characters is coming soon.",
            ),
        ),
        Box::new(P::new(PageId::Images, "Images", icon::IMAGE).with_card(
            3,
            "New screenshots",
            "No screenshots yet. Minecraft screenshots (Lunar Client and others) will appear here.",
        )),
        Box::new(P::new(PageId::Skins, "Skins", icon::CUBE).with_card(
            4,
            "Skin library",
            "No skins yet. The skin editor and 3D library are coming soon.",
        )),
        Box::new(
            P::new(PageId::Send, "Send", icon::PAPER_PLANE_TILT).with_card(
                2,
                "PCs on this network",
                "Sending files between your PCs is coming soon.",
            ),
        ),
        Box::new(settings::SettingsPage::default()),
        Box::new(profile::ProfilePage),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn default_pages_have_unique_ids() {
        let pages = default_pages();
        let ids: HashSet<PageId> = pages.iter().map(|p| p.id()).collect();
        assert_eq!(ids.len(), pages.len());
        assert_eq!(pages[0].id(), PageId::Home);
    }

    #[test]
    fn sidebar_pages_in_order() {
        let ids: Vec<PageId> = default_pages()
            .iter()
            .filter(|p| p.in_sidebar())
            .map(|p| p.id())
            .collect();
        assert_eq!(
            ids,
            [
                PageId::Home,
                PageId::Drive,
                PageId::Characters,
                PageId::Images,
                PageId::Skins,
                PageId::Send
            ]
        );
    }

    #[test]
    fn home_cards_in_mockup_order() {
        let pages = default_pages();
        let ids: Vec<PageId> = home_card_order(&pages)
            .into_iter()
            .map(|i| pages[i].id())
            .collect();
        assert_eq!(
            ids,
            [
                PageId::Drive,
                PageId::Characters,
                PageId::Send,
                PageId::Images,
                PageId::Skins
            ]
        );
    }
}
