//! The colour picker: a hue ring around a saturation/brightness square,
//! sliders for RGB, HSL or HSV, and a hex field.

use eframe::egui::{self, Color32, Mesh, Sense, Stroke, Vec2, vec2};

use crate::skin::doc::{hsl_to_rgb, rgb_to_hsl};
use crate::theme::Theme;

/// Which sliders are shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SliderMode {
    #[default]
    Rgb,
    Hsl,
    Hsv,
}

/// What the pointer is dragging.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Grab {
    Ring,
    Square,
}

/// The picker's own state (kept between frames).
#[derive(Debug, Default)]
pub struct ColorPicker {
    /// Hue (0..360), saturation and value (0..1). Kept separately from the
    /// colour so the hue survives greys.
    hsv: [f32; 3],
    /// The colour `hsv` was made from (to notice outside changes).
    synced: Option<[u8; 3]>,
    mode: SliderMode,
    hex: String,
    grab: Option<Grab>,
}

impl ColorPicker {
    /// Shows the picker for `color`. Returns `true` when the user changed it.
    pub fn show(&mut self, ui: &mut egui::Ui, theme: &Theme, color: &mut [u8; 4]) -> bool {
        let rgb = [color[0], color[1], color[2]];
        if self.synced != Some(rgb) {
            // Changed elsewhere (eyedropper, palette): follow it.
            let [h, s, v] = rgb_to_hsv(rgb);
            self.hsv = if s == 0.0 || v == 0.0 {
                [self.hsv[0], s, v]
            } else {
                [h, s, v]
            };
            self.synced = Some(rgb);
            self.hex = hex(rgb);
        }
        let mut changed = self.wheel(ui, theme);
        ui.add_space(6.0);
        changed |= self.sliders(ui);
        changed |= self.hex_field(ui);
        if changed {
            let rgb = hsv_to_rgb(self.hsv);
            *color = [rgb[0], rgb[1], rgb[2], 255];
            self.synced = Some(rgb);
            if !ui
                .ctx()
                .memory(|m| m.has_focus(egui::Id::unique("skin-hex")))
            {
                self.hex = hex(rgb);
            }
        }
        changed
    }

    /// The hue ring and the saturation/value square.
    fn wheel(&mut self, ui: &mut egui::Ui, theme: &Theme) -> bool {
        let side = ui.available_width().min(190.0);
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(side), Sense::click_and_drag());
        let c = rect.center();
        let outer = side / 2.0 - 1.0;
        let inner = outer - side * 0.09;
        let half = inner * 0.68; // the square fits inside the ring
        let square = egui::Rect::from_center_size(c, Vec2::splat(half * 2.0));
        let painter = ui.painter_at(rect);
        // Ring: hue all the way round.
        let mut ring = Mesh::default();
        let steps = 72;
        for i in 0..=steps {
            let a = i as f32 / steps as f32 * std::f32::consts::TAU;
            let col = rgb32(hsv_to_rgb([a.to_degrees(), 1.0, 1.0]));
            let dir = vec2(a.cos(), -a.sin());
            ring.colored_vertex(c + dir * inner, col);
            ring.colored_vertex(c + dir * outer, col);
            if i > 0 {
                let b = (i as u32) * 2;
                ring.add_triangle(b - 2, b - 1, b);
                ring.add_triangle(b - 1, b + 1, b);
            }
        }
        painter.add(ring);
        // Square: saturation left→right, value bottom→top, for this hue.
        let mut sq = Mesh::default();
        let n = 12;
        for j in 0..=n {
            for i in 0..=n {
                let (s, v) = (i as f32 / n as f32, 1.0 - j as f32 / n as f32);
                let col = rgb32(hsv_to_rgb([self.hsv[0], s, v]));
                sq.colored_vertex(
                    square.min + vec2(s * square.width(), (1.0 - v) * square.height()),
                    col,
                );
                if i > 0 && j > 0 {
                    let k = (j * (n + 1) + i) as u32;
                    let w = (n + 1) as u32;
                    sq.add_triangle(k - w - 1, k - w, k);
                    sq.add_triangle(k - w - 1, k, k - 1);
                }
            }
        }
        painter.add(sq);
        // Markers.
        let a = self.hsv[0].to_radians();
        let mid = (inner + outer) / 2.0;
        let ring_pos = c + vec2(a.cos(), -a.sin()) * mid;
        let sq_pos = square.min
            + vec2(
                self.hsv[1] * square.width(),
                (1.0 - self.hsv[2]) * square.height(),
            );
        for p in [ring_pos, sq_pos] {
            painter.circle_stroke(p, 5.0, Stroke::new(2.0, Color32::WHITE));
            painter.circle_stroke(p, 6.5, Stroke::new(1.0, theme.border.0));
        }
        // Dragging: where the press started decides ring or square.
        let mut changed = false;
        if resp.drag_started() || resp.clicked() {
            self.grab = resp.interact_pointer_pos().map(|p| {
                if square.expand(4.0).contains(p) {
                    Grab::Square
                } else {
                    Grab::Ring
                }
            });
        }
        if (resp.dragged() || resp.clicked())
            && let (Some(grab), Some(p)) = (self.grab, resp.interact_pointer_pos())
        {
            changed = true;
            match grab {
                Grab::Ring => {
                    let d = p - c;
                    self.hsv[0] = (-d.y).atan2(d.x).to_degrees().rem_euclid(360.0);
                }
                Grab::Square => {
                    self.hsv[1] = ((p.x - square.min.x) / square.width()).clamp(0.0, 1.0);
                    self.hsv[2] = 1.0 - ((p.y - square.min.y) / square.height()).clamp(0.0, 1.0);
                }
            }
        }
        if resp.drag_stopped() {
            self.grab = None;
        }
        changed
    }

    /// Mode tabs and three sliders.
    fn sliders(&mut self, ui: &mut egui::Ui) -> bool {
        ui.horizontal(|ui| {
            for (mode, name) in [
                (SliderMode::Rgb, "RGB"),
                (SliderMode::Hsl, "HSL"),
                (SliderMode::Hsv, "HSV"),
            ] {
                ui.selectable_value(&mut self.mode, mode, name);
            }
        });
        let rgb = hsv_to_rgb(self.hsv);
        let mut changed = false;
        match self.mode {
            SliderMode::Rgb => {
                let mut v = rgb.map(|c| c as i32);
                for (i, name) in ["R", "G", "B"].into_iter().enumerate() {
                    changed |= slider(ui, name, &mut v[i], 0..=255);
                }
                if changed {
                    let rgb = v.map(|c| c.clamp(0, 255) as u8);
                    let [h, s, val] = rgb_to_hsv(rgb);
                    self.hsv = [if s == 0.0 { self.hsv[0] } else { h }, s, val];
                }
            }
            SliderMode::Hsl => {
                let (_, s, l) = rgb_to_hsl(rgb);
                let mut v = [self.hsv[0].round() as i32, pct(s), pct(l)];
                changed |= slider(ui, "H", &mut v[0], 0..=360);
                changed |= slider(ui, "S", &mut v[1], 0..=100);
                changed |= slider(ui, "L", &mut v[2], 0..=100);
                if changed {
                    let rgb = hsl_to_rgb(v[0] as f32, v[1] as f32 / 100.0, v[2] as f32 / 100.0);
                    let [_, s, val] = rgb_to_hsv(rgb);
                    self.hsv = [v[0] as f32, s, val];
                }
            }
            SliderMode::Hsv => {
                let mut v = [
                    self.hsv[0].round() as i32,
                    pct(self.hsv[1]),
                    pct(self.hsv[2]),
                ];
                changed |= slider(ui, "H", &mut v[0], 0..=360);
                changed |= slider(ui, "S", &mut v[1], 0..=100);
                changed |= slider(ui, "V", &mut v[2], 0..=100);
                if changed {
                    self.hsv = [v[0] as f32, v[1] as f32 / 100.0, v[2] as f32 / 100.0];
                }
            }
        }
        changed
    }

    /// "#RRGGBB", applied when it reads as a colour.
    fn hex_field(&mut self, ui: &mut egui::Ui) -> bool {
        let mut changed = false;
        ui.horizontal(|ui| {
            ui.label("Hex");
            let resp = ui.add(
                egui::TextEdit::singleline(&mut self.hex)
                    .id(egui::Id::unique("skin-hex"))
                    .desired_width(90.0)
                    .font(egui::TextStyle::Monospace),
            );
            if resp.changed()
                && let Some(rgb) = parse_hex(&self.hex)
            {
                let [h, s, v] = rgb_to_hsv(rgb);
                self.hsv = [if s == 0.0 { self.hsv[0] } else { h }, s, v];
                changed = true;
            }
            if resp.lost_focus() {
                self.hex = hex(hsv_to_rgb(self.hsv));
            }
        });
        changed
    }
}

/// A labelled integer slider.
fn slider(
    ui: &mut egui::Ui,
    name: &str,
    v: &mut i32,
    range: std::ops::RangeInclusive<i32>,
) -> bool {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(name).monospace());
        ui.add(egui::Slider::new(v, range)).changed()
    })
    .inner
}

/// 0..1 as a whole percentage.
fn pct(v: f32) -> i32 {
    (v * 100.0).round() as i32
}

/// "#rrggbb" for `rgb`.
pub fn hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// Reads "#rrggbb" or "rrggbb".
pub fn parse_hex(text: &str) -> Option<[u8; 3]> {
    let t = text.trim().trim_start_matches('#');
    if t.len() != 6 || !t.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&t[i..i + 2], 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

/// RGB → hue (0..360), saturation and value (0..1).
pub fn rgb_to_hsv([r, g, b]: [u8; 3]) -> [f32; 3] {
    let (r, g, b) = (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
    let max = r.max(g).max(b);
    let d = max - r.min(g).min(b);
    let h = if d < 1e-6 {
        0.0
    } else if max == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    let s = if max <= 0.0 { 0.0 } else { d / max };
    [h, s, max]
}

/// Hue (0..360), saturation and value (0..1) → RGB.
pub fn hsv_to_rgb([h, s, v]: [f32; 3]) -> [u8; 3] {
    let c = v * s;
    let hp = h.rem_euclid(360.0) / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r, g, b) = match hp as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    let to = |u: f32| ((u + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    [to(r), to(g), to(b)]
}

/// An egui colour from RGB.
pub fn rgb32([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// A small colour swatch button. Returns its response.
pub fn swatch(ui: &mut egui::Ui, theme: &Theme, rgba: [u8; 4], selected: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        4.0,
        Color32::from_rgba_unmultiplied(rgba[0], rgba[1], rgba[2], rgba[3]),
    );
    let stroke = if selected {
        Stroke::new(2.0, theme.accent.0)
    } else {
        Stroke::new(1.0, theme.border.0)
    };
    painter.rect_stroke(rect, 4.0, stroke, egui::StrokeKind::Inside);
    resp.on_hover_text(hex([rgba[0], rgba[1], rgba[2]]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_round_trip() {
        assert_eq!(parse_hex("#FF8A65"), Some([0xff, 0x8a, 0x65]));
        assert_eq!(parse_hex("ff8a65"), Some([0xff, 0x8a, 0x65]));
        assert_eq!(parse_hex("#FF8A6"), None);
        assert_eq!(parse_hex("#GG8A65"), None);
        assert_eq!(hex([0xff, 0x8a, 0x65]), "#FF8A65");
    }

    #[test]
    fn hsv_round_trip() {
        for rgb in [
            [0, 0, 0],
            [255, 255, 255],
            [255, 138, 101],
            [12, 200, 77],
            [30, 30, 200],
        ] {
            assert_eq!(hsv_to_rgb(rgb_to_hsv(rgb)), rgb);
        }
    }
}
