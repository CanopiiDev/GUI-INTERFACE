//! The sidebar column next to the rail: the current page's name and its
//! sub-views, like the channel list of a Discord server. The user panel is
//! pinned below it (see [`crate::shell::user_panel`]).

use crate::pages::Page;
use crate::shell::widgets::view_row;
use crate::theme::apply::semibold;
use crate::theme::{Theme, mix};
use eframe::egui::{self, Align2, Color32, Sense, vec2};

/// Fixed width of the sidebar column in points.
pub const SIDEBAR_WIDTH: f32 = 240.0;

/// Height of the header with the page name (same as the main header).
pub const HEADER_HEIGHT: f32 = 48.0;

/// Draws the sidebar for `page`, with `current_view` highlighted. Returns
/// the view that was clicked, if any.
pub fn show(
    ui: &mut egui::Ui,
    theme: &Theme,
    page: &dyn Page,
    current_view: usize,
) -> Option<usize> {
    // Header: the page name, with a thin shadow line under it.
    let (header, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), HEADER_HEIGHT), Sense::hover());
    response.on_hover_text(page.description());
    let painter = ui.painter();
    painter.text(
        header.left_center() + vec2(16.0, 0.0),
        Align2::LEFT_CENTER,
        page.title(),
        semibold(theme.font_size + 2.0),
        theme.text.0,
    );
    let line =
        egui::Rect::from_min_max(header.left_bottom() - vec2(0.0, 1.0), header.right_bottom());
    painter.rect_filled(line, 0.0, mix(theme.sidebar_color(), Color32::BLACK, 0.35));

    // The views, under a small uppercase label like Discord's categories.
    let mut clicked = None;
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(8, 0))
        .show(ui, |ui| {
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("BROWSE")
                        .font(semibold(theme.font_size - 2.0))
                        .color(theme.text_muted.0),
                );
            });
            ui.add_space(4.0);
            ui.spacing_mut().item_spacing.y = 2.0;
            for (i, view) in page.views().iter().enumerate() {
                if view_row(ui, theme, view.icon, view.title, i == current_view).clicked() {
                    clicked = Some(i);
                }
            }
        });
    clicked
}
