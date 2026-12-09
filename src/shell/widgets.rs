//! Small drawing helpers shared by the shell and pages. All colours and
//! sizes come from the active [`Theme`].

use crate::theme::Theme;
use crate::theme::apply::{icon_font, panel_fill, semibold};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Response, Sense, Stroke, Vec2};

/// `color` with its alpha set to `alpha` (0..1). Used for subtle highlights.
pub fn tint(color: Color32, alpha: f32) -> Color32 {
    let [r, g, b, _] = color.to_srgba_unmultiplied();
    Color32::from_rgba_unmultiplied(r, g, b, (alpha.clamp(0.0, 1.0) * 255.0) as u8)
}

/// The semi-transparent frame used for cards and the welcome bar.
pub fn card_frame(theme: &Theme) -> egui::Frame {
    egui::Frame::new()
        .fill(panel_fill(theme))
        .stroke(Stroke::new(1.0, theme.border.0))
        .corner_radius(CornerRadius::same((theme.rounding + 2.0).round() as u8))
        .inner_margin(theme.spacing * 2.0)
}

/// Text with a leading icon, e.g. for buttons: `icon_text(FOLDER_OPEN, "Open folder", 14.0)`.
///
/// The icon is drawn with the icon font and the text with the normal font.
/// (Putting both in one plain string doesn't work: Inter has its own glyphs
/// at some icon code points.) Colours are left to the widget.
pub fn icon_text(icon: &str, text: &str, size: f32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let format = |font_id| egui::TextFormat {
        font_id,
        valign: egui::Align::Center,
        ..Default::default()
    };
    job.append(icon, 0.0, format(icon_font(size)));
    job.append(
        &format!("  {text}"),
        0.0,
        format(FontId::proportional(size)),
    );
    job
}

/// The user's avatar as a circle: the picture if there is one, otherwise
/// the first letter of `name`.
pub fn avatar(
    ui: &mut egui::Ui,
    theme: &Theme,
    picture: Option<&egui::TextureHandle>,
    name: &str,
    diameter: f32,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(diameter), Sense::hover());
    avatar_at(ui, rect, theme, picture, name);
    response
}

/// Paints the avatar into `rect` (which should be square) without taking
/// up layout space. Used where the avatar overlaps other things, like the
/// profile card's banner.
pub fn avatar_at(
    ui: &egui::Ui,
    rect: egui::Rect,
    theme: &Theme,
    picture: Option<&egui::TextureHandle>,
    name: &str,
) {
    let diameter = rect.width();
    let Some(tex) = picture else {
        let letter = name
            .trim()
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_else(|| "?".into());
        let painter = ui.painter();
        painter.circle_filled(rect.center(), diameter / 2.0, tint(theme.accent.0, 0.85));
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            letter,
            semibold(diameter * 0.45),
            theme.accent_text.0,
        );
        return;
    };
    // Crop the middle square of the picture so it is never stretched.
    let [w, h] = tex.resolution_vec2().into();
    let side = w.min(h).max(1.0);
    let (u0, v0) = ((w - side) / 2.0 / w, (h - side) / 2.0 / h);
    let uv = egui::Rect::from_min_max(egui::pos2(u0, v0), egui::pos2(1.0 - u0, 1.0 - v0));
    egui::Image::from_texture(egui::load::SizedTexture::from_handle(tex))
        .uv(uv)
        .maintain_aspect_ratio(false)
        .corner_radius(CornerRadius::same((diameter / 2.0).round() as u8))
        .paint_at(ui, rect);
}

/// One sub-view row in the sidebar column (34 px, like a Discord channel):
/// icon and title, muted until hovered or selected.
pub fn view_row(
    ui: &mut egui::Ui,
    theme: &Theme,
    icon: &str,
    title: &str,
    selected: bool,
) -> Response {
    let size = Vec2::new(ui.available_width(), 34.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, title));
    let hovered = response.hovered();
    let painter = ui.painter();
    if selected || hovered {
        let alpha = if selected { 0.12 } else { 0.06 };
        painter.rect_filled(rect, CornerRadius::same(4), tint(theme.text.0, alpha));
    }
    let color = if selected || hovered {
        theme.text.0
    } else {
        theme.text_muted.0
    };
    let left = rect.left() + 10.0;
    painter.text(
        egui::pos2(left + 10.0, rect.center().y),
        Align2::CENTER_CENTER,
        icon,
        icon_font(18.0),
        color,
    );
    let font = if selected {
        semibold(theme.font_size + 1.0)
    } else {
        FontId::proportional(theme.font_size + 1.0)
    };
    painter.text(
        egui::pos2(left + 30.0, rect.center().y),
        Align2::LEFT_CENTER,
        title,
        font,
        color,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Background and text of [`side_tooltip`]: a dark bubble in every theme,
/// like Discord's.
const TOOLTIP_FILL: Color32 = Color32::from_rgb(0x11, 0x12, 0x14);
const TOOLTIP_TEXT: Color32 = Color32::from_rgb(0xf2, 0xf3, 0xf5);

/// A tooltip bubble to the right of `anchor` with a small arrow pointing at
/// it. Used by the rail, where egui's own tooltip (under the mouse) would
/// cover the neighbouring buttons.
pub fn side_tooltip(ctx: &egui::Context, anchor: egui::Rect, text: &str, theme: &Theme) {
    bubble(ctx, anchor, text, theme, false);
}

/// The same bubble as [`side_tooltip`], centred above `anchor` with the
/// arrow pointing down. Used by small icon buttons.
pub fn top_tooltip(ctx: &egui::Context, anchor: egui::Rect, text: &str, theme: &Theme) {
    bubble(ctx, anchor, text, theme, true);
}

/// Draws a tooltip bubble beside (`above == false`) or above `anchor`.
fn bubble(ctx: &egui::Context, anchor: egui::Rect, text: &str, theme: &Theme, above: bool) {
    const ARROW: f32 = 6.0;
    let id = egui::Id::unique("side_tooltip");
    let (at, pivot) = if above {
        (
            egui::pos2(anchor.center().x, anchor.top() - 6.0 - ARROW),
            Align2::CENTER_BOTTOM,
        )
    } else {
        (
            egui::pos2(anchor.right() + 8.0 + ARROW, anchor.center().y),
            Align2::LEFT_CENTER,
        )
    };
    let area = egui::Area::new(id)
        .order(egui::Order::Tooltip)
        .fixed_pos(at)
        .pivot(pivot)
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(TOOLTIP_FILL)
                .corner_radius(CornerRadius::same(6))
                .inner_margin(egui::Margin::symmetric(12, 8))
                .shadow(egui::Shadow {
                    offset: [0, 4],
                    blur: 12,
                    spread: 0,
                    color: Color32::from_black_alpha(80),
                })
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(text)
                            .font(semibold(theme.font_size + 1.0))
                            .color(TOOLTIP_TEXT),
                    );
                });
        });
    // The arrow: a small triangle on the edge that faces `anchor`.
    let rect = area.response.rect;
    let points = if above {
        let tip = rect.center_bottom();
        vec![
            tip + egui::vec2(-ARROW, 0.0),
            tip + egui::vec2(ARROW, 0.0),
            tip + egui::vec2(0.0, ARROW),
        ]
    } else {
        let left = rect.left_center();
        vec![
            left + egui::vec2(0.0, -ARROW),
            left + egui::vec2(-ARROW, 0.0),
            left + egui::vec2(0.0, ARROW),
        ]
    };
    let painter = ctx.layer_painter(area.response.layer_id);
    painter.add(egui::Shape::convex_polygon(
        points,
        TOOLTIP_FILL,
        Stroke::NONE,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::apply::ICONS;
    use eframe::egui::FontFamily;

    #[test]
    fn icon_text_uses_icon_font_for_the_icon_only() {
        let job = icon_text(egui_phosphor::regular::FOLDER_OPEN, "Open folder", 14.0);
        assert_eq!(
            job.text,
            format!("{}  Open folder", egui_phosphor::regular::FOLDER_OPEN)
        );
        assert_eq!(job.sections.len(), 2);
        assert_eq!(
            job.sections[0].format.font_id.family,
            FontFamily::Name(ICONS.into())
        );
        assert_eq!(
            job.sections[1].format.font_id.family,
            FontFamily::Proportional
        );
        assert_eq!(job.sections[1].format.font_id.size, 14.0);
    }
}
