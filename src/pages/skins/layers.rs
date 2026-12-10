//! The Layers panel, like Blockbench's: the layers listed top to bottom,
//! each with an eye; the selected one gets its opacity and its Auto-shade
//! switch below the list. Every change goes through [`Session::edit`], so
//! it is one undo step.

use std::time::Instant;

use eframe::egui::{self, RichText, vec2};
use egui_phosphor::regular as icon;

use super::editor::sym;
use crate::skin::doc::{self, PaintLayer};
use crate::skin::session::Session;
use crate::theme::Theme;

/// The panel's own state: the layer being renamed, with the name so far.
#[derive(Default)]
pub struct LayersPanel {
    renaming: Option<(usize, String)>,
}

impl LayersPanel {
    /// Draws the panel for `s`.
    pub fn show(&mut self, ui: &mut egui::Ui, theme: &Theme, s: &mut Session, now: Instant) {
        let n = s.doc.layers.len();
        let active = s.doc.active.min(n - 1);
        // Buttons: add, delete, move up / down.
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            let small = |symbol| egui::Button::new(sym(symbol, 15.0)).min_size(vec2(28.0, 24.0));
            if ui
                .add(small(icon::PLUS))
                .on_hover_text("New layer")
                .clicked()
            {
                s.edit(now, |d| {
                    let name = format!("Layer {}", d.layers.len() + 1);
                    // Above the selected layer, and selected.
                    let at = d.active.min(d.layers.len() - 1) + 1;
                    d.layers.insert(at, PaintLayer::new(name));
                    // Overrides of layers above the new one move up too.
                    for h in &mut d.heights {
                        if h.layer >= at {
                            h.layer += 1;
                        }
                    }
                    d.active = at;
                });
            }
            if ui
                .add_enabled(n > 1, small(icon::TRASH))
                .on_hover_text("Delete the layer")
                .clicked()
            {
                s.edit(now, |d| doc::remove_layer(d, active));
            }
            if ui
                .add_enabled(active + 1 < n, small(icon::ARROW_UP))
                .on_hover_text("Move up")
                .clicked()
            {
                s.edit(now, |d| doc::move_layer(d, active, active + 1));
            }
            if ui
                .add_enabled(active > 0, small(icon::ARROW_DOWN))
                .on_hover_text("Move down")
                .clicked()
            {
                s.edit(now, |d| doc::move_layer(d, active, active - 1));
            }
        });
        ui.add_space(4.0);
        // The list, top layer first.
        for i in (0..n).rev() {
            self.row(ui, theme, s, i, now);
        }
        // The selected layer's settings.
        let layer = &s.doc.layers[active];
        let (mut opacity, mut shaded) = (layer.opacity, layer.shaded);
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label("Opacity");
            let r = ui.add(
                egui::Slider::new(&mut opacity, 0.0..=1.0)
                    .custom_formatter(|v, _| format!("{:.0} %", v * 100.0)),
            );
            // A drag of the slider is one undo step.
            if r.drag_started() {
                s.begin_stroke();
            }
            if opacity != s.doc.layers[active].opacity {
                s.edit(now, |d| d.layers[active].opacity = opacity);
            }
            if r.drag_stopped() {
                s.end_stroke();
            }
        });
        if ui
            .checkbox(&mut shaded, "Auto-shade this layer")
            .on_hover_text("Off for parts that shouldn't get shading, like eyes or a logo")
            .changed()
        {
            s.edit(now, |d| d.layers[active].shaded = shaded);
        }
    }

    /// One row: eye, name (double-click to rename), and a mark when the
    /// layer takes no Auto-shade.
    fn row(&mut self, ui: &mut egui::Ui, theme: &Theme, s: &mut Session, i: usize, now: Instant) {
        let selected = s.doc.active == i;
        let layer = &s.doc.layers[i];
        let (visible, shaded, locked) = (layer.visible, layer.shaded, layer.locked);
        let fill = if selected {
            theme.accent.0.gamma_multiply(0.25)
        } else {
            egui::Color32::TRANSPARENT
        };
        egui::Frame::new()
            .fill(fill)
            .corner_radius(4)
            .inner_margin(egui::Margin::symmetric(4, 2))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let eye = if visible { icon::EYE } else { icon::EYE_SLASH };
                    if ui
                        .add(egui::Button::new(sym(eye, 16.0)).frame(false))
                        .on_hover_text(if visible { "Hide" } else { "Show" })
                        .clicked()
                    {
                        s.edit(now, |d| d.layers[i].visible = !visible);
                    }
                    let lock = if locked {
                        icon::LOCK_SIMPLE
                    } else {
                        icon::LOCK_SIMPLE_OPEN
                    };
                    if ui
                        .add(egui::Button::new(sym(lock, 14.0)).frame(false))
                        .on_hover_text(if locked {
                            "Unlock"
                        } else {
                            "Lock: no tool paints on it"
                        })
                        .clicked()
                    {
                        s.edit(now, |d| d.layers[i].locked = !locked);
                    }
                    if let Some((at, name)) = &mut self.renaming
                        && *at == i
                    {
                        let r = ui.add(egui::TextEdit::singleline(name).desired_width(120.0));
                        r.request_focus();
                        let enter = ui.input(|inp| inp.key_pressed(egui::Key::Enter));
                        let escape = ui.input(|inp| inp.key_pressed(egui::Key::Escape));
                        if escape {
                            self.renaming = None;
                        } else if r.lost_focus() || enter {
                            let name = name.trim().to_string();
                            if !name.is_empty() {
                                s.edit(now, |d| d.layers[i].name = name);
                            }
                            self.renaming = None;
                        }
                        return;
                    }
                    let mut text = RichText::new(&s.doc.layers[i].name);
                    if !visible {
                        text = text.color(theme.text_muted.0);
                    }
                    let r = ui
                        .add(egui::Label::new(text).sense(egui::Sense::click()))
                        .on_hover_text("Click to paint on it, double-click to rename");
                    // Choosing a layer is not an edit (no undo step).
                    if r.clicked() {
                        s.doc.active = i;
                    }
                    if r.double_clicked() {
                        self.renaming = Some((i, s.doc.layers[i].name.clone()));
                    }
                    if !shaded {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(icon::SUN_DIM)
                                    .font(crate::theme::apply::icon_font(14.0))
                                    .color(theme.text_muted.0),
                            )
                            .on_hover_text("No Auto-shade on this layer");
                        });
                    }
                });
            });
    }
}
