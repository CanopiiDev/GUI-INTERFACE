//! The full-window background image behind every panel.
//!
//! Images are decoded once, shrunk if huge (to keep RAM low), uploaded to
//! the GPU as one texture, and drawn scaled to cover the window.

use crate::vault::{FileKey, file_key};
use eframe::egui::{self, Color32, ColorImage, Painter, Rect, TextureHandle, Vec2};
use std::path::Path;

/// Longest side, in pixels, a background is kept at. 3840 covers a 4K
/// screen; anything larger only costs memory.
pub const MAX_BACKGROUND_SIDE: u32 = 3840;

/// Decodes the image at `path`, shrinking it if its longest side is above
/// [`MAX_BACKGROUND_SIDE`]. Errors are returned as readable text.
pub fn load_background(path: &Path) -> Result<ColorImage, String> {
    load_image(path, MAX_BACKGROUND_SIDE)
}

/// Decodes the image at `path`, shrinking it so its longest side is at most
/// `max_side` pixels (keeps memory low). Errors are returned as readable text.
pub fn load_image(path: &Path, max_side: u32) -> Result<ColorImage, String> {
    let img =
        image::open(path).map_err(|e| format!("Couldn't load image {}: {e}", path.display()))?;
    let (w, h) = (img.width(), img.height());
    let longest = w.max(h);
    let img = if longest > max_side {
        let scale = max_side as f64 / longest as f64;
        let nw = ((w as f64 * scale).round() as u32).max(1);
        let nh = ((h as f64 * scale).round() as u32).max(1);
        img.resize_exact(nw, nh, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let rgba = img.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Ok(ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()))
}

/// The rectangle to draw an image of size `image` in, so that it covers all
/// of `screen` without stretching (like CSS `background-size: cover`).
/// Parts that stick out are simply clipped by the window.
pub fn cover_rect(image: Vec2, screen: Rect) -> Rect {
    if image.x <= 0.0 || image.y <= 0.0 {
        return screen;
    }
    let scale = (screen.width() / image.x).max(screen.height() / image.y);
    Rect::from_center_size(screen.center(), image * scale)
}

/// Keeps the current background texture and reloads it only when the
/// chosen file, or its contents, change.
#[derive(Default)]
pub struct Background {
    /// The file (and its modified time) the texture was made from, or that
    /// failed to load.
    key: Option<FileKey>,
    texture: Option<TextureHandle>,
}

impl Background {
    /// Makes sure the texture matches `path`. Returns an error text (for a
    /// notice) when a newly chosen image can't be loaded; the background then
    /// falls back to the theme colour.
    pub fn sync(&mut self, ctx: &egui::Context, path: Option<&Path>) -> Option<String> {
        let key = path.map(file_key);
        if self.key == key {
            return None;
        }
        self.key = key;
        self.texture = None; // frees the old image's memory right away
        let path = path?;
        match load_background(path) {
            Ok(img) => {
                self.texture =
                    Some(ctx.load_texture("background", img, egui::TextureOptions::LINEAR));
                None
            }
            Err(e) => Some(e),
        }
    }

    /// Paints the background: the `fallback` colour, then the image on top.
    pub fn paint(&self, painter: &Painter, screen: Rect, fallback: Color32) {
        painter.rect_filled(screen, 0.0, fallback);
        if let Some(tex) = &self.texture {
            let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            painter.image(
                tex.id(),
                cover_rect(tex.resolution_vec2(), screen),
                uv,
                Color32::WHITE,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Rect, pos2, vec2};

    #[test]
    fn cover_rect_wide_image() {
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 1000.0));
        let r = cover_rect(vec2(2000.0, 1000.0), screen);
        assert_eq!(r.size(), vec2(2000.0, 1000.0));
        assert_eq!(r.min, pos2(-500.0, 0.0));
    }

    #[test]
    fn cover_rect_tall_image() {
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 800.0));
        let r = cover_rect(vec2(100.0, 200.0), screen);
        assert_eq!(r.width(), 1280.0);
        assert_eq!(r.height(), 2560.0);
        assert_eq!(r.center(), screen.center());
    }

    #[test]
    fn load_background_missing_or_corrupt_returns_err() {
        let dir = tempfile::tempdir().unwrap();
        assert!(load_background(&dir.path().join("none.png")).is_err());
        let bad = dir.path().join("bad.png");
        std::fs::write(&bad, b"not an image").unwrap();
        assert!(load_background(&bad).is_err());
    }

    #[test]
    fn large_image_is_downscaled() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("wide.png");
        image::RgbaImage::new(5000, 100).save(&path).unwrap();
        let img = load_background(&path).unwrap();
        assert_eq!(img.resolution()[0], MAX_BACKGROUND_SIDE as usize);
        assert_eq!(img.resolution()[1], 77); // 100 * 3840 / 5000 = 76.8, rounded
    }

    #[test]
    fn load_image_respects_max_side() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tall.png");
        image::RgbaImage::new(300, 600).save(&path).unwrap();
        assert_eq!(load_image(&path, 256).unwrap().resolution(), [128, 256]);
    }

    #[test]
    fn small_image_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("s.png");
        image::RgbaImage::new(64, 32).save(&path).unwrap();
        assert_eq!(load_background(&path).unwrap().resolution(), [64, 32]);
    }

    #[test]
    fn sync_reloads_when_the_file_is_replaced() {
        // Choosing a new picture of the same type overwrites background.png
        // in place; the texture must follow.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("background.png");
        let ctx = egui::Context::default();
        let mut bg = Background::default();
        image::RgbaImage::new(2, 2).save(&path).unwrap();
        assert_eq!(bg.sync(&ctx, Some(&path)), None);
        assert_eq!(bg.texture.as_ref().unwrap().resolution(), [2, 2]);

        image::RgbaImage::new(4, 4).save(&path).unwrap();
        let later = std::time::SystemTime::now() + std::time::Duration::from_secs(10);
        std::fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(later)
            .unwrap();
        assert_eq!(bg.sync(&ctx, Some(&path)), None);
        assert_eq!(bg.texture.as_ref().unwrap().resolution(), [4, 4]);
    }
}
