//! Small drawing helpers shared by the shell and pages. All colours and
//! sizes come from the active [`Theme`].

use crate::theme::Theme;
use crate::theme::apply::{icon_font, semibold};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Response, Sense, Stroke, Vec2};

/// `color` with its alpha set to `alpha` (0..1). Used for subtle highlights.
pub fn tint(color: Color32, alpha: f32) -> Color32 {
    let [r, g, b, _] = color.to_srgba_unmultiplied();
    Color32::from_rgba_unmultiplied(r, g, b, (alpha.clamp(0.0, 1.0) * 255.0) as u8)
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

/// A key cap like `Ctrl` or `K`, for keyboard shortcut hints.
pub fn kbd(ui: &mut egui::Ui, theme: &Theme, key: &str) -> Response {
    let width = kbd_width(ui.painter(), theme, key);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 18.0), Sense::hover());
    paint_kbd(ui.painter(), theme, key, rect.right_center());
    response
}

/// Font of the key caps.
fn kbd_font(theme: &Theme) -> FontId {
    FontId::proportional(theme.font_size - 3.0)
}

/// Width of the key cap for `key`.
fn kbd_width(painter: &egui::Painter, theme: &Theme, key: &str) -> f32 {
    let galley = painter.layout_no_wrap(key.to_string(), kbd_font(theme), theme.text_muted.0);
    (galley.size().x + 10.0).max(18.0)
}

/// Paints a key cap whose right edge is centred on `right` (for rows of
/// caps laid out right to left). Returns its rectangle.
pub fn paint_kbd(
    painter: &egui::Painter,
    theme: &Theme,
    key: &str,
    right: egui::Pos2,
) -> egui::Rect {
    let width = kbd_width(painter, theme, key);
    let rect = egui::Rect::from_min_max(
        egui::pos2(right.x - width, right.y - 9.0),
        egui::pos2(right.x, right.y + 9.0),
    );
    painter.rect_filled(rect, CornerRadius::same(4), tint(theme.text.0, 0.08));
    painter.rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(1.0, tint(theme.text.0, 0.12)),
        egui::StrokeKind::Inside,
    );
    let galley = painter.layout_no_wrap(key.to_string(), kbd_font(theme), theme.text_muted.0);
    painter.galley(
        rect.center() - galley.size() / 2.0,
        galley,
        theme.text_muted.0,
    );
    rect
}

/// A rounded square with a soft accent tint and `icon` in the accent
/// colour, used on cards and tiles.
pub fn icon_chip(ui: &mut egui::Ui, theme: &Theme, icon: &str, size: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        CornerRadius::same((size * 0.28).round() as u8),
        tint(theme.accent.0, 0.16),
    );
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        icon,
        icon_font(size * 0.55),
        theme.accent.0,
    );
    response
}

/// The "nothing here yet" picture for a view: a big soft circle with the
/// icon and a few decorative dots, a title, a line of text and a disabled
/// "Coming soon" button.
pub fn empty_state(ui: &mut egui::Ui, theme: &Theme, icon: &str, title: &str, text: &str) {
    empty_message(ui, theme, icon, title, text);
    ui.vertical_centered(|ui| {
        ui.add_enabled(
            false,
            egui::Button::new(icon_text(
                egui_phosphor::regular::LOCK_SIMPLE,
                "Coming soon",
                theme.font_size,
            )),
        );
    });
}

/// The same picture, title and text as [`empty_state`], without the
/// "Coming soon" button (for views that work but have nothing to show).
pub fn empty_message(ui: &mut egui::Ui, theme: &Theme, icon: &str, title: &str, text: &str) {
    ui.vertical_centered(|ui| {
        ui.add_space(48.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(120.0), Sense::hover());
        let painter = ui.painter();
        let c = rect.center();
        painter.circle_filled(c, 60.0, tint(theme.accent.0, 0.10));
        painter.circle_filled(c, 44.0, tint(theme.accent.0, 0.10));
        // Three small dots around the circle, for a bit of life.
        for (offset, r, alpha) in [
            (Vec2::new(58.0, -40.0), 5.0, 0.55),
            (Vec2::new(-62.0, 22.0), 4.0, 0.35),
            (Vec2::new(40.0, 56.0), 3.0, 0.45),
        ] {
            painter.circle_filled(c + offset, r, tint(theme.accent.0, alpha));
        }
        painter.text(
            c,
            Align2::CENTER_CENTER,
            icon,
            icon_font(48.0),
            theme.accent.0,
        );
        ui.add_space(20.0);
        ui.label(egui::RichText::new(title).font(semibold(20.0)));
        ui.add_space(4.0);
        ui.set_max_width(420.0);
        ui.label(egui::RichText::new(text).color(theme.text_muted.0));
        ui.add_space(16.0);
    });
}

/// An on/off switch (40×24) with a sliding knob: accent when on, muted
/// when off. Clicking flips `on` and marks the response changed.
pub fn toggle_switch(ui: &mut egui::Ui, theme: &Theme, on: &mut bool) -> Response {
    let (rect, mut response) = ui.allocate_exact_size(Vec2::new(40.0, 24.0), Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, ui.is_enabled(), *on, ""));
    let t = ui.ctx().animate_bool_with_time(response.id, *on, 0.15);
    let off_color = tint(theme.text_muted.0, 0.45);
    let track = crate::theme::mix(off_color, theme.accent.0, t);
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(12), track);
    let x = egui::lerp(rect.left() + 12.0..=rect.right() - 12.0, t);
    painter.circle_filled(egui::pos2(x, rect.center().y), 9.0, Color32::WHITE);
    if ui.is_enabled() {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

/// A 64×1 white texture whose alpha fades from 1 to 0 left to right. Tint it
/// to draw a colour fading out. Made once and kept in egui's memory.
pub fn fade_texture(ctx: &egui::Context) -> egui::TextureHandle {
    let id = egui::Id::unique("home-fade");
    if let Some(tex) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return tex;
    }
    let pixels = (0..64)
        .map(|i| {
            let a = 1.0 - i as f32 / 63.0;
            Color32::from_white_alpha((a * a * 255.0) as u8)
        })
        .collect();
    let image = egui::ColorImage::new([64, 1], pixels);
    let tex = ctx.load_texture("home-fade", image, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, tex.clone()));
    tex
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
