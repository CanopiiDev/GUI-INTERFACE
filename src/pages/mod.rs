//! Pages: every section of Pecchi (Home, Drive, Skins, …) is a [`Page`].
//!
//! The icon rail, the sidebar and the Home dashboard are built from the list
//! returned by [`default_pages`], so adding a new feature means writing one
//! `Page` and adding it to that list — no shell code changes.
//!
//! Each page has a few sub-views (Drive: "All files", "Recent", …) shown in
//! the sidebar column, like the channels of a Discord server.

pub mod first_run;
pub mod home;
pub mod placeholder;
// Settings and the profile editor are not pages any more: Task 7 of the
// Discord-style shell plan shows them in the full-screen settings overlay.
#[allow(dead_code)]
pub mod profile;
#[allow(dead_code)]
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
}

/// One sub-view of a page, listed in the sidebar column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct View {
    /// Name in the sidebar and the header, e.g. "Recent".
    pub title: &'static str,
    /// Phosphor icon character shown before the title.
    pub icon: &'static str,
    /// One line under the header saying what this view is for.
    pub topic: &'static str,
}

/// Where the user is: a page and one of its sub-views (an index into
/// [`Page::views`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Location {
    pub page: PageId,
    pub view: usize,
}

impl Location {
    /// The first view of `page`.
    pub fn page(page: PageId) -> Self {
        Self { page, view: 0 }
    }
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
    /// Set this to go to another page or view after the current frame.
    pub navigate: &'a mut Option<Location>,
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
    /// Name shown in the rail tooltip and at the top of the sidebar.
    fn title(&self) -> &str;
    /// Phosphor icon character shown in the rail.
    fn icon(&self) -> &'static str;
    /// A short line about the page, for cards and the quick switcher.
    fn description(&self) -> &str;
    /// The page's sub-views, in sidebar order. Every page should have at
    /// least one.
    fn views(&self) -> &[View] {
        &[]
    }
    /// Draws the content of sub-view `view` (an index into [`Page::views`]).
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut AppContext, view: usize);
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

/// Drive's sub-views.
const DRIVE_VIEWS: [View; 4] = [
    View {
        title: "All files",
        icon: icon::FILES,
        topic: "Every document, spreadsheet and note in your vault.",
    },
    View {
        title: "Recent",
        icon: icon::CLOCK_COUNTER_CLOCKWISE,
        topic: "Files you opened or changed lately.",
    },
    View {
        title: "Starred",
        icon: icon::STAR,
        topic: "Files you starred to keep close.",
    },
    View {
        title: "Trash",
        icon: icon::TRASH,
        topic: "Deleted files wait here before they are gone for good.",
    },
];

/// Characters' sub-views.
const CHARACTER_VIEWS: [View; 2] = [
    View {
        title: "All characters",
        icon: icon::USERS,
        topic: "Your own wiki of characters.",
    },
    View {
        title: "Groups",
        icon: icon::USERS_THREE,
        topic: "Families, teams and factions your characters belong to.",
    },
];

/// Images' sub-views.
const IMAGE_VIEWS: [View; 3] = [
    View {
        title: "All images",
        icon: icon::IMAGES,
        topic: "Every picture in your vault.",
    },
    View {
        title: "Minecraft screenshots",
        icon: icon::CAMERA,
        topic: "Screenshots from Minecraft, Lunar Client and other launchers.",
    },
    View {
        title: "Albums",
        icon: icon::STACK,
        topic: "Pictures grouped the way you like.",
    },
];

/// Skins' sub-views.
const SKIN_VIEWS: [View; 3] = [
    View {
        title: "Library",
        icon: icon::GRID_FOUR,
        topic: "Your Minecraft skins, shown in 3D.",
    },
    View {
        title: "Editor",
        icon: icon::PAINT_BRUSH,
        topic: "Paint skins with layers and auto-shading.",
    },
    View {
        title: "Templates",
        icon: icon::BOOKS,
        topic: "Starting points for new skins.",
    },
];

/// Send's sub-views.
const SEND_VIEWS: [View; 3] = [
    View {
        title: "Nearby PCs",
        icon: icon::DESKTOP,
        topic: "PCs on your network running Pecchi. No cloud, no server.",
    },
    View {
        title: "Received",
        icon: icon::TRAY_ARROW_DOWN,
        topic: "Files other PCs sent to you.",
    },
    View {
        title: "Sent",
        icon: icon::PAPER_PLANE_RIGHT,
        topic: "Files you sent to other PCs.",
    },
];

/// All pages, in rail order. Home must stay first.
pub fn default_pages() -> Vec<Box<dyn Page>> {
    use placeholder::PlaceholderPage as P;
    vec![
        Box::new(home::HomePage::default()),
        Box::new(
            P::new(
                PageId::Drive,
                "Drive",
                icon::FILE_TEXT,
                "Documents, spreadsheets and linked notes.",
                &DRIVE_VIEWS,
            )
            .with_card(
                0,
                "Recent files",
                "Nothing here yet. Your documents, spreadsheets and linked notes will show up here.",
            ),
        ),
        Box::new(
            P::new(
                PageId::Characters,
                "Characters",
                icon::USER,
                "A wiki for your characters.",
                &CHARACTER_VIEWS,
            )
            .with_card(
                1,
                "Characters",
                "No characters yet. Your own wiki of characters is coming soon.",
            ),
        ),
        Box::new(
            P::new(
                PageId::Images,
                "Images",
                icon::IMAGE,
                "Your picture library and Minecraft screenshots.",
                &IMAGE_VIEWS,
            )
            .with_card(
                3,
                "New screenshots",
                "No screenshots yet. Minecraft screenshots (Lunar Client and others) will appear here.",
            ),
        ),
        Box::new(
            P::new(
                PageId::Skins,
                "Skins",
                icon::CUBE,
                "Minecraft skin library and editor.",
                &SKIN_VIEWS,
            )
            .with_card(
                4,
                "Skin library",
                "No skins yet. The skin editor and 3D library are coming soon.",
            ),
        ),
        Box::new(
            P::new(
                PageId::Send,
                "Send",
                icon::PAPER_PLANE_TILT,
                "Send files between your PCs over the local network.",
                &SEND_VIEWS,
            )
            .with_card(
                2,
                "PCs on this network",
                "Sending files between your PCs is coming soon.",
            ),
        ),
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
    fn default_pages_order() {
        let ids: Vec<PageId> = default_pages().iter().map(|p| p.id()).collect();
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
    fn every_page_has_views() {
        for page in default_pages() {
            assert!(!page.views().is_empty(), "{} has no views", page.title());
            assert!(
                !page.description().is_empty(),
                "{} has no description",
                page.title()
            );
            for view in page.views() {
                assert!(!view.title.is_empty() && !view.topic.is_empty());
            }
        }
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
