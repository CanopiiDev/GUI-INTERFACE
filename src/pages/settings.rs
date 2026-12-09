//! Settings → Appearance and Theme editor: choose light or dark and which
//! theme each mode uses, edit the active theme live, and manage theme
//! folders.
//!
//! Every edit changes `cx.theme` directly, so the window updates while you
//! drag a slider; the app saves the theme ~0.5 s after the last change.

use crate::notices::NoticeKind;
use crate::os::open_in_file_manager;
use crate::pages::profile::subheading;
use crate::pages::{Action, AppContext};
use crate::settings::ThemeMode;
use crate::shell::widgets::{icon_text, tint};
use crate::theme::apply::semibold;
use crate::theme::store::ThemeEntry;
use crate::theme::{HexColor, Theme, mix};
use eframe::egui::{
    self, Color32, CornerRadius, Rect, RichText, Sense, Stroke, color_picker::Alpha, pos2, vec2,
};
use egui_phosphor::regular as icon;

/// Size of a theme card's preview.
const CARD_WIDTH: f32 = 168.0;
const CARD_PREVIEW: f32 = 96.0;

/// Settings → Appearance. `themes` are all theme folders with their
/// themes loaded (for the previews).
pub fn appearance(ui: &mut egui::Ui, cx: &mut AppContext, themes: &[(ThemeEntry, Theme)]) {
    let theme = cx.theme.clone();
    // The theme a mode uses, for its preview. The active one is the live,
    // possibly edited theme.
    let theme_for = |cx: &AppContext, mode: ThemeMode| -> Theme {
        let id = match mode {
            ThemeMode::Dark => &cx.settings.dark_theme,
            ThemeMode::Light => &cx.settings.light_theme,
        };
        if cx.settings.mode == mode {
            return cx.theme.clone();
        }
        themes.iter().find(|(e, _)| &e.id == id).map_or_else(
            || match mode {
                ThemeMode::Dark => Theme::dark(),
                ThemeMode::Light => Theme::light(),
            },
            |(_, t)| t.clone(),
        )
    };

    subheading(ui, &theme, "MODE");
    let gap = 16.0;
    let tile_width = ((ui.available_width() - gap) / 2.0).max(120.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (mode, label) in [(ThemeMode::Dark, "Dark"), (ThemeMode::Light, "Light")] {
            let preview = theme_for(cx, mode);
            let selected = cx.settings.mode == mode;
            if choice_tile(ui, &theme, &preview, label, selected, tile_width, 120.0) && !selected {
                cx.settings.mode = mode;
                cx.dirty.settings = true;
            }
        }
    });

    ui.add_space(24.0);
    let mode_name = match cx.settings.mode {
        ThemeMode::Dark => "DARK",
        ThemeMode::Light => "LIGHT",
    };
    subheading(ui, &theme, &format!("THEME FOR {mode_name} MODE"));
    let columns = (((ui.available_width() + 12.0) / (CARD_WIDTH + 12.0)).floor() as usize).max(1);
    for row in themes.chunks(columns) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            for (entry, loaded) in row {
                let active = entry.id == cx.theme_id;
                let preview = if active {
                    cx.theme.clone()
                } else {
                    loaded.clone()
                };
                if choice_tile(
                    ui,
                    &theme,
                    &preview,
                    &entry.name,
                    active,
                    CARD_WIDTH,
                    CARD_PREVIEW,
                ) && !active
                {
                    match cx.settings.mode {
                        ThemeMode::Dark => cx.settings.dark_theme = entry.id.clone(),
                        ThemeMode::Light => cx.settings.light_theme = entry.id.clone(),
                    }
                    cx.dirty.settings = true;
                }
            }
        });
        ui.add_space(12.0);
    }

    ui.add_space(12.0);
    subheading(ui, &theme, "TEXT SIZE");
    let mut size = cx.theme.font_size;
    if ui
        .add(
            egui::Slider::new(&mut size, 10.0..=24.0)
                .step_by(0.5)
                .suffix(" pt"),
        )
        .changed()
    {
        cx.theme.font_size = size;
        cx.dirty.theme = true;
    }

    ui.add_space(24.0);
    subheading(ui, &theme, "WALLPAPER");
    ui.label(
        RichText::new("A picture behind the whole window. It is copied into the theme's folder.")
            .color(theme.text_muted.0),
    );
    ui.add_space(4.0);
    if file_setting(
        ui,
        cx,
        "Wallpaper",
        &["png", "jpg", "jpeg", "webp"],
        "background",
        |t| &mut t.background_image,
    ) {
        cx.dirty.theme = true;
    }
}

/// A clickable tile: a mini preview of `preview` with `label` under it,
/// outlined in the accent colour when `selected`. Returns `true` when
/// clicked.
fn choice_tile(
    ui: &mut egui::Ui,
    theme: &Theme,
    preview: &Theme,
    label: &str,
    selected: bool,
    width: f32,
    preview_height: f32,
) -> bool {
    let (rect, response) =
        ui.allocate_exact_size(vec2(width, preview_height + 40.0), Sense::click());
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, label));
    let painter = ui.painter();
    let round = CornerRadius::same(8);
    painter.rect_filled(
        rect,
        round,
        mix(theme.main_color(), theme.rail_color(), 0.5),
    );
    let inner = Rect::from_min_size(
        rect.min + vec2(8.0, 8.0),
        vec2(width - 16.0, preview_height - 8.0),
    );
    mini_preview(painter, inner, preview);
    // A radio dot and the name under the preview.
    let dot = pos2(rect.left() + 18.0, rect.bottom() - 16.0);
    painter.circle_stroke(
        dot,
        7.0,
        Stroke::new(
            2.0,
            if selected {
                theme.accent.0
            } else {
                theme.text_muted.0
            },
        ),
    );
    if selected {
        painter.circle_filled(dot, 3.5, theme.accent.0);
    }
    painter.text(
        dot + vec2(14.0, 0.0),
        egui::Align2::LEFT_CENTER,
        label,
        semibold(theme.font_size),
        theme.text.0,
    );
    let border = if selected {
        Stroke::new(2.0, theme.accent.0)
    } else if response.hovered() {
        Stroke::new(1.0, tint(theme.text.0, 0.3))
    } else {
        Stroke::new(1.0, theme.border.0)
    };
    painter.rect_stroke(rect, round, border, egui::StrokeKind::Inside);
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

/// A tiny picture of Pecchi drawn in `theme`'s colours: rail, sidebar and
/// main area with a few placeholder lines and cards.
pub fn mini_preview(painter: &egui::Painter, rect: Rect, theme: &Theme) {
    let round = CornerRadius::same(6);
    painter.rect_filled(rect, round, theme.main_color());
    let h = rect.height();
    let rail = Rect::from_min_size(rect.min, vec2(rect.width() * 0.12, h));
    painter.rect_filled(
        rail,
        CornerRadius {
            nw: 6,
            sw: 6,
            ne: 0,
            se: 0,
        },
        theme.rail_color(),
    );
    let sidebar = Rect::from_min_size(rail.right_top(), vec2(rect.width() * 0.26, h));
    painter.rect_filled(sidebar, 0.0, theme.sidebar_color());
    // Rail buttons: the first in the accent colour.
    let r = (rail.width() * 0.3).min(h * 0.07);
    for i in 0..4 {
        let c = pos2(rail.center().x, rail.top() + r * 2.0 + i as f32 * r * 3.0);
        let fill = if i == 0 {
            theme.accent.0
        } else {
            mix(theme.sidebar_color(), theme.text.0, 0.15)
        };
        painter.circle_filled(c, r, fill);
    }
    // Sidebar lines, the first one highlighted.
    let line = |y: f32, width: f32, color: Color32| {
        let left = sidebar.left() + sidebar.width() * 0.12;
        let bar = Rect::from_min_size(pos2(left, y), vec2(width, (h * 0.05).max(2.0)));
        painter.rect_filled(bar, 2.0, color);
    };
    for i in 0..4 {
        let y = sidebar.top() + h * (0.12 + i as f32 * 0.13);
        let color = if i == 0 {
            theme.text.0
        } else {
            tint(theme.text_muted.0, 0.7)
        };
        line(y, sidebar.width() * if i == 0 { 0.7 } else { 0.55 }, color);
    }
    // Main area: a header line and two cards, one with an accent button.
    let main = Rect::from_min_max(sidebar.right_top(), rect.max).shrink(rect.width() * 0.04);
    painter.rect_filled(
        Rect::from_min_size(main.min, vec2(main.width() * 0.45, (h * 0.06).max(2.0))),
        2.0,
        tint(theme.text.0, 0.8),
    );
    let card_h = main.height() * 0.32;
    for i in 0..2 {
        let card = Rect::from_min_size(
            pos2(
                main.left(),
                main.top() + main.height() * 0.18 + i as f32 * (card_h + main.height() * 0.08),
            ),
            vec2(main.width(), card_h),
        );
        painter.rect_filled(card, 3.0, mix(theme.main_color(), theme.rail_color(), 0.6));
        if i == 0 {
            let button = Rect::from_min_size(
                card.left_bottom() + vec2(card.width() * 0.06, -card_h * 0.42),
                vec2(card.width() * 0.3, card_h * 0.26),
            );
            painter.rect_filled(button, 2.0, theme.accent.0);
        }
    }
}

/// Settings → Theme editor: every value of the active theme, plus the
/// theme files buttons. Returns `true` when a theme was added or the list
/// should be re-read.
pub fn theme_editor(ui: &mut egui::Ui, cx: &mut AppContext, new_name: &mut String) -> bool {
    let theme = cx.theme.clone();
    subheading(
        ui,
        &theme,
        &format!("EDITING \"{}\"", cx.theme.name.to_uppercase()),
    );
    theme_values(ui, cx);
    ui.add_space(24.0);
    subheading(ui, &theme, "THEME FILES");
    theme_files(ui, cx, new_name)
}

/// Live editor for every value of the active theme.
fn theme_values(ui: &mut egui::Ui, cx: &mut AppContext) {
    let mut changed = false;
    egui::Grid::new("theme-editor")
        .num_columns(2)
        .spacing([16.0, 8.0])
        .show(ui, |ui| {
            ui.label("Name");
            changed |= ui.text_edit_singleline(&mut cx.theme.name).changed();
            ui.end_row();

            ui.label("Dark theme");
            changed |= ui
                .checkbox(&mut cx.theme.is_dark, "Use dark base style")
                .on_hover_text("Affects how egui shades built-in controls")
                .changed();
            ui.end_row();

            let t = &mut *cx.theme;
            for (label, color, alpha) in [
                ("Background", &mut t.background, Alpha::Opaque),
                ("Panels", &mut t.panel, Alpha::Opaque),
                ("Text", &mut t.text, Alpha::Opaque),
                ("Muted text", &mut t.text_muted, Alpha::Opaque),
                ("Accent", &mut t.accent, Alpha::Opaque),
                ("Text on accent", &mut t.accent_text, Alpha::Opaque),
                ("Borders", &mut t.border, Alpha::OnlyBlend),
            ] {
                ui.label(label);
                changed |= color_row(ui, color, alpha);
                ui.end_row();
            }

            // Optional colours: "Auto" derives them from the ones above, so
            // a theme only needs the basics; untick it to pick your own.
            let derived = [
                t.rail_color(),
                t.sidebar_color(),
                t.main_color(),
                t.danger_color(),
                t.success_color(),
            ];
            let optional = [
                ("Icon rail", &mut t.rail),
                ("Sidebar", &mut t.sidebar),
                ("Main area", &mut t.main),
                ("Danger", &mut t.danger),
                ("Success", &mut t.success),
            ];
            for ((label, slot), auto_value) in optional.into_iter().zip(derived) {
                ui.label(label);
                ui.horizontal(|ui| {
                    let mut auto = slot.is_none();
                    if ui
                        .checkbox(&mut auto, "Auto")
                        .on_hover_text("Work this colour out from the panel and accent colours")
                        .changed()
                    {
                        *slot = (!auto).then_some(HexColor(auto_value));
                        changed = true;
                    }
                    if let Some(color) = slot {
                        changed |= color_row(ui, color, Alpha::Opaque);
                    }
                });
                ui.end_row();
            }

            ui.label("Panel opacity");
            changed |= ui
                .add(egui::Slider::new(&mut t.panel_opacity, 0.0..=1.0).step_by(0.01))
                .on_hover_text("How much of the background shows through panels")
                .changed();
            ui.end_row();
            ui.label("Corner rounding");
            changed |= ui
                .add(egui::Slider::new(&mut t.rounding, 0.0..=24.0).step_by(1.0))
                .changed();
            ui.end_row();
            ui.label("Text size");
            changed |= ui
                .add(egui::Slider::new(&mut t.font_size, 10.0..=24.0).step_by(0.5))
                .changed();
            ui.end_row();
            ui.label("Spacing");
            changed |= ui
                .add(egui::Slider::new(&mut t.spacing, 2.0..=24.0).step_by(1.0))
                .changed();
            ui.end_row();
        });

    ui.add_space(cx.theme.spacing);
    changed |= file_setting(
        ui,
        cx,
        "Background image",
        &["png", "jpg", "jpeg", "webp"],
        "background",
        |t| &mut t.background_image,
    );
    changed |= file_setting(ui, cx, "Font", &["ttf", "otf"], "font", |t| &mut t.font);

    if changed {
        cx.dirty.theme = true;
    }
}

/// A colour button plus its hex code (which can be typed into).
fn color_row(ui: &mut egui::Ui, color: &mut HexColor, alpha: Alpha) -> bool {
    ui.horizontal(|ui| {
        let mut changed =
            egui::color_picker::color_edit_button_srgba(ui, &mut color.0, alpha).changed();
        // The hex text is kept in egui's memory while typing, so a half-typed
        // code doesn't reset; it is applied once it parses.
        let id = ui.scope_id().with("hex");
        let mut text = ui
            .data_mut(|d| d.get_temp::<String>(id))
            .unwrap_or_else(|| color.to_hex());
        let response = ui.add(
            egui::TextEdit::singleline(&mut text)
                .desired_width(100.0)
                .font(egui::TextStyle::Monospace),
        );
        if response.changed()
            && let Ok(parsed) = HexColor::parse(text.trim())
        {
            *color = parsed;
            changed = true;
        }
        if response.has_focus() {
            ui.data_mut(|d| d.insert_temp(id, text));
        } else {
            ui.data_mut(|d| d.remove::<String>(id));
        }
        changed
    })
    .inner
}

/// "Choose…" / "Remove" for a file stored in the theme folder
/// (background image or font). Returns `true` when it changed.
fn file_setting(
    ui: &mut egui::Ui,
    cx: &mut AppContext,
    label: &str,
    extensions: &[&str],
    stem: &str,
    field: impl Fn(&mut crate::theme::Theme) -> &mut Option<String>,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(format!("{label}:"));
        let current = field(cx.theme).clone();
        ui.label(RichText::new(current.as_deref().unwrap_or("none")).color(cx.theme.text_muted.0));
        if ui.button("Choose…").clicked()
            && let Some(src) = rfd::FileDialog::new()
                .add_filter(label, extensions)
                .pick_file()
        {
            match cx
                .store
                .import_file(cx.theme_id, &src, stem, current.as_deref())
            {
                Ok(name) => {
                    *field(cx.theme) = Some(name);
                    changed = true;
                }
                Err(e) => cx.notices.push(
                    NoticeKind::Error,
                    format!("Couldn't copy {}: {e}", src.display()),
                ),
            }
        }
        if current.is_some() && ui.button("Remove").clicked() {
            *field(cx.theme) = None;
            changed = true;
        }
    });
    changed
}

/// Save as new / duplicate / reset / open folder. Returns `true` when a
/// theme was added (so the list must be re-read).
fn theme_files(ui: &mut egui::Ui, cx: &mut AppContext, new_name: &mut String) -> bool {
    let mut added = false;
    let help = "Each theme is a folder. To share one, copy its folder; \
                to install one, put the folder in the themes folder.";
    ui.label(RichText::new(help).color(cx.theme.text_muted.0));
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(new_name)
                .hint_text("New theme name")
                .desired_width(200.0),
        );
        let ok = !new_name.trim().is_empty();
        if ui
            .add_enabled(ok, egui::Button::new("Save as new theme"))
            .clicked()
        {
            cx.actions
                .push(Action::SaveThemeAs(new_name.trim().to_string()));
            new_name.clear();
            added = true;
        }
    });
    ui.horizontal(|ui| {
        if ui
            .button(icon_text(icon::COPY, "Duplicate", cx.theme.font_size))
            .clicked()
        {
            cx.actions.push(Action::DuplicateTheme);
            added = true;
        }
        let builtin = crate::theme::store::is_builtin(cx.theme_id);
        if ui
            .add_enabled(builtin, egui::Button::new("Reset to default"))
            .on_disabled_hover_text("Only the built-in Dark and Light themes can be reset")
            .clicked()
        {
            cx.actions.push(Action::ResetTheme);
        }
        if ui
            .button(icon_text(
                icon::FOLDER_OPEN,
                "Open themes folder",
                cx.theme.font_size,
            ))
            .clicked()
        {
            open_folder(cx, cx.store.dir().to_path_buf());
        }
        if ui.button("Reload list").clicked() {
            added = true;
        }
    });
    added
}

/// Opens a folder in the file manager, reporting failures as a notice.
fn open_folder(cx: &mut AppContext, path: std::path::PathBuf) {
    if let Err(e) = open_in_file_manager(&path) {
        cx.notices.push(
            NoticeKind::Error,
            format!("Couldn't open {}: {e}", path.display()),
        );
    }
}
