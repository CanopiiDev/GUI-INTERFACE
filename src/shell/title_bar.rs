//! Pecchi's own title bar (the window is frameless, like Discord's): the
//! mark and name on the left, where you are in the middle, and minimise /
//! maximise / close on the right. Plus resize handles on the window edges,
//! which a frameless window doesn't get from the OS on every platform.

use crate::shell::logo;
use crate::shell::widgets::tint;
use crate::theme::Theme;
use crate::theme::apply::{icon_font, semibold};
use eframe::egui::{
    self, Align2, Color32, CursorIcon, FontId, Pos2, Rect, ResizeDirection, Sense, ViewportCommand,
    vec2,
};
use egui_phosphor::regular as icon;

/// Width of each window button (minimise, maximise, close).
const BUTTON_WIDTH: f32 = 46.0;

/// Height of the title bar in points.
pub const TITLE_BAR_HEIGHT: f32 = 32.0;

/// Width of the invisible resize band along the window edges, in points.
pub const RESIZE_GRIP: f32 = 6.0;

/// Draws the title bar into `ui` (a top panel of [`TITLE_BAR_HEIGHT`]).
pub fn show(ui: &mut egui::Ui, theme: &Theme, location: &str) {
    let bar = ui.max_rect();
    let maximized = ui.input(|i| i.viewport().maximized.unwrap_or(false));

    // The whole bar is a drag handle; the buttons drawn later sit on top.
    let drag = ui.interact(
        bar,
        ui.scope_id().with("title-drag"),
        Sense::click_and_drag(),
    );
    if drag.double_clicked() {
        ui.ctx()
            .send_viewport_cmd(ViewportCommand::Maximized(!maximized));
    } else if drag.drag_started_by(egui::PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }

    let painter = ui.painter();
    let mark = Rect::from_center_size(bar.left_center() + vec2(20.0, 0.0), vec2(18.0, 18.0));
    logo::paint_mark(painter, mark, theme.accent.0, theme.accent_text.0);
    painter.text(
        mark.right_center() + vec2(8.0, 0.0),
        Align2::LEFT_CENTER,
        "Pecchi",
        semibold(13.0),
        theme.text_muted.0,
    );
    painter.text(
        bar.center(),
        Align2::CENTER_CENTER,
        location,
        FontId::proportional(12.5),
        theme.text_muted.0,
    );

    // Window buttons, right to left.
    let mut right = bar.right();
    let mut button = |glyph: &str, hint: &str, danger: bool| {
        let rect = Rect::from_min_max(
            egui::pos2(right - BUTTON_WIDTH, bar.top()),
            egui::pos2(right, bar.bottom()),
        );
        right -= BUTTON_WIDTH;
        let response = ui.interact(rect, ui.scope_id().with(hint), Sense::click());
        let (bg, fg) = match (response.hovered(), danger) {
            (true, true) => (theme.danger_color(), Color32::WHITE),
            (true, false) => (tint(theme.text.0, 0.08), theme.text.0),
            _ => (Color32::TRANSPARENT, theme.text_muted.0),
        };
        ui.painter().rect_filled(rect, 0.0, bg);
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            glyph,
            icon_font(15.0),
            fg,
        );
        response.on_hover_text(hint).clicked()
    };
    if button(icon::X, "Close", true) {
        ui.ctx().send_viewport_cmd(ViewportCommand::Close);
    }
    let (glyph, hint) = if maximized {
        (icon::COPY, "Restore")
    } else {
        (icon::SQUARE, "Maximise")
    };
    if button(glyph, hint, false) {
        ui.ctx()
            .send_viewport_cmd(ViewportCommand::Maximized(!maximized));
    }
    if button(icon::MINUS, "Minimise", false) {
        ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true));
    }
}

/// Room kept free on the right of the main scroll area, so its scroll bar
/// isn't under the band where a press resizes the window. With the system
/// title bar the OS does the resizing outside the window, so none is kept.
pub fn scroll_margin(custom_frame: bool) -> f32 {
    if custom_frame { RESIZE_GRIP } else { 0.0 }
}

/// Which edge or corner of `window` the point `pos` is on, within `grip`
/// points; `None` when it is inside.
pub fn resize_direction(window: Rect, pos: Pos2, grip: f32) -> Option<ResizeDirection> {
    if !window.contains(pos) {
        return None;
    }
    let west = pos.x - window.left() < grip;
    let east = window.right() - pos.x < grip;
    let north = pos.y - window.top() < grip;
    let south = window.bottom() - pos.y < grip;
    use ResizeDirection as D;
    match (north, south, west, east) {
        (true, _, true, _) => Some(D::NorthWest),
        (true, _, _, true) => Some(D::NorthEast),
        (_, true, true, _) => Some(D::SouthWest),
        (_, true, _, true) => Some(D::SouthEast),
        (true, ..) => Some(D::North),
        (_, true, ..) => Some(D::South),
        (_, _, true, _) => Some(D::West),
        (_, _, _, true) => Some(D::East),
        _ => None,
    }
}

/// The mouse cursor that shows resizing in direction `dir`.
fn cursor_for(dir: ResizeDirection) -> CursorIcon {
    use ResizeDirection as D;
    match dir {
        D::North => CursorIcon::ResizeNorth,
        D::South => CursorIcon::ResizeSouth,
        D::East => CursorIcon::ResizeEast,
        D::West => CursorIcon::ResizeWest,
        D::NorthEast => CursorIcon::ResizeNorthEast,
        D::NorthWest => CursorIcon::ResizeNorthWest,
        D::SouthEast => CursorIcon::ResizeSouthEast,
        D::SouthWest => CursorIcon::ResizeSouthWest,
    }
}

/// Shows a resize cursor near the window edges and starts an OS resize when
/// the primary button is pressed there. Does nothing while maximised.
pub fn resize_edges(ctx: &egui::Context) {
    let (maximized, fullscreen, pos, pressed) = ctx.input(|i| {
        (
            i.viewport().maximized.unwrap_or(false),
            i.viewport().fullscreen.unwrap_or(false),
            i.pointer.hover_pos(),
            i.pointer.primary_pressed(),
        )
    });
    if maximized || fullscreen {
        return;
    }
    let Some(dir) = pos.and_then(|p| resize_direction(ctx.content_rect(), p, RESIZE_GRIP)) else {
        return;
    };
    ctx.set_cursor_icon(cursor_for(dir));
    if pressed {
        ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::pos2;

    #[test]
    fn resize_direction_corners_and_edges() {
        let w = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(1000.0, 800.0));
        let at = |x, y| resize_direction(w, pos2(x, y), 6.0);
        assert_eq!(at(2.0, 2.0), Some(ResizeDirection::NorthWest));
        assert_eq!(at(998.0, 2.0), Some(ResizeDirection::NorthEast));
        assert_eq!(at(2.0, 798.0), Some(ResizeDirection::SouthWest));
        assert_eq!(at(998.0, 798.0), Some(ResizeDirection::SouthEast));
        assert_eq!(at(500.0, 798.0), Some(ResizeDirection::South));
        assert_eq!(at(500.0, 1.0), Some(ResizeDirection::North));
        assert_eq!(at(998.0, 400.0), Some(ResizeDirection::East));
        assert_eq!(at(3.0, 400.0), Some(ResizeDirection::West));
        assert_eq!(at(500.0, 400.0), None);
        assert_eq!(at(7.0, 400.0), None);
    }

    #[test]
    fn main_scrollbar_is_clear_of_the_resize_band() {
        let w = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(1280.0, 800.0));
        // The rightmost point of the scroll bar, half-way down the window.
        let bar_edge = pos2(w.right() - scroll_margin(true) - 0.5, 400.0);
        assert_eq!(resize_direction(w, bar_edge, RESIZE_GRIP), None);
        // With the system title bar the OS resizes, so no room is kept.
        assert_eq!(scroll_margin(false), 0.0);
    }
}
