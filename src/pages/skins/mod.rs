//! The Skins page: a Library of your skins, the Editor and Templates.
//!
//! Skins are plain files in the vault (see `skin::store`); the editor and
//! the shading logic live in `skin`, this module only draws them.

mod canvas;
mod color;
mod editor;

use eframe::egui;
use egui_phosphor::regular as icon;

use crate::notices::Notices;
use crate::pages::{AppContext, Location, Page, PageId, SKIN_VIEWS, View};
use crate::shell::widgets::empty_message;

pub use editor::Editor;

/// Index of the Editor in [`SKIN_VIEWS`].
pub const EDITOR_VIEW: usize = 1;

/// The Skins page.
#[derive(Default)]
pub struct SkinsPage {
    pub editor: Editor,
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
    fn save_now(&mut self, notices: &mut Notices) {
        self.editor.save_now(notices);
    }

    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut AppContext, view: usize) {
        if view == EDITOR_VIEW {
            self.editor.ui(ui, cx);
            return;
        }
        let v = &SKIN_VIEWS[view.min(SKIN_VIEWS.len() - 1)];
        empty_message(ui, cx.theme, v.icon, v.title, v.topic);
        ui.vertical_centered(|ui| {
            if ui
                .button(editor::label(icon::PAINT_BRUSH, "Open the editor"))
                .clicked()
            {
                *cx.navigate = Some(Location {
                    page: PageId::Skins,
                    view: EDITOR_VIEW,
                });
            }
        });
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
