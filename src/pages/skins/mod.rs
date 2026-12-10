//! The Skins page: a Library of your skins, the Editor and Templates.
//!
//! Skins are plain files in the vault (see `skin::store`); the editor and
//! the shading logic live in `skin`, this module only draws them.

mod canvas;
mod color;
mod editor;
mod layers;
mod library;
mod palette_panel;
mod shade_panel;

use eframe::egui;
use egui_phosphor::regular as icon;

use crate::notices::Notices;
use crate::pages::{AppContext, Page, PageId, SKIN_VIEWS, View};

pub use editor::Editor;

/// Index of the Editor in [`SKIN_VIEWS`].
pub const EDITOR_VIEW: usize = 1;
/// Index of Templates in [`SKIN_VIEWS`].
pub const TEMPLATES_VIEW: usize = 2;

/// The Skins page.
#[derive(Default)]
pub struct SkinsPage {
    pub editor: Editor,
    library: library::Library,
}

impl Page for SkinsPage {
    fn id(&self) -> PageId {
        PageId::Skins
    }
    fn title(&self) -> &str {
        "Skins"
    }
    fn icon(&self) -> &'static str {
        icon::CUBE
    }
    fn description(&self) -> &str {
        "Minecraft skin library and editor."
    }
    fn views(&self) -> &[View] {
        &SKIN_VIEWS
    }
    fn full_bleed(&self, view: usize) -> bool {
        view == EDITOR_VIEW
    }
    /// The editor needs the room: Library, Editor and Templates become tabs
    /// in the header instead.
    fn sidebar(&self) -> bool {
        false
    }
    fn save_now(&mut self, notices: &mut Notices) {
        self.editor.save_now(notices);
    }

    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut AppContext, view: usize) {
        if view == EDITOR_VIEW {
            self.editor.ui(ui, cx);
            return;
        }
        let shelf = if view == TEMPLATES_VIEW {
            library::Shelf::Templates
        } else {
            library::Shelf::Skins
        };
        self.library.ui(ui, cx, &mut self.editor, shelf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editor_is_full_bleed_library_is_not() {
        let page = SkinsPage::default();
        assert!(page.full_bleed(EDITOR_VIEW));
        assert!(!page.full_bleed(0));
        assert!(!page.full_bleed(2));
        assert_eq!(page.views()[EDITOR_VIEW].title, "Editor");
    }
}
