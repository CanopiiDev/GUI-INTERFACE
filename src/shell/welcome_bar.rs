//! The bar at the top of Home: greeting, search, "+ New" and the
//! light/dark switch.

use crate::pages::AppContext;
use crate::settings::ThemeMode;
use crate::shell::widgets::{card_frame, icon_text};
use crate::theme::apply::{icon_font, semibold};
use eframe::egui::{self, RichText};
use egui_phosphor::regular as icon;

/// Below this width the controls move under the greeting instead of beside it.
const STACK_BELOW: f32 = 760.0;

/// Draws the welcome bar. `search` is the search field's text.
pub fn show(ui: &mut egui::Ui, cx: &mut AppContext, search: &mut String) {
    let theme = cx.theme.clone();
    card_frame(&theme).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        // Work out the text first, so the closure below doesn't hold `cx`.
        let hello = format!("Welcome back, {}", cx.profile.display_name());
        let vault_name = cx
            .vault
            .root()
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| cx.vault.root().display().to_string());
        let greeting = |ui: &mut egui::Ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(RichText::new(&hello).font(semibold(theme.font_size * 1.7)));
                ui.label(
                    RichText::new(format!("Your vault: {vault_name}")).color(theme.text_muted.0),
                );
            });
        };
        if ui.available_width() < STACK_BELOW {
            greeting(ui);
            ui.horizontal(|ui| controls(ui, cx, search));
        } else {
            ui.horizontal(|ui| {
                greeting(ui);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // right-to-left: added in reverse visual order
                    theme_toggle(ui, cx);
                    new_button(ui, cx);
                    search_field(ui, search, cx.theme.font_size);
                });
            });
        }
    });
}

/// Search, "+ New" and the theme switch, left to right (narrow layout).
fn controls(ui: &mut egui::Ui, cx: &mut AppContext, search: &mut String) {
    search_field(ui, search, cx.theme.font_size);
    new_button(ui, cx);
    theme_toggle(ui, cx);
}

/// The search field. Ctrl+K (Cmd+K on macOS) focuses it.
fn search_field(ui: &mut egui::Ui, search: &mut String, font_size: f32) {
    let id = egui::Id::unique("home-search");
    let response = ui.add(
        egui::TextEdit::singleline(search)
            .id(id)
            .hint_text(icon_text(
                icon::MAGNIFYING_GLASS,
                "Search everything…   Ctrl+K",
                font_size,
            ))
            .desired_width(280.0),
    );
    if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::K)) {
        response.request_focus();
    }
}

/// "+ New" in the accent colour. Disabled until the Drive exists.
fn new_button(ui: &mut egui::Ui, cx: &AppContext) {
    let theme = &*cx.theme;
    let mut label = icon_text(icon::PLUS, "New", theme.font_size);
    for section in &mut label.sections {
        section.format.color = theme.accent_text.0;
    }
    let button = egui::Button::new(label).fill(theme.accent.0);
    ui.add_enabled(false, button)
        .on_disabled_hover_text("Coming with the Drive");
}

/// Moon/sun button that switches between the dark and light theme.
fn theme_toggle(ui: &mut egui::Ui, cx: &mut AppContext) {
    let (symbol, tip) = match cx.settings.mode {
        ThemeMode::Dark => (icon::SUN, "Switch to the light theme"),
        ThemeMode::Light => (icon::MOON, "Switch to the dark theme"),
    };
    if ui
        .button(RichText::new(symbol).font(icon_font(18.0)))
        .on_hover_text(tip)
        .clicked()
    {
        cx.settings.mode = cx.settings.mode.toggled();
        cx.dirty.settings = true;
    }
}
