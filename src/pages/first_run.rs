//! The screen shown when Pecchi has no vault yet: pick a folder, say your
//! name and whether Pecchi starts with the computer.

use crate::shell::logo;
use crate::shell::widgets::{fade_texture, tint, toggle_switch};
use crate::theme::apply::{icon_font, semibold};
use crate::theme::{Theme, mix};
use eframe::egui::{self, Align2, Color32, FontId, RichText, Sense, Stroke, vec2};
use egui_phosphor::regular as icon;
use std::path::PathBuf;

/// Width of the welcome card.
const CARD_WIDTH: f32 = 440.0;

/// The text under the welcome title.
const INTRO: &str = "Your own place for files, characters, pictures and skins. \
Everything stays on this PC as plain files.";

/// State of the first-run screen.
pub struct FirstRun {
    /// The folder the user picked.
    folder: Option<PathBuf>,
    /// The name the user typed.
    name: String,
    /// "Start Pecchi when my computer starts" (on unless switched off).
    start_with_pc: bool,
    /// Why opening the folder failed last time, shown under the button.
    pub error: Option<String>,
}

impl Default for FirstRun {
    fn default() -> Self {
        Self {
            folder: None,
            name: String::new(),
            start_with_pc: true,
            error: None,
        }
    }
}

/// What the user chose on the first-run screen.
#[derive(Clone, Debug, PartialEq)]
pub struct FirstRunChoice {
    pub folder: PathBuf,
    pub name: String,
    pub start_with_pc: bool,
}

impl FirstRun {
    /// The first-run screen. `autostart_now` is what the computer's
    /// start-up list holds for a returning user (whose vault went missing),
    /// or `None` for someone new, who gets the switch on.
    pub fn new(autostart_now: Option<bool>) -> Self {
        Self {
            start_with_pc: autostart_now.unwrap_or(true),
            ..Self::default()
        }
    }

    /// Draws the screen over the whole of `ui`. Returns the choices once
    /// the user presses "Get started".
    pub fn ui(&mut self, ui: &mut egui::Ui, theme: &Theme) -> Option<FirstRunChoice> {
        // Background: the rail colour with the accent glowing in from the left.
        let screen = ui.max_rect();
        ui.painter().rect_filled(screen, 0.0, theme.rail_color());
        egui::Image::from_texture(egui::load::SizedTexture::new(
            fade_texture(ui.ctx()).id(),
            vec2(64.0, 1.0),
        ))
        .tint(tint(theme.accent.0, 0.35))
        .paint_at(ui, screen);

        let mut start = None;
        ui.vertical_centered(|ui| {
            ui.add_space(((ui.available_height() - 560.0) / 2.0).max(24.0));
            egui::Frame::new()
                .fill(theme.sidebar_color())
                .stroke(Stroke::new(1.0, theme.border.0))
                .corner_radius(12)
                .inner_margin(32.0)
                .shadow(egui::Shadow {
                    offset: [0, 16],
                    blur: 40,
                    spread: 0,
                    color: Color32::from_black_alpha(110),
                })
                .show(ui, |ui| {
                    ui.set_width(CARD_WIDTH - 64.0);
                    start = self.form(ui, theme);
                });
        });
        start
    }

    /// The card's contents.
    fn form(&mut self, ui: &mut egui::Ui, theme: &Theme) -> Option<FirstRunChoice> {
        ui.vertical_centered(|ui| {
            let (mark, _) = ui.allocate_exact_size(vec2(56.0, 56.0), Sense::hover());
            logo::paint_mark(ui.painter(), mark, theme.accent.0, theme.accent_text.0);
            ui.add_space(12.0);
            ui.label(
                RichText::new("Welcome to Pecchi")
                    .font(semibold(24.0))
                    .color(theme.text.0),
            );
            ui.add_space(4.0);
            ui.label(RichText::new(INTRO).color(theme.text_muted.0));
        });
        ui.add_space(24.0);

        step(ui, theme, 1, "WHERE SHOULD PECCHI KEEP YOUR FILES?");
        if self.folder_button(ui, theme)
            && let Some(folder) = rfd::FileDialog::new().pick_folder()
        {
            self.folder = Some(folder);
            self.error = None;
        }
        ui.add_space(20.0);

        step(ui, theme, 2, "WHAT SHOULD PECCHI CALL YOU?");
        ui.add(
            egui::TextEdit::singleline(&mut self.name)
                .hint_text("Your name")
                .desired_width(f32::INFINITY)
                .margin(egui::Margin::symmetric(10, 8)),
        );
        ui.add_space(20.0);

        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_width(ui.available_width() - 52.0);
                ui.label(
                    RichText::new("Start Pecchi when my computer starts")
                        .font(semibold(theme.font_size))
                        .color(theme.text.0),
                );
                ui.label(
                    RichText::new("You can change this later in Settings → Window.")
                        .small()
                        .color(theme.text_muted.0),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                toggle_switch(ui, theme, &mut self.start_with_pc);
            });
        });
        ui.add_space(24.0);

        let mut start = None;
        if primary_button(ui, theme, "Get started", self.folder.is_some()) {
            start = self.folder.clone().map(|folder| FirstRunChoice {
                folder,
                name: self.name.trim().to_string(),
                start_with_pc: self.start_with_pc,
            });
        }
        if let Some(error) = &self.error {
            ui.add_space(8.0);
            ui.colored_label(theme.danger_color(), error);
        }
        start
    }

    /// A big button showing the chosen folder (or asking for one). Returns
    /// `true` when clicked.
    fn folder_button(&self, ui: &mut egui::Ui, theme: &Theme) -> bool {
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::click());
        response
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Choose a folder"));
        let hovered = response.hovered();
        let painter = ui.painter();
        painter.rect_filled(rect, 8.0, theme.rail_color());
        let border = if hovered {
            theme.accent.0
        } else {
            tint(theme.text.0, 0.14)
        };
        painter.rect_stroke(
            rect,
            8.0,
            Stroke::new(1.0, border),
            egui::StrokeKind::Inside,
        );
        painter.text(
            rect.left_center() + vec2(24.0, 0.0),
            Align2::CENTER_CENTER,
            icon::FOLDER_OPEN,
            icon_font(22.0),
            theme.accent.0,
        );
        let (text, color) = match &self.folder {
            Some(folder) => (folder.display().to_string(), theme.text.0),
            None => ("Choose a folder…".to_string(), theme.text_muted.0),
        };
        let mut job = egui::text::LayoutJob::simple_singleline(
            text,
            FontId::proportional(theme.font_size),
            color,
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - 60.0);
        let galley = painter.layout_job(job);
        painter.galley(
            egui::pos2(rect.left() + 46.0, rect.center().y - galley.size().y / 2.0),
            galley,
            color,
        );
        response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
    }
}

/// A numbered step heading: a small accent circle with `number`, then
/// `text` in small caps.
fn step(ui: &mut egui::Ui, theme: &Theme, number: u32, text: &str) {
    ui.horizontal(|ui| {
        let (dot, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
        ui.painter()
            .circle_filled(dot.center(), 9.0, tint(theme.accent.0, 0.2));
        ui.painter().text(
            dot.center(),
            Align2::CENTER_CENTER,
            number.to_string(),
            semibold(11.0),
            theme.accent.0,
        );
        ui.label(
            RichText::new(text)
                .font(semibold(theme.font_size - 2.0))
                .color(theme.text_muted.0),
        );
    });
    ui.add_space(6.0);
}

/// A full-width accent button, dimmed when not `enabled`. Returns `true`
/// when clicked while enabled.
fn primary_button(ui: &mut egui::Ui, theme: &Theme, label: &str, enabled: bool) -> bool {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), sense);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    let fill = match (enabled, response.hovered()) {
        (false, _) => mix(theme.accent.0, theme.sidebar_color(), 0.6),
        (true, true) => mix(theme.accent.0, Color32::BLACK, 0.12),
        (true, false) => theme.accent.0,
    };
    let painter = ui.painter();
    painter.rect_filled(rect, 6.0, fill);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        semibold(theme.font_size + 1.0),
        theme.accent_text.0,
    );
    if enabled {
        response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
    } else {
        response.on_hover_text("Choose a folder first");
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_run_defaults_start_with_pc_on() {
        let first = FirstRun::default();
        assert!(first.start_with_pc);
        assert!(first.folder.is_none() && first.name.is_empty() && first.error.is_none());
    }

    #[test]
    fn returning_user_keeps_their_autostart_choice() {
        // Someone new gets the switch on; someone whose vault went missing
        // sees what the computer has now, so picking the folder again
        // doesn't turn start-up back on behind their back.
        assert!(FirstRun::new(None).start_with_pc);
        assert!(!FirstRun::new(Some(false)).start_with_pc);
        assert!(FirstRun::new(Some(true)).start_with_pc);
    }
}
