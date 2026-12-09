//! The sidebar column next to the rail: the current page's name and its
//! sub-views, like the channel list of a Discord server.

use crate::pages::Page;
use crate::shell::widgets::nav_item;
use crate::theme::Theme;
use crate::theme::apply::semibold;
use eframe::egui::{self, RichText};

/// Fixed width of the sidebar column in points.
pub const SIDEBAR_WIDTH: f32 = 240.0;

/// Draws the sidebar for `page`, with `view` highlighted. Returns the view
/// that was clicked, if any.
pub fn show(ui: &mut egui::Ui, theme: &Theme, page: &dyn Page, view: usize) -> Option<usize> {
    let mut clicked = None;
    ui.spacing_mut().item_spacing.y = 2.0;
    ui.label(RichText::new(page.title()).font(semibold(theme.font_size + 2.0)));
    ui.label(
        RichText::new(page.description())
            .small()
            .color(theme.text_muted.0),
    );
    ui.add_space(12.0);
    for (i, v) in page.views().iter().enumerate() {
        if nav_item(ui, theme, v.icon, v.title, i == view).clicked() {
            clicked = Some(i);
        }
    }
    clicked
}
