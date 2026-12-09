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

/// Corner radius from the theme.
pub fn radius(theme: &Theme) -> CornerRadius {
    CornerRadius::same(theme.rounding.round() as u8)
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

/// One row in the sidebar: icon + label, highlighted when `selected`.
pub fn nav_item(
    ui: &mut egui::Ui,
    theme: &Theme,
    icon: &str,
    label: &str,
    selected: bool,
) -> Response {
    let size = Vec2::new(ui.available_width(), 40.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    // Tell screen readers what this is.
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, label));

    if ui.is_rect_visible(rect) {
        let bg = if selected {
            tint(theme.text.0, 0.14)
        } else if response.hovered() {
            tint(theme.text.0, 0.07)
        } else {
            Color32::TRANSPARENT
        };
        let painter = ui.painter();
        painter.rect_filled(rect, radius(theme), bg);
        let color = if selected {
            theme.text.0
        } else {
            theme.text_muted.0
        };
        let left = rect.left_center();
        painter.text(
            left + egui::vec2(12.0, 0.0),
            Align2::LEFT_CENTER,
            icon,
            icon_font(18.0),
            color,
        );
        let font = if selected {
            semibold(theme.font_size)
        } else {
            FontId::proportional(theme.font_size)
        };
        painter.text(
            left + egui::vec2(40.0, 0.0),
            Align2::LEFT_CENTER,
            label,
            font,
            color,
        );
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A round avatar placeholder showing the first letter of `name`.
pub fn initial_avatar(ui: &mut egui::Ui, theme: &Theme, name: &str, diameter: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(diameter), Sense::hover());
    let letter = name
        .trim()
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".into());
    let painter = ui.painter();
    painter.circle_filled(rect.center(), diameter / 2.0, tint(theme.text.0, 0.25));
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        letter,
        semibold(diameter * 0.45),
        theme.text.0,
    );
    response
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
    let Some(tex) = picture else {
        return initial_avatar(ui, theme, name, diameter);
    };
    // Crop the middle square of the picture so it is never stretched.
    let [w, h] = tex.resolution_vec2().into();
    let side = w.min(h).max(1.0);
    let (u0, v0) = ((w - side) / 2.0 / w, (h - side) / 2.0 / h);
    let uv = egui::Rect::from_min_max(egui::pos2(u0, v0), egui::pos2(1.0 - u0, 1.0 - v0));
    ui.add(
        egui::Image::from_texture(egui::load::SizedTexture::from_handle(tex))
            .uv(uv)
            .fit_to_exact_size(Vec2::splat(diameter))
            .maintain_aspect_ratio(false)
            .corner_radius(CornerRadius::same((diameter / 2.0).round() as u8)),
    )
}

/// Background and text of [`side_tooltip`]: a dark bubble in every theme,
/// like Discord's.
const TOOLTIP_FILL: Color32 = Color32::from_rgb(0x11, 0x12, 0x14);
const TOOLTIP_TEXT: Color32 = Color32::from_rgb(0xf2, 0xf3, 0xf5);

/// A tooltip bubble to the right of `anchor` with a small arrow pointing at
/// it. Used by the rail, where egui's own tooltip (under the mouse) would
/// cover the neighbouring buttons.
pub fn side_tooltip(ctx: &egui::Context, anchor: egui::Rect, text: &str, theme: &Theme) {
    const ARROW: f32 = 6.0;
    let id = egui::Id::unique("side_tooltip");
    let at = egui::pos2(anchor.right() + 8.0 + ARROW, anchor.center().y);
    let area = egui::Area::new(id)
        .order(egui::Order::Tooltip)
        .fixed_pos(at)
        .pivot(Align2::LEFT_CENTER)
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
    // The arrow: a small triangle on the bubble's left edge.
    let left = area.response.rect.left_center();
    let painter = ctx.layer_painter(area.response.layer_id);
    painter.add(egui::Shape::convex_polygon(
        vec![
            left + egui::vec2(0.0, -ARROW),
            left + egui::vec2(-ARROW, 0.0),
            left + egui::vec2(0.0, ARROW),
        ],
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
