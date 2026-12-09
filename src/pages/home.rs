//! The Home page. Its Overview greets you, offers quick actions and shows
//! a card for every part of Pecchi ("Your space"); Recent and Starred
//! collect things from the whole app once there are any.

use crate::pages::{AppContext, Location, Page, PageId, View};
use crate::shell::widgets::{avatar_at, empty_state, icon_chip, tint};
use crate::theme::apply::{icon_font, semibold};
use crate::theme::mix;
use chrono::{Local, Timelike};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Rect, Sense, Stroke, vec2};
use egui_phosphor::regular as icon;

/// The Overview never gets wider than this; on big windows it is centred.
const MAX_WIDTH: f32 = 1100.0;
/// Narrowest a "Your space" card may get before the grid uses fewer columns.
const MIN_CARD_WIDTH: f32 = 260.0;
/// Height of the greeting card.
const HERO_HEIGHT: f32 = 150.0;

/// Home's sub-views.
const VIEWS: [View; 3] = [
    View {
        title: "Overview",
        icon: icon::SQUARES_FOUR,
        topic: "Everything at a glance.",
    },
    View {
        title: "Recent",
        icon: icon::CLOCK_COUNTER_CLOCKWISE,
        topic: "What you worked on lately, across the whole app.",
    },
    View {
        title: "Starred",
        icon: icon::STAR,
        topic: "Everything you starred, in one place.",
    },
];

/// The quick-action tiles: icon, label and the part of the app that will
/// make them work.
const QUICK_ACTIONS: [(&str, &str, &str); 4] = [
    (icon::FILE_PLUS, "New document", "Drive"),
    (icon::USER_PLUS, "New character", "Characters"),
    (icon::PAINT_BRUSH, "New skin", "Skins"),
    (icon::PAPER_PLANE_TILT, "Send a file", "Send"),
];

/// The page shown when Pecchi opens.
#[derive(Default)]
pub struct HomePage;

impl Page for HomePage {
    fn id(&self) -> PageId {
        PageId::Home
    }
    fn title(&self) -> &str {
        "Home"
    }
    fn icon(&self) -> &'static str {
        icon::HOUSE
    }
    fn description(&self) -> &str {
        "Your overview: recent work and every part of Pecchi at a glance."
    }
    fn views(&self) -> &[View] {
        &VIEWS
    }

    /// Draws Recent and Starred. The Overview is drawn by [`overview`],
    /// because it shows the other pages too.
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut AppContext, view: usize) {
        let text = match view {
            2 => "Star a file, character, image or skin and it shows up here.",
            _ => "Files, characters, images and skins you open will show up here.",
        };
        let v = VIEWS[view.min(VIEWS.len() - 1)];
        empty_state(
            ui,
            cx.theme,
            v.icon,
            &format!("Nothing {} yet", v.title.to_lowercase()),
            text,
        );
    }
}

/// Draws the Overview: greeting, quick actions and a card per page in
/// `pages` (every page but Home).
pub fn overview(ui: &mut egui::Ui, cx: &mut AppContext, pages: &[Box<dyn Page>]) {
    let width = ui.available_width().min(MAX_WIDTH);
    let side = ((ui.available_width() - width) / 2.0).max(0.0);
    ui.horizontal(|ui| {
        ui.add_space(side);
        ui.vertical(|ui| {
            ui.set_width(width);
            hero(ui, cx);
            ui.add_space(24.0);
            section_title(ui, cx, "Quick actions");
            quick_actions(ui, cx);
            ui.add_space(24.0);
            section_title(ui, cx, "Your space");
            space_cards(ui, cx, pages);
        });
    });
}

/// A small muted heading above a group.
fn section_title(ui: &mut egui::Ui, cx: &AppContext, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .font(semibold(cx.theme.font_size + 1.0))
            .color(cx.theme.text.0),
    );
    ui.add_space(8.0);
}

/// The greeting card: accent gradient, avatar, "Good morning, name", the
/// date, and the vault's name on the right.
fn hero(ui: &mut egui::Ui, cx: &AppContext) {
    let theme = &*cx.theme;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), HERO_HEIGHT), Sense::hover());
    let round = CornerRadius::same((theme.rounding + 4.0).round() as u8);
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        round,
        mix(theme.main_color(), theme.rail_color(), 0.5),
    );
    // The accent fades out to the right: a gradient texture, tinted.
    egui::Image::from_texture(egui::load::SizedTexture::new(
        fade_texture(ui.ctx()).id(),
        vec2(64.0, 1.0),
    ))
    .tint(tint(theme.accent.0, 0.55))
    .corner_radius(round)
    .paint_at(ui, rect);
    ui.painter().rect_stroke(
        rect,
        round,
        Stroke::new(1.0, theme.border.0),
        egui::StrokeKind::Inside,
    );

    let painter = ui.painter();
    let face = Rect::from_center_size(
        rect.left_center() + vec2(32.0 + 32.0, 0.0),
        vec2(64.0, 64.0),
    );
    painter.circle_filled(face.center(), 35.0, theme.main_color());
    avatar_at(ui, face, theme, cx.avatar, cx.profile.display_name());

    let now = Local::now();
    let hello = format!("{}, {}", greeting(now.hour()), cx.profile.display_name());
    let painter = ui.painter();
    let x = face.right() + 20.0;
    painter.text(
        egui::pos2(x, rect.center().y - 2.0),
        Align2::LEFT_BOTTOM,
        hello,
        semibold(theme.font_size * 1.8),
        theme.text.0,
    );
    painter.text(
        egui::pos2(x, rect.center().y + 4.0),
        Align2::LEFT_TOP,
        now.format("%A %-d %B").to_string(),
        FontId::proportional(theme.font_size + 1.0),
        theme.text_muted.0,
    );
    let vault = cx.vault.root().file_name().map_or_else(
        || cx.vault.root().display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    painter.text(
        rect.right_bottom() + vec2(-20.0, -16.0),
        Align2::RIGHT_BOTTOM,
        format!("{}  {vault}", icon::VAULT),
        FontId::proportional(theme.font_size - 1.0),
        theme.text_muted.0,
    );
}

/// A 64×1 white texture whose alpha fades from 1 to 0 left to right. Made
/// once and kept in egui's memory.
fn fade_texture(ctx: &egui::Context) -> egui::TextureHandle {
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

/// Four tiles for the things you will do most. They wait for their part
/// of the app, so they are shown dimmed with a tooltip saying when.
fn quick_actions(ui: &mut egui::Ui, cx: &AppContext) {
    let theme = &*cx.theme;
    let gap = 12.0;
    let columns = if ui.available_width() < 640.0 { 2 } else { 4 };
    let width = (ui.available_width() - gap * (columns as f32 - 1.0)) / columns as f32;
    for row in QUICK_ACTIONS.chunks(columns) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (symbol, label, part) in row {
                let (rect, response) = ui.allocate_exact_size(vec2(width, 56.0), Sense::hover());
                response.on_hover_text(format!("Arrives with {part}"));
                let painter = ui.painter();
                painter.rect_filled(rect, 8.0, mix(theme.main_color(), theme.rail_color(), 0.5));
                painter.rect_stroke(
                    rect,
                    8.0,
                    Stroke::new(1.0, theme.border.0),
                    egui::StrokeKind::Inside,
                );
                let chip =
                    Rect::from_center_size(rect.left_center() + vec2(28.0, 0.0), vec2(32.0, 32.0));
                painter.rect_filled(chip, 9.0, tint(theme.accent.0, 0.10));
                painter.text(
                    chip.center(),
                    Align2::CENTER_CENTER,
                    *symbol,
                    icon_font(18.0),
                    tint(theme.accent.0, 0.6),
                );
                painter.text(
                    chip.right_center() + vec2(12.0, 0.0),
                    Align2::LEFT_CENTER,
                    *label,
                    semibold(theme.font_size),
                    theme.text_muted.0,
                );
            }
        });
        ui.add_space(gap - ui.spacing().item_spacing.y);
    }
}

/// One card per page, in a grid of up to three columns. Clicking a card
/// opens the page.
fn space_cards(ui: &mut egui::Ui, cx: &mut AppContext, pages: &[Box<dyn Page>]) {
    let gap = 12.0;
    let columns =
        (((ui.available_width() + gap) / (MIN_CARD_WIDTH + gap)).floor() as usize).clamp(1, 3);
    ui.spacing_mut().item_spacing = vec2(gap, gap);
    for row in pages.chunks(columns) {
        ui.columns(columns, |cols| {
            for (col, page) in cols.iter_mut().zip(row) {
                if space_card(col, cx, page.as_ref()) {
                    *cx.navigate = Some(Location::page(page.id()));
                }
            }
        });
    }
}

/// A card for `page`: icon chip, title, description and "Open →". The
/// border brightens on hover. Returns `true` when clicked.
fn space_card(ui: &mut egui::Ui, cx: &AppContext, page: &dyn Page) -> bool {
    let theme = &*cx.theme;
    let round = CornerRadius::same((theme.rounding + 2.0).round() as u8);
    let inner = egui::Frame::new()
        .fill(mix(theme.main_color(), theme.rail_color(), 0.5))
        .corner_radius(round)
        .inner_margin(16.0)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.set_min_height(158.0);
            // A plain top-down layout: the grid's columns are "justified",
            // which would otherwise stretch the spaces in wrapped text.
            ui.vertical(|ui| {
                icon_chip(ui, theme, page.icon(), 40.0);
                ui.add_space(8.0);
                ui.label(egui::RichText::new(page.title()).font(semibold(theme.font_size + 2.0)));
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(page.description()).color(theme.text_muted.0),
                    )
                    .wrap(),
                );
                ui.add_space(6.0);
                ui.label(egui::RichText::new("Open →").color(theme.accent.0));
            });
        });
    let rect = inner.response.rect;
    let response = ui
        .interact(
            rect,
            ui.scope_id().with(("space-card", page.id())),
            Sense::click(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, page.title()));
    let border = if response.hovered() {
        tint(theme.accent.0, 0.6)
    } else {
        theme.border.0
    };
    ui.painter().rect_stroke(
        rect,
        round,
        Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );
    response.clicked()
}

/// The hello for an hour of the day (0..23, local time).
pub fn greeting(hour: u32) -> &'static str {
    match hour {
        5..=11 => "Good morning",
        12..=17 => "Good afternoon",
        18..=22 => "Good evening",
        _ => "Good night",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn greeting_by_hour() {
        assert_eq!(greeting(4), "Good night");
        assert_eq!(greeting(5), "Good morning");
        assert_eq!(greeting(11), "Good morning");
        assert_eq!(greeting(12), "Good afternoon");
        assert_eq!(greeting(17), "Good afternoon");
        assert_eq!(greeting(18), "Good evening");
        assert_eq!(greeting(22), "Good evening");
        assert_eq!(greeting(23), "Good night");
    }
}
