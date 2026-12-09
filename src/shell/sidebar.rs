//! The left sidebar: app name, section list, and at the bottom Settings and
//! the profile chip.

use crate::pages::{AppContext, Page, PageId};
use crate::shell::widgets::{avatar, nav_item, radius, tint};
use crate::theme::apply::semibold;
use eframe::egui::{self, RichText, Sense};
use egui_phosphor::regular as icon;

/// Fixed sidebar width in points (matches the mockup).
pub const SIDEBAR_WIDTH: f32 = 232.0;

/// Draws the sidebar contents into `ui` (the sidebar panel). Clicking an
/// item sets `cx.navigate`.
pub fn show(ui: &mut egui::Ui, pages: &[Box<dyn Page>], current: PageId, cx: &mut AppContext) {
    let theme = &*cx.theme;
    ui.spacing_mut().item_spacing.y = 4.0;

    // App name with a small accent-coloured mark.
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(28.0, 28.0), Sense::hover());
        ui.painter()
            .rect_filled(rect, radius(theme), theme.accent.0);
        ui.label(RichText::new("Pecchi").font(semibold(theme.font_size + 2.0)));
    });
    ui.add_space(12.0);

    for page in pages.iter().filter(|p| p.in_sidebar()) {
        if nav_item(ui, theme, page.icon(), page.title(), page.id() == current).clicked() {
            *cx.navigate = Some(page.id());
        }
    }

    // Bottom area, drawn bottom-up: profile chip at the very bottom,
    // Settings just above it.
    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
        if profile_chip(ui, cx, current == PageId::Profile).clicked() {
            *cx.navigate = Some(PageId::Profile);
        }
        let theme = &*cx.theme;
        if nav_item(
            ui,
            theme,
            icon::GEAR,
            "Settings & themes",
            current == PageId::Settings,
        )
        .clicked()
        {
            *cx.navigate = Some(PageId::Settings);
        }
    });
}

/// Avatar, name and "Edit profile" in one clickable row.
fn profile_chip(ui: &mut egui::Ui, cx: &AppContext, selected: bool) -> egui::Response {
    let theme = &*cx.theme;
    let name = cx.profile.name.trim();
    let shown_name = if name.is_empty() {
        "Your profile"
    } else {
        name
    };
    let fill = tint(theme.text.0, if selected { 0.14 } else { 0.07 });
    let inner = egui::Frame::new()
        .fill(fill)
        .corner_radius(radius(theme))
        .inner_margin(8.0)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                avatar(ui, theme, cx.avatar, shown_name, 32.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.label(RichText::new(shown_name).font(semibold(theme.font_size)));
                    ui.label(
                        RichText::new("Edit profile")
                            .small()
                            .color(theme.text_muted.0),
                    );
                });
            });
        });
    let response = ui.interact(
        inner.response.rect,
        ui.scope_id().with("profile-chip"),
        Sense::click(),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Edit profile"));
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}
