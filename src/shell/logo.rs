//! Pecchi's mark: a peach-coloured rounded square holding a ring and a
//! small leaf. Drawn in code, so there is no image file to ship, and the
//! window icon and the in-app logo always match.

use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2, pos2, vec2};

/// The shapes of the mark, in a 0..1 square. Shared by the painter version
/// and the rasterised icon so both look the same.
const CORNER: f32 = 0.28;
const RING_CENTER: (f32, f32) = (0.5, 0.55);
const RING_RADIUS: f32 = 0.21;
const RING_WIDTH: f32 = 0.09;
const LEAF_CENTER: (f32, f32) = (0.62, 0.25);
const LEAF_RADII: (f32, f32) = (0.12, 0.055);
/// The leaf leans up and to the right.
const LEAF_ANGLE: f32 = -0.6;

/// Colours of the window icon (the built-in dark theme's accent and the
/// dark text drawn on it).
const ICON_ACCENT: Color32 = Color32::from_rgb(0xff, 0x8a, 0x65);
const ICON_FG: Color32 = Color32::from_rgb(0x1d, 0x14, 0x11);

/// Draws the mark into `rect` (which should be square).
pub fn paint_mark(painter: &egui::Painter, rect: Rect, accent: Color32, fg: Color32) {
    let s = rect.width().min(rect.height());
    let at = |(x, y): (f32, f32)| rect.min + vec2(x * s, y * s);
    painter.rect_filled(rect, CORNER * s, accent);
    painter.circle_stroke(
        at(RING_CENTER),
        RING_RADIUS * s,
        Stroke::new(RING_WIDTH * s, fg),
    );
    // The leaf: an ellipse as a polygon (egui has no rotated ellipses).
    let (rx, ry) = (LEAF_RADII.0 * s, LEAF_RADII.1 * s);
    let center = at(LEAF_CENTER);
    let rot = Vec2::angled(LEAF_ANGLE);
    let points: Vec<Pos2> = (0..24)
        .map(|i| {
            let a = i as f32 / 24.0 * std::f32::consts::TAU;
            let (x, y) = (rx * a.cos(), ry * a.sin());
            center + vec2(x * rot.x - y * rot.y, x * rot.y + y * rot.x)
        })
        .collect();
    painter.add(egui::Shape::convex_polygon(points, fg, Stroke::NONE));
}

/// The mark as a window/taskbar icon of `size`×`size` pixels, anti-aliased
/// with signed distances (how far each pixel is from each shape's edge).
pub fn icon_data(size: u32) -> egui::IconData {
    let n = size as f32;
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            // Pixel centre in the 0..1 square.
            let p = pos2((x as f32 + 0.5) / n, (y as f32 + 0.5) / n);
            // Coverage from a distance (in 0..1 units): 1 inside, 0 outside,
            // a one-pixel ramp across the edge.
            let cover = |d: f32| (0.5 - d * n).clamp(0.0, 1.0);
            let shape = cover(rounded_square_distance(p));
            let ring = cover(ring_distance(p));
            let leaf = cover(leaf_distance(p));
            let fg = ring.max(leaf);
            let c = crate::theme::mix(ICON_ACCENT, ICON_FG, fg);
            rgba.extend_from_slice(&[c.r(), c.g(), c.b(), (shape * 255.0).round() as u8]);
        }
    }
    egui::IconData {
        rgba,
        width: size,
        height: size,
    }
}

/// Distance from `p` to the edge of the rounded square (negative inside).
fn rounded_square_distance(p: Pos2) -> f32 {
    let q = vec2((p.x - 0.5).abs(), (p.y - 0.5).abs()) - Vec2::splat(0.5 - CORNER);
    let outside = vec2(q.x.max(0.0), q.y.max(0.0)).length();
    outside + q.x.max(q.y).min(0.0) - CORNER
}

/// Distance from `p` to the ring's stroke (negative inside the stroke).
fn ring_distance(p: Pos2) -> f32 {
    let d = (p - pos2(RING_CENTER.0, RING_CENTER.1)).length();
    (d - RING_RADIUS).abs() - RING_WIDTH / 2.0
}

/// Approximate distance from `p` to the leaf ellipse (negative inside).
fn leaf_distance(p: Pos2) -> f32 {
    let d = p - pos2(LEAF_CENTER.0, LEAF_CENTER.1);
    // Undo the leaf's rotation, then scale the ellipse to a unit circle.
    let rot = Vec2::angled(-LEAF_ANGLE);
    let local = vec2(d.x * rot.x - d.y * rot.y, d.x * rot.y + d.y * rot.x);
    let unit = vec2(local.x / LEAF_RADII.0, local.y / LEAF_RADII.1);
    (unit.length() - 1.0) * LEAF_RADII.0.min(LEAF_RADII.1)
}

/// The mark as a Windows `.ico` file holding one PNG per size.
/// Windows uses it as the `.exe`'s icon (embedded by `build.rs`), which
/// also shows on the Desktop and Start-menu shortcuts.
#[cfg(test)] // only used to (re)generate assets/pecchi.ico
pub fn icon_ico(sizes: &[u32]) -> Vec<u8> {
    // Each size as a PNG (Windows Vista and later read PNGs inside .ico).
    let pngs: Vec<Vec<u8>> = sizes
        .iter()
        .map(|&size| {
            let img = image::RgbaImage::from_raw(size, size, icon_data(size).rgba)
                .expect("icon_data gives size×size RGBA pixels");
            let mut png = std::io::Cursor::new(Vec::new());
            img.write_to(&mut png, image::ImageFormat::Png)
                .expect("encoding a PNG in memory can't fail");
            png.into_inner()
        })
        .collect();
    // Header: reserved, type 1 (icon), number of images.
    let mut ico = Vec::new();
    for v in [0u16, 1, sizes.len() as u16] {
        ico.extend_from_slice(&v.to_le_bytes());
    }
    // One 16-byte directory entry per image, then the images themselves.
    let mut offset = 6 + 16 * sizes.len() as u32;
    for (&size, png) in sizes.iter().zip(&pngs) {
        let side = if size >= 256 { 0 } else { size as u8 }; // 0 means 256
        ico.extend_from_slice(&[side, side, 0, 0]); // width, height, colours, reserved
        ico.extend_from_slice(&1u16.to_le_bytes()); // colour planes
        ico.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
        ico.extend_from_slice(&(png.len() as u32).to_le_bytes());
        ico.extend_from_slice(&offset.to_le_bytes());
        offset += png.len() as u32;
    }
    for png in pngs {
        ico.extend_from_slice(&png);
    }
    ico
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_data_is_square_and_transparent_in_corners() {
        let icon = icon_data(64);
        assert_eq!((icon.width, icon.height), (64, 64));
        assert_eq!(icon.rgba.len(), 64 * 64 * 4);
        let alpha = |x: usize, y: usize| icon.rgba[(y * 64 + x) * 4 + 3];
        assert_eq!(alpha(0, 0), 0, "rounded corner is transparent");
        assert_eq!(alpha(63, 63), 0);
        assert_eq!(alpha(32, 32), 255, "centre is solid");
    }
}
