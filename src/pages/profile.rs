//! The profile editor: avatar, display name and bio. This is Pecchi's
//! "account" — it only exists in your vault, nothing goes online.

use crate::notices::NoticeKind;
use crate::pages::{AppContext, Page, PageId};
use crate::profile::avatar_file_name;
use crate::shell::widgets::{avatar, card_frame};
use crate::theme::apply::semibold;
use crate::vault::safe_child;
use eframe::egui::{self, RichText};
use egui_phosphor::regular as icon;
use std::fs;

/// The Profile page.
#[derive(Default)]
pub struct ProfilePage;

impl Page for ProfilePage {
    fn id(&self) -> PageId {
        PageId::Profile
    }
    fn title(&self) -> &str {
        "Profile"
    }
    fn icon(&self) -> &'static str {
        icon::USER_CIRCLE
    }
    fn in_sidebar(&self) -> bool {
        false
    }

    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut AppContext) {
        let theme = cx.theme.clone();
        ui.label(RichText::new("Profile").font(semibold(theme.font_size * 1.8)));
        ui.add_space(theme.spacing);
        card_frame(&theme).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                avatar(ui, &theme, cx.avatar, cx.profile.display_name(), 96.0);
                ui.vertical(|ui| {
                    if ui.button("Choose picture…").clicked() {
                        choose_avatar(cx);
                    }
                    if cx.profile.avatar.is_some() && ui.button("Remove picture").clicked() {
                        remove_avatar(cx);
                    }
                });
            });
            ui.add_space(theme.spacing);
            egui::Grid::new("profile-fields")
                .num_columns(2)
                .spacing([16.0, 8.0])
                .show(ui, |ui| {
                    ui.label("Name");
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut cx.profile.name)
                                .hint_text("What should Pecchi call you?")
                                .desired_width(320.0),
                        )
                        .changed()
                    {
                        cx.dirty.profile = true;
                    }
                    ui.end_row();
                    ui.label("Bio");
                    if ui
                        .add(
                            egui::TextEdit::multiline(&mut cx.profile.bio)
                                .hint_text("A few words about you")
                                .desired_width(320.0)
                                .desired_rows(4),
                        )
                        .changed()
                    {
                        cx.dirty.profile = true;
                    }
                    ui.end_row();
                });
            ui.add_space(theme.spacing);
            ui.label(
                RichText::new("Your profile is stored only in your vault folder.")
                    .small()
                    .color(theme.text_muted.0),
            );
        });
    }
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
