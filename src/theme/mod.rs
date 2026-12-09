//! Themes: every colour and size the UI uses comes from a [`Theme`].
//!
//! A theme is a folder (`<vault>/.pecchi/themes/<id>/`) holding `theme.json`
//! plus optional files it points to (background image, font). Copying the
//! folder is all it takes to share a theme.

pub mod apply;
pub mod background;
pub mod store;

use eframe::egui::Color32;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A colour stored in JSON as `"#rrggbb"` or `"#rrggbbaa"` (easy to hand-edit).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HexColor(pub Color32);

impl HexColor {
    /// Parses `#rrggbb` or `#rrggbbaa` (case-insensitive).
    pub fn parse(text: &str) -> Result<HexColor, String> {
        let bad = || format!("\"{text}\" is not a colour like #8fc4ff or #8fc4ffcc");
        let hex = text.strip_prefix('#').ok_or_else(bad)?;
        if !(hex.len() == 6 || hex.len() == 8) || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(bad());
        }
        let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).map_err(|_| bad());
        let (r, g, b) = (byte(0)?, byte(2)?, byte(4)?);
        let a = if hex.len() == 8 { byte(6)? } else { 255 };
        Ok(HexColor(Color32::from_rgba_unmultiplied(r, g, b, a)))
    }

    /// Formats as `#rrggbb`, or `#rrggbbaa` when not fully opaque.
    pub fn to_hex(self) -> String {
        let [r, g, b, a] = self.0.to_srgba_unmultiplied();
        if a == 255 {
            format!("#{r:02x}{g:02x}{b:02x}")
        } else {
            format!("#{r:02x}{g:02x}{b:02x}{a:02x}")
        }
    }

    /// Shorthand used by the built-in themes; panics on a typo, which the
    /// `builtins_match_mockup` test would catch.
    fn lit(text: &str) -> HexColor {
        HexColor::parse(text).expect("built-in theme colour")
    }
}

impl Serialize for HexColor {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_hex())
    }
}

impl<'de> Deserialize<'de> for HexColor {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        HexColor::parse(&text).map_err(serde::de::Error::custom)
    }
}

/// Everything that decides how Pecchi looks. Stored as `theme.json`.
///
/// Any field missing from the file takes the value from the built-in dark
/// theme, so old or hand-written theme files keep working.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Theme {
    /// Name shown in the theme picker.
    pub name: String,
    /// Whether egui should use its dark base style (affects default widget shading).
    pub is_dark: bool,
    /// Window background (shown when there is no background image).
    pub background: HexColor,
    /// Colour of sidebar, cards and other panels (before opacity is applied).
    pub panel: HexColor,
    /// Main text colour.
    pub text: HexColor,
    /// Secondary text (status lines, hints).
    pub text_muted: HexColor,
    /// Highlight colour: selected item, primary buttons, icons.
    pub accent: HexColor,
    /// Text drawn on top of the accent colour.
    pub accent_text: HexColor,
    /// Thin outlines around panels and inputs.
    pub border: HexColor,
    /// 0.0 = panels fully see-through, 1.0 = solid. Lets the background show through.
    pub panel_opacity: f32,
    /// Corner rounding in points.
    pub rounding: f32,
    /// Base text size in points.
    pub font_size: f32,
    /// Base spacing between items in points.
    pub spacing: f32,
    /// Background image file, relative to the theme folder.
    pub background_image: Option<String>,
    /// Custom font file (.ttf/.otf), relative to the theme folder.
    pub font: Option<String>,
}

impl Default for Theme {
    fn default() -> Self {
        Theme::dark()
    }
}

impl Theme {
    /// The built-in dark theme (matches the approved mockup).
    pub fn dark() -> Theme {
        Theme {
            name: "Dark".into(),
            is_dark: true,
            background: HexColor::lit("#1c2a33"),
            panel: HexColor::lit("#0e1218"),
            text: HexColor::lit("#f0f2f5"),
            text_muted: HexColor::lit("#c3cad2"),
            accent: HexColor::lit("#8fc4ff"),
            accent_text: HexColor::lit("#0e1218"),
            border: HexColor::lit("#ffffff1a"),
            panel_opacity: 0.78,
            rounding: 8.0,
            font_size: 14.0,
            spacing: 8.0,
            background_image: None,
            font: None,
        }
    }

    /// The built-in light theme.
    pub fn light() -> Theme {
        Theme {
            name: "Light".into(),
            is_dark: false,
            background: HexColor::lit("#f4f4f1"),
            panel: HexColor::lit("#ffffff"),
            text: HexColor::lit("#1f2024"),
            text_muted: HexColor::lit("#55565e"),
            accent: HexColor::lit("#3d6ae0"),
            accent_text: HexColor::lit("#ffffff"),
            border: HexColor::lit("#d6d6cf"),
            panel_opacity: 0.9,
            ..Theme::dark()
        }
    }

    /// Keeps numbers in a range the UI can draw sensibly, whatever the file says.
    pub fn clamped(mut self) -> Theme {
        self.panel_opacity = self.panel_opacity.clamp(0.0, 1.0);
        self.rounding = self.rounding.clamp(0.0, 24.0);
        self.font_size = self.font_size.clamp(10.0, 24.0);
        self.spacing = self.spacing.clamp(2.0, 24.0);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_round_trip() {
        assert_eq!(HexColor::parse("#8fc4ff").unwrap().to_hex(), "#8fc4ff");
        assert_eq!(HexColor::parse("#FFFFFF1A").unwrap().to_hex(), "#ffffff1a");
        let json = serde_json::to_string(&HexColor::parse("#102030").unwrap()).unwrap();
        assert_eq!(json, "\"#102030\"");
        let back: HexColor = serde_json::from_str("\"#10203040\"").unwrap();
        assert_eq!(back.to_hex(), "#10203040");
    }

    #[test]
    fn hex_invalid() {
        assert!(HexColor::parse("8fc4ff").is_err());
        assert!(HexColor::parse("#zzz").is_err());
        assert!(HexColor::parse("#12345").is_err());
        assert!(serde_json::from_str::<HexColor>("\"red\"").is_err());
    }

    #[test]
    fn theme_json_partial_fills_defaults() {
        let t: Theme = serde_json::from_str(r##"{"name":"Mine","accent":"#ff0000"}"##).unwrap();
        assert_eq!(t.name, "Mine");
        assert_eq!(t.accent.to_hex(), "#ff0000");
        assert_eq!(t.background, Theme::dark().background);
    }

    #[test]
    fn clamped_limits() {
        let t = Theme {
            panel_opacity: 2.0,
            rounding: -3.0,
            font_size: 99.0,
            spacing: 0.0,
            ..Theme::dark()
        }
        .clamped();
        assert_eq!(
            (t.panel_opacity, t.rounding, t.font_size, t.spacing),
            (1.0, 0.0, 24.0, 2.0)
        );
    }

    #[test]
    fn builtins_match_mockup() {
        assert_eq!(Theme::dark().accent.to_hex(), "#8fc4ff");
        assert_eq!(Theme::dark().panel_opacity, 0.78);
        assert!(!Theme::light().is_dark);
        assert_eq!(Theme::light().background.to_hex(), "#f4f4f1");
    }
}
