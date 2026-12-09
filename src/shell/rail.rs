//! The icon rail on the far left, like Discord's server list: Home (the
//! Pecchi mark) on top, a short divider, then one round button per page.
//!
//! A button is a circle that turns into a rounded square and fills with the
//! accent colour when hovered or selected. A small pill on the left edge
//! shows the state: short on hover, tall when selected.

use crate::pages::{Page, PageId};
use crate::shell::logo;
use crate::shell::widgets::side_tooltip;
use crate::theme::apply::icon_font;
use crate::theme::{Theme, mix};
use eframe::egui::{self, Align2, Color32, CornerRadius, Rect, Sense, pos2, vec2};

/// Width of the rail in points (same as Discord's server list).
pub const RAIL_WIDTH: f32 = 72.0;

/// Size of one button.
const BUTTON: f32 = 48.0;
/// Space between buttons.
const GAP: f32 = 8.0;
/// Corner radius of a button at rest (a circle) and when active.
const ROUND: f32 = BUTTON / 2.0;
const SQUARE: f32 = 16.0;
/// How long the hover/selection animations take, in seconds.
const ANIM: f32 = 0.15;
/// Width of the state pill on the left edge.
const PILL_WIDTH: f32 = 4.0;

/// Height of the state pill for a hover amount and a selection amount (each
/// 0..1 while animating): 40 when selected, 20 on hover, 0 otherwise.
pub fn pill_height(hover: f32, selected: f32) -> f32 {
    (40.0 * selected).max(20.0 * hover)
}

/// Draws the rail into `ui` (the rail panel). Returns the page that was
/// clicked, if any.
pub fn show(
    ui: &mut egui::Ui,
    theme: &Theme,
    pages: &[Box<dyn Page>],
    current: PageId,
) -> Option<PageId> {
    let mut clicked = None;
    ui.add_space(12.0);
    for (i, page) in pages.iter().enumerate() {
        let selected = page.id() == current;
        if button(ui, theme, page.as_ref(), selected, i == 0) {
            clicked = Some(page.id());
        }
        if i == 0 {
            divider(ui, theme);
        } else {
            ui.add_space(GAP);
        }
    }
    clicked
}

/// The short line under Home.
fn divider(ui: &mut egui::Ui, theme: &Theme) {
    let (row, _) =
        ui.allocate_exact_size(vec2(ui.available_width(), 2.0 + GAP * 2.0), Sense::hover());
    let line = Rect::from_center_size(row.center(), vec2(32.0, 2.0));
    ui.painter()
        .rect_filled(line, 1.0, mix(theme.rail_color(), theme.text.0, 0.12));
}

/// One rail button. `home` draws the Pecchi mark instead of the page icon.
/// Returns `true` when clicked.
fn button(ui: &mut egui::Ui, theme: &Theme, page: &dyn Page, selected: bool, home: bool) -> bool {
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), BUTTON), Sense::hover());
    let rect = Rect::from_center_size(row.center(), vec2(BUTTON, BUTTON));
    let id = ui.scope_id().with(("rail", page.id()));
    let response = ui
        .interact(rect, id, Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, true, selected, page.title())
    });
    let hovered = response.hovered();

    // Animations repaint only while they run, so an idle rail costs nothing.
    let ctx = ui.ctx();
    let hover = ctx.animate_bool_with_time(id.with("hover"), hovered, ANIM);
    let chosen = ctx.animate_bool_with_time(id.with("selected"), selected, ANIM);
    let active = hover.max(chosen);

    let painter = ui.painter();
    let radius = ROUND + (SQUARE - ROUND) * active;
    let fill = mix(theme.sidebar_color(), theme.accent.0, active);
    painter.rect_filled(rect, CornerRadius::same(radius.round() as u8), fill);
    let fg = mix(
        if home { theme.accent.0 } else { theme.text.0 },
        theme.accent_text.0,
        active,
    );
    if home {
        logo::paint_mark(painter, rect, Color32::TRANSPARENT, fg);
    } else {
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            page.icon(),
            icon_font(22.0),
            fg,
        );
    }

    // The pill hugs the window's left edge; half of it is off-screen so
    // only its rounded right side shows.
    let height = pill_height(hover, chosen);
    if height > 0.0 {
        let left = ui.max_rect().left();
        let pill =
            Rect::from_center_size(pos2(left, rect.center().y), vec2(PILL_WIDTH * 2.0, height));
        painter.rect_filled(pill, PILL_WIDTH, theme.text.0);
    }

    if hovered {
        side_tooltip(ctx, rect, page.title(), theme);
    }
    response.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pill_height_states() {
        assert_eq!(pill_height(0.0, 0.0), 0.0);
        assert_eq!(pill_height(1.0, 0.0), 20.0);
        assert_eq!(pill_height(0.0, 1.0), 40.0);
        assert_eq!(pill_height(1.0, 1.0), 40.0);
    }
}
