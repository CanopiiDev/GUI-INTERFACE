//! Settings → My profile: avatar, display name and bio. This is Pecchi's
//! "account" — it only exists in your vault, nothing goes online.

use crate::notices::NoticeKind;
use crate::pages::AppContext;
use crate::profile::avatar_file_name;
use crate::shell::profile_card;
use crate::shell::widgets::avatar;
use crate::theme::Theme;
use crate::theme::apply::semibold;
use crate::vault::safe_child;
use eframe::egui::{self, RichText};
use std::fs;

/// Settings → My profile: the editor on the left, a live preview of the
/// profile card on the right (it moves below on narrow windows).
pub fn profile_section(ui: &mut egui::Ui, cx: &mut AppContext) {
    let theme = cx.theme.clone();
    let preview_width = 300.0;
    let side_by_side = ui.available_width() >= 300.0 + 24.0 + preview_width;
    let editor_width = if side_by_side {
        ui.available_width() - preview_width - 24.0
    } else {
        ui.available_width()
    };
    let editor = |ui: &mut egui::Ui, cx: &mut AppContext| {
        ui.vertical(|ui| {
            ui.set_width(editor_width);
            subheading(ui, &theme, "PICTURE");
            ui.horizontal(|ui| {
                avatar(ui, &theme, cx.avatar, cx.profile.display_name(), 80.0);
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.add_space(14.0);
                    if ui.button("Choose picture…").clicked() {
                        choose_avatar(cx);
                    }
                    if cx.profile.avatar.is_some() && ui.button("Remove picture").clicked() {
                        remove_avatar(cx);
                    }
                });
            });
            ui.add_space(20.0);
            subheading(ui, &theme, "DISPLAY NAME");
            if ui
                .add(
                    egui::TextEdit::singleline(&mut cx.profile.name)
                        .hint_text("What should Pecchi call you?")
                        .desired_width(f32::INFINITY)
                        .margin(egui::Margin::symmetric(10, 8)),
                )
                .changed()
            {
                cx.dirty.profile = true;
            }
            ui.add_space(20.0);
            subheading(ui, &theme, "ABOUT ME");
            if ui
                .add(
                    egui::TextEdit::multiline(&mut cx.profile.bio)
                        .hint_text("A few words about you")
                        .desired_width(f32::INFINITY)
                        .desired_rows(4)
                        .margin(egui::Margin::symmetric(10, 8)),
                )
                .changed()
            {
                cx.dirty.profile = true;
            }
            ui.add_space(12.0);
            ui.label(
                RichText::new(
                    "Your profile is stored only in your vault folder. Nothing goes online.",
                )
                .small()
                .color(theme.text_muted.0),
            );
        });
    };
    let preview = |ui: &mut egui::Ui, cx: &mut AppContext| {
        ui.vertical(|ui| {
            subheading(ui, &theme, "PREVIEW");
            // The preview's button does nothing: you are already here.
            profile_card::card(ui, &theme, cx.profile, cx.avatar);
        });
    };
    if side_by_side {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 24.0;
            editor(ui, cx);
            preview(ui, cx);
        });
    } else {
        editor(ui, cx);
        ui.add_space(24.0);
        preview(ui, cx);
    }
}

/// A small uppercase muted label above a group of settings.
pub fn subheading(ui: &mut egui::Ui, theme: &Theme, text: &str) {
    ui.label(
        RichText::new(text)
            .font(semibold(theme.font_size - 2.0))
            .color(theme.text_muted.0),
    );
    ui.add_space(6.0);
}

/// Lets the user pick a picture and copies it into `.pecchi/` as `avatar.<ext>`.
fn choose_avatar(cx: &mut AppContext) {
    let Some(src) = rfd::FileDialog::new()
        .add_filter("Picture", &["png", "jpg", "jpeg", "webp"])
        .pick_file()
    else {
        return;
    };
    let name = avatar_file_name(&src);
    match fs::copy(&src, cx.vault.data_dir().join(&name)) {
        Ok(_) => {
            // A previous avatar with another extension is no longer needed.
            if let Some(old) = cx
                .profile
                .avatar
                .replace(name.clone())
                .filter(|old| *old != name)
            {
                remove_old_avatar(cx, &old);
            }
            cx.dirty.profile = true;
        }
        Err(e) => cx.notices.push(
            NoticeKind::Error,
            format!("Couldn't copy {}: {e}", src.display()),
        ),
    }
}

/// Deletes the previous avatar file, but only if its name (from
/// profile.json) is a plain file name inside `.pecchi`: a hand-edited
/// profile could point at a picture elsewhere that must not be deleted.
fn remove_old_avatar(cx: &AppContext, old: &str) {
    if let Some(path) = safe_child(&cx.vault.data_dir(), old) {
        let _ = fs::remove_file(path);
    }
}

/// Removes the avatar picture (file and reference).
fn remove_avatar(cx: &mut AppContext) {
    if let Some(old) = cx.profile.avatar.take() {
        remove_old_avatar(cx, &old);
        cx.dirty.profile = true;
    }
}
