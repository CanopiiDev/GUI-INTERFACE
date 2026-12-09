//! Turns a [`Theme`] into egui's own style settings, and installs fonts.
//!
//! This is the only place that maps theme values onto egui; UI code reads
//! colours from the theme (or from egui's style) and never hard-codes them.

use crate::theme::{Theme, mix};
use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle};
use std::path::Path;
use std::sync::Arc;

/// Name of the bold-ish font family used for headings and card titles.
pub const SEMIBOLD: &str = "semibold";

/// Name of the font family that contains only the Phosphor icon font.
/// Standalone icons must use it (see [`icon_font`]).
pub const ICONS: &str = "icons";

/// Inter, bundled into the binary (SIL Open Font License, see assets/fonts).
const INTER_REGULAR: &[u8] = include_bytes!("../../assets/fonts/Inter-Regular.ttf");
const INTER_SEMIBOLD: &[u8] = include_bytes!("../../assets/fonts/Inter-SemiBold.ttf");

/// Installs Inter (regular + semibold), the Phosphor icon font and, if given
/// and readable, the theme's custom font (which then takes priority for text).
/// Returns an error text when the custom font could not be read or is not a
/// valid font; the app then runs without it.
pub fn install_fonts(ctx: &egui::Context, custom_font: Option<&Path>) -> Option<String> {
    let mut problem = None;
    let custom = custom_font.and_then(|path| match std::fs::read(path) {
        Ok(bytes) => match check_font(&bytes) {
            Ok(()) => Some(bytes),
            Err(e) => {
                problem = Some(format!("Couldn't use font {}: {e}", path.display()));
                None
            }
        },
        Err(e) => {
            problem = Some(format!("Couldn't load font {}: {e}", path.display()));
            None
        }
    });
    ctx.set_fonts(font_definitions(custom));
    problem
}

/// Checks that `bytes` is a font egui can use, with the same two parsers
/// egui uses. egui panics on a font it can't parse, so this must pass
/// before a font file from a theme is installed.
fn check_font(bytes: &[u8]) -> Result<(), String> {
    skrifa::FontRef::from_index(bytes, 0).map_err(|e| format!("not a TTF/OTF font ({e})"))?;
    harfrust::Font::new(bytes.to_vec(), 0).ok_or("not a TTF/OTF font")?;
    Ok(())
}

/// Builds the font setup: for normal text the custom font (if any), then
/// Inter, then egui's defaults; a `semibold` family the same way with Inter
/// SemiBold in front; and the Phosphor icon font.
pub fn font_definitions(custom: Option<Vec<u8>>) -> egui::FontDefinitions {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "inter".into(),
        Arc::new(egui::FontData::from_static(INTER_REGULAR)),
    );
    fonts.font_data.insert(
        "inter-semibold".into(),
        Arc::new(egui::FontData::from_static(INTER_SEMIBOLD)),
    );

    let proportional = fonts.families.entry(FontFamily::Proportional).or_default();
    proportional.insert(0, "inter".into());
    if let Some(bytes) = custom {
        fonts
            .font_data
            .insert("custom".into(), Arc::new(egui::FontData::from_owned(bytes)));
        // Custom font first; Inter stays as fallback for missing glyphs.
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "custom".into());
    }

    // Semibold family: Inter SemiBold, falling back to the regular chain.
    let mut semibold = vec!["inter-semibold".to_string()];
    semibold.extend(fonts.families[&FontFamily::Proportional].iter().cloned());
    fonts
        .families
        .insert(FontFamily::Name(SEMIBOLD.into()), semibold);

    // Icons. Phosphor is added after the first text font, so an icon
    // mixed into a label ("+ New") still renders. But Inter has its own
    // glyphs at some of Phosphor's code points, so standalone icons use the
    // separate `icons` family, which contains Phosphor only.
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    if let Some(list) = fonts.families.get_mut(&FontFamily::Name(SEMIBOLD.into())) {
        list.push("phosphor".into());
    }
    fonts
        .families
        .insert(FontFamily::Name(ICONS.into()), vec!["phosphor".into()]);
    fonts
}

/// The icon font at `size` points. Use it for every standalone icon.
pub fn icon_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(ICONS.into()))
}

/// A semibold font at `size` points (headings, card titles).
pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(SEMIBOLD.into()))
}

/// The panel colour with the theme's opacity applied, so the background
/// shows through sidebar and cards.
pub fn panel_fill(theme: &Theme) -> Color32 {
    with_opacity(theme.panel.0, theme.panel_opacity)
}

/// `color` with its alpha replaced by `opacity` (0..1), so the wallpaper can
/// show through a surface.
pub fn with_opacity(color: Color32, opacity: f32) -> Color32 {
    let [r, g, b, _] = color.to_srgba_unmultiplied();
    let alpha = (opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgba_unmultiplied(r, g, b, alpha)
}

/// egui colours for `theme`.
pub fn visuals_for(theme: &Theme) -> egui::Visuals {
    let mut v = if theme.is_dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    let radius = CornerRadius::same(theme.rounding.round() as u8);
    let panel = panel_fill(theme);
    let text = theme.text.0;
    let border = Stroke::new(1.0, theme.border.0);
    // Widget backgrounds: the panel colour nudged towards the text colour.
    let widget_bg = mix(theme.panel.0, text, 0.10);
    let hover_bg = mix(theme.panel.0, text, 0.18);
    let active_bg = mix(theme.panel.0, text, 0.26);

    // No global text override: labels use widgets.*.fg_stroke (set below),
    // and selected items use selection.stroke (text on accent).
    v.override_text_color = None;
    v.weak_text_color = Some(theme.text_muted.0);
    v.hyperlink_color = theme.accent.0;
    v.selection.bg_fill = theme.accent.0;
    v.selection.stroke = Stroke::new(1.0, theme.accent_text.0);
    // Panels default to the main-area colour; popups and windows use the
    // sidebar colour, like menus in Discord.
    v.panel_fill = with_opacity(theme.main_color(), theme.panel_opacity);
    v.window_fill = theme.sidebar_color();
    v.window_stroke = border;
    v.window_corner_radius = radius;
    v.menu_corner_radius = radius;
    // Text fields are sunk into the darkest surface, as in Discord.
    v.extreme_bg_color = theme.rail_color();
    v.text_edit_bg_color = Some(theme.rail_color());
    v.error_fg_color = theme.danger_color();
    v.warn_fg_color = mix(theme.danger_color(), Color32::YELLOW, 0.5);
    v.faint_bg_color = widget_bg;

    for (w, bg) in [
        (&mut v.widgets.noninteractive, panel),
        (&mut v.widgets.inactive, widget_bg),
        (&mut v.widgets.hovered, hover_bg),
        (&mut v.widgets.active, active_bg),
        (&mut v.widgets.open, hover_bg),
    ] {
        w.bg_fill = bg;
        w.weak_bg_fill = bg;
        w.corner_radius = radius;
        w.fg_stroke = Stroke::new(1.0, text);
    }
    v.widgets.noninteractive.bg_stroke = border;
    v.widgets.inactive.bg_stroke = border;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, theme.accent.0);
    v.widgets.active.bg_stroke = Stroke::new(1.0, theme.accent.0);
    v
}

/// A full egui style (colours, text sizes, spacing) for `theme`.
pub fn style_for(theme: &Theme) -> egui::Style {
    let mut style = egui::Style {
        visuals: visuals_for(theme),
        ..Default::default()
    };
    let size = theme.font_size;
    style.text_styles = [
        (TextStyle::Small, FontId::proportional(size * 0.85)),
        (TextStyle::Body, FontId::proportional(size)),
        (TextStyle::Button, FontId::proportional(size)),
        (TextStyle::Monospace, FontId::monospace(size)),
        (TextStyle::Heading, semibold(size * 1.6)),
    ]
    .into();
    let gap = theme.spacing;
    style.spacing.item_spacing = egui::vec2(gap, gap);
    style.spacing.button_padding = egui::vec2(gap * 1.5, gap * 0.75);
    style.spacing.interact_size.y = (size * 2.0).max(28.0);
    style
}

/// Makes `theme` the active look for the whole app.
pub fn apply(ctx: &egui::Context, theme: &Theme) {
    let style = style_for(theme);
    // Use the same style whether egui thinks it is in dark or light mode,
    // and tell egui which one we are, so built-in widgets shade correctly.
    ctx.set_theme(if theme.is_dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    });
    ctx.all_styles_mut(|s| *s = style.clone());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Theme;

    #[test]
    fn icons_have_their_own_family() {
        // Inter has glyphs in the private-use area Phosphor uses, and Phosphor
        // has glyphs for a–z, so neither may shadow the other: standalone
        // icons use a family that contains only Phosphor…
        let fonts = font_definitions(None);
        assert_eq!(
            fonts.families[&FontFamily::Name(ICONS.into())],
            ["phosphor"]
        );
        assert_eq!(icon_font(18.0).family, FontFamily::Name(ICONS.into()));
        // …and text families list their text fonts before Phosphor.
        for family in [FontFamily::Proportional, FontFamily::Name(SEMIBOLD.into())] {
            let list = &fonts.families[&family];
            assert!(list.iter().any(|f| f == "phosphor"), "{family:?}");
            assert_ne!(list[0], "phosphor", "{family:?}");
        }
    }

    #[test]
    fn panel_fill_uses_opacity() {
        let t = Theme {
            panel_opacity: 0.5,
            ..Theme::dark()
        };
        let a = panel_fill(&t).a();
        assert!((127..=129).contains(&a), "alpha was {a}");
        assert_eq!(
            panel_fill(&Theme {
                panel_opacity: 1.0,
                ..Theme::dark()
            })
            .a(),
            255
        );
    }

    #[test]
    fn visuals_follow_theme() {
        let light = Theme::light();
        let v = visuals_for(&light);
        assert!(!v.dark_mode);
        assert_eq!(v.selection.bg_fill, light.accent.0);
        // Popups use the sidebar colour; panels the main-area colour.
        assert_eq!(v.window_fill, light.sidebar_color());
        assert_eq!(
            v.panel_fill,
            with_opacity(light.main_color(), light.panel_opacity)
        );
        assert_eq!(v.text_edit_bg_color, Some(light.rail_color()));
        assert_eq!(v.error_fg_color, light.danger_color());
        // Text colour comes from the widget styles, not a global override,
        // so selected items can use "text on accent" instead.
        assert_eq!(v.override_text_color, None);
        assert_eq!(v.widgets.noninteractive.fg_stroke.color, light.text.0);
        assert_eq!(v.selection.stroke.color, light.accent_text.0);
    }

    #[test]
    fn style_uses_theme_sizes() {
        let t = Theme {
            font_size: 16.0,
            spacing: 10.0,
            ..Theme::dark()
        };
        let s = style_for(&t);
        assert_eq!(s.text_styles[&egui::TextStyle::Body].size, 16.0);
        assert_eq!(s.text_styles[&egui::TextStyle::Heading].size, 16.0 * 1.6);
        assert_eq!(s.spacing.item_spacing, egui::vec2(10.0, 10.0));
    }

    #[test]
    fn a_broken_font_file_is_reported_and_not_installed() {
        // egui panics on a font it can't parse, so a bad file must be caught
        // before it gets there.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("font.ttf");
        std::fs::write(&path, b"not a font").unwrap();
        let ctx = egui::Context::default();
        let problem = install_fonts(&ctx, Some(&path));
        assert!(problem.is_some_and(|p| p.contains("font.ttf")));
        // Drawing text must not panic.
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.label("hello");
        });
        output.textures_delta.clear(); // no renderer in a test
    }

    #[test]
    fn a_real_font_file_is_accepted() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("font.ttf");
        std::fs::write(&path, INTER_SEMIBOLD).unwrap();
        assert_eq!(install_fonts(&egui::Context::default(), Some(&path)), None);
    }
}
