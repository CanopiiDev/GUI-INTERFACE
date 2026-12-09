//! The user panel at the bottom of the sidebar, like Discord's: your
//! avatar, name and a short line, plus quick buttons for the light/dark
//! switch and Settings.

use crate::profile::Profile;
use crate::settings::ThemeMode;
use crate::shell::widgets::{avatar_at, tint, top_tooltip};
use crate::theme::Theme;
use crate::theme::apply::{icon_font, semibold};
use eframe::egui::{self, Align2, Rect, Sense, vec2};
use egui_phosphor::regular as icon;

/// Height of the user panel in points.
pub const USER_PANEL_HEIGHT: f32 = 52.0;

/// What the user clicked in the panel this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UserPanelEvent {
    /// The avatar/name area: open the mini profile card.
    pub open_card: bool,
    /// The sun/moon button: switch between light and dark.
    pub toggle_mode: bool,
    /// The gear button: open Settings.
    pub open_settings: bool,
}

/// The line under the name: the first line of the bio, or a hint to fill
/// in the profile when the bio is empty.
pub fn subtitle(profile: &Profile) -> String {
    profile
        .bio
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("Edit profile")
        .to_string()
}

/// Draws the panel into the bottom of the sidebar. `avatar_area` receives
/// the rectangle of the avatar-and-name button, which the profile card
/// opens above.
pub fn show(
    ui: &mut egui::Ui,
    theme: &Theme,
    profile: &Profile,
    picture: Option<&egui::TextureHandle>,
    mode: ThemeMode,
    avatar_area: &mut Rect,
) -> UserPanelEvent {
    let mut event = UserPanelEvent::default();
    let (panel, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), USER_PANEL_HEIGHT),
        Sense::hover(),
    );
    let inner = panel.shrink2(vec2(8.0, 6.0));

    // Two square buttons on the right.
    let (mode_icon, mode_tip) = match mode {
        ThemeMode::Dark => (icon::SUN, "Light theme"),
        ThemeMode::Light => (icon::MOON, "Dark theme"),
    };
    let button = |i: f32| {
        Rect::from_min_size(
            inner.right_top() + vec2(-32.0 * (i + 1.0), (inner.height() - 32.0) / 2.0),
            vec2(32.0, 32.0),
        )
    };
    if icon_button(ui, theme, button(0.0), icon::GEAR, "Settings") {
        event.open_settings = true;
    }
    if icon_button(ui, theme, button(1.0), mode_icon, mode_tip) {
        event.toggle_mode = true;
    }

    // Avatar and name: one button that opens the profile card.
    let area = Rect::from_min_max(inner.min, egui::pos2(button(1.0).left() - 4.0, inner.max.y));
    *avatar_area = area;
    let response = ui
        .interact(area, ui.scope_id().with("user-panel"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Your profile"));
    if response.hovered() {
        ui.painter()
            .rect_filled(area, 4.0, tint(theme.text.0, 0.06));
    }
    event.open_card = response.clicked();

    let name = profile.display_name();
    let face = Rect::from_center_size(
        egui::pos2(area.left() + 4.0 + 16.0, area.center().y),
        vec2(32.0, 32.0),
    );
    avatar_at(ui, face, theme, picture, name);
    let text_left = face.right() + 8.0;
    let width = (area.right() - text_left - 4.0).max(0.0);
    let painter = ui.painter_at(Rect::from_min_size(
        egui::pos2(text_left, area.top()),
        vec2(width, area.height()),
    ));
    painter.text(
        egui::pos2(text_left, area.center().y - 1.0),
        Align2::LEFT_BOTTOM,
        name,
        semibold(theme.font_size),
        theme.text.0,
    );
    painter.text(
        egui::pos2(text_left, area.center().y + 1.0),
        Align2::LEFT_TOP,
        subtitle(profile),
        egui::FontId::proportional(theme.font_size - 2.0),
        theme.text_muted.0,
    );
    event
}

/// A 32 px icon button with a tooltip above it. Returns `true` when clicked.
fn icon_button(ui: &mut egui::Ui, theme: &Theme, rect: Rect, symbol: &str, tip: &str) -> bool {
    let response = ui
        .interact(
            rect,
            ui.scope_id().with(("user-panel-button", tip)),
            Sense::click(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip));
    let hovered = response.hovered();
    if hovered {
        ui.painter()
            .rect_filled(rect, 4.0, tint(theme.text.0, 0.08));
        top_tooltip(ui.ctx(), rect, tip, theme);
    }
    let color = if hovered {
        theme.text.0
    } else {
        theme.text_muted.0
    };
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        symbol,
        icon_font(18.0),
        color,
    );
    response.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subtitle_is_first_bio_line_or_hint() {
        let mut profile = Profile {
            bio: "a\nb".into(),
            ..Profile::default()
        };
        assert_eq!(subtitle(&profile), "a");
        profile.bio = String::new();
        assert_eq!(subtitle(&profile), "Edit profile");
        // Blank lines at the start are skipped.
        profile.bio = "  \n second".into();
        assert_eq!(subtitle(&profile), "second");
    }
}
