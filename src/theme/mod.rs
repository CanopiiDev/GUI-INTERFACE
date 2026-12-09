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
    /// Far-left icon rail. Derived from `panel` when not set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rail: Option<HexColor>,
    /// Sidebar column. `panel` when not set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sidebar: Option<HexColor>,
    /// Main content area. Derived from `panel` when not set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub main: Option<HexColor>,
    /// Errors and destructive buttons.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub danger: Option<HexColor>,
    /// Success messages.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub success: Option<HexColor>,
}

/// Mixes `a` towards `b` by `t` (clamped to 0..1), channel by channel,
/// alpha included. Used to derive shades from the theme's base colours.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    let [ar, ag, ab, aa] = a.to_srgba_unmultiplied();
    let [br, bg, bb, ba] = b.to_srgba_unmultiplied();
    Color32::from_rgba_unmultiplied(f(ar, br), f(ag, bg), f(ab, bb), f(aa, ba))
}

impl Default for Theme {
    fn default() -> Self {
        Theme::dark()
    }
}

impl Theme {
    /// The built-in dark theme: three surface levels like Discord's (rail
    /// darkest, sidebar, main area lightest) with Pecchi's peach accent.
    pub fn dark() -> Theme {
        Theme {
            name: "Dark".into(),
            is_dark: true,
            background: HexColor::lit("#111214"),
            panel: HexColor::lit("#1f2126"),
            text: HexColor::lit("#f2f3f5"),
            text_muted: HexColor::lit("#a3a7b2"),
            accent: HexColor::lit("#ff8a65"),
            accent_text: HexColor::lit("#1d1411"),
            border: HexColor::lit("#ffffff14"),
            panel_opacity: 0.92,
            rounding: 8.0,
            font_size: 14.0,
            spacing: 8.0,
            background_image: None,
            font: None,
            rail: Some(HexColor::lit("#17181c")),
            sidebar: None,
            main: Some(HexColor::lit("#26282e")),
            danger: None,
            success: None,
        }
    }

    /// The built-in light theme: the same layout with a deeper coral accent
    /// (white text on it stays readable).
    pub fn light() -> Theme {
        Theme {
            name: "Light".into(),
            is_dark: false,
            background: HexColor::lit("#e4e4e8"),
            panel: HexColor::lit("#f2f2f4"),
            text: HexColor::lit("#1d1e22"),
            text_muted: HexColor::lit("#5e616b"),
            accent: HexColor::lit("#d14a26"),
            accent_text: HexColor::lit("#ffffff"),
            border: HexColor::lit("#0000001a"),
            panel_opacity: 0.96,
            rail: Some(HexColor::lit("#e3e3e7")),
            main: Some(HexColor::lit("#ffffff")),
            ..Theme::dark()
        }
    }

    /// Colour of the far-left icon rail: set in the file, or `panel` a
    /// quarter of the way to black.
    pub fn rail_color(&self) -> Color32 {
        self.rail
            .map_or_else(|| mix(self.panel.0, Color32::BLACK, 0.25), |c| c.0)
    }

    /// Colour of the sidebar column: set in the file, or `panel`.
    pub fn sidebar_color(&self) -> Color32 {
        self.sidebar.unwrap_or(self.panel).0
    }

    /// Colour of the main content area: set in the file, or `panel` nudged
    /// slightly towards the text colour (one level "up").
    pub fn main_color(&self) -> Color32 {
        self.main
            .map_or_else(|| mix(self.panel.0, self.text.0, 0.05), |c| c.0)
    }

    /// Colour for errors and destructive buttons.
    pub fn danger_color(&self) -> Color32 {
        self.danger.unwrap_or(HexColor::lit("#e5484d")).0
    }

    /// Colour for success messages.
    pub fn success_color(&self) -> Color32 {
        self.success.unwrap_or(HexColor::lit("#30a46c")).0
    }

    /// The first built-in dark theme (Pecchi 0.1), kept only to recognise
    /// built-ins the user never changed so they can be upgraded.
    pub fn v1_dark() -> Theme {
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
            rail: None,
            sidebar: None,
            main: None,
            danger: None,
            success: None,
        }
    }

    /// The first built-in light theme (Pecchi 0.1); see [`Theme::v1_dark`].
    pub fn v1_light() -> Theme {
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
            ..Theme::v1_dark()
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
        let dark = Theme::dark();
        assert_eq!(dark.accent.to_hex(), "#ff8a65");
        assert_eq!(dark.accent_text.to_hex(), "#1d1411");
        assert_eq!(dark.rail.map(HexColor::to_hex).as_deref(), Some("#17181c"));
        assert_eq!(dark.main.map(HexColor::to_hex).as_deref(), Some("#26282e"));
        assert_eq!(dark.panel.to_hex(), "#1f2126");
        assert_eq!(dark.panel_opacity, 0.92);
        let light = Theme::light();
        assert!(!light.is_dark);
        assert_eq!(light.accent.to_hex(), "#d14a26");
        assert_eq!(light.background.to_hex(), "#e4e4e8");
        assert_eq!(light.main.map(HexColor::to_hex).as_deref(), Some("#ffffff"));
    }

    #[test]
    fn mix_endpoints() {
        let (a, b) = (
            Color32::from_rgb(10, 20, 30),
            Color32::from_rgb(200, 100, 0),
        );
        assert_eq!(mix(a, b, 0.0), a);
        assert_eq!(mix(a, b, 1.0), b);
        assert_eq!(mix(a, b, 2.0), b, "t is clamped");
    }

    #[test]
    fn old_theme_json_derives_surfaces() {
        let t: Theme = serde_json::from_str(r##"{"panel":"#202020","text":"#ffffff"}"##).unwrap();
        assert_eq!(t.rail, None);
        let panel = Color32::from_rgb(0x20, 0x20, 0x20);
        assert_eq!(t.rail_color(), mix(panel, Color32::BLACK, 0.25));
        assert_eq!(t.sidebar_color(), panel);
        assert_eq!(t.main_color(), mix(panel, Color32::WHITE, 0.05));
        assert_eq!(HexColor(t.danger_color()).to_hex(), "#e5484d");
        assert_eq!(HexColor(t.success_color()).to_hex(), "#30a46c");
        // Saving doesn't add keys the file didn't have.
        let saved = serde_json::to_string(&t).unwrap();
        assert!(!saved.contains("\"rail\""), "{saved}");
    }

    #[test]
    fn explicit_surface_wins() {
        let t = Theme {
            rail: Some(HexColor::lit("#010203")),
            danger: Some(HexColor::lit("#aa0000")),
            ..Theme::dark()
        };
        assert_eq!(t.rail_color(), Color32::from_rgb(1, 2, 3));
        assert_eq!(t.danger_color(), Color32::from_rgb(0xaa, 0, 0));
    }
}
