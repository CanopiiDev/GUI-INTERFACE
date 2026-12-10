//! The mini profile card that pops up above the user panel when you click
//! your avatar, like Discord's: a coloured banner, a big avatar overlapping
//! it, your name and bio, and an "Edit profile" button.

use crate::profile::Profile;
use crate::shell::widgets::avatar_at;
use crate::theme::apply::semibold;
use crate::theme::{Theme, mix};
use eframe::egui::{self, Align2, Color32, CornerRadius, Rect, Sense, vec2};

/// Width of the card.
const WIDTH: f32 = 300.0;
/// Height of the banner along the top.
const BANNER: f32 = 60.0;
/// Size of the avatar, and the ring around it in the card's colour.
const AVATAR: f32 = 80.0;
const RING: f32 = 6.0;
/// Corner radius of the card.
const ROUND: u8 = 8;

/// Whether the card is open. Lives in the app; toggled by the user panel.
#[derive(Default)]
pub struct ProfileCard {
    pub open: bool,
}

impl ProfileCard {
    /// Draws the card (if open) above `anchor`, the user panel's avatar
    /// button. Closes on a click outside the card or the anchor (`Esc` is
    /// handled by the app's layer stack). Returns `true` when "Edit
    /// profile" was clicked (the card closes then too).
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        theme: &Theme,
        profile: &Profile,
        picture: Option<&egui::TextureHandle>,
        anchor: Rect,
    ) -> bool {
        if !self.open {
            return false;
        }
        let mut edit = false;
        let area = egui::Area::new(egui::Id::unique("profile-card"))
            .order(egui::Order::Foreground)
            .fixed_pos(anchor.left_top() + vec2(0.0, -8.0))
            .pivot(Align2::LEFT_BOTTOM)
            .show(ctx, |ui| {
                edit = card(ui, theme, profile, picture);
            });

        // A click anywhere else closes the card. The anchor is left out so
        // its own click can toggle the card instead.
        let card = area.response.rect;
        let clicked_outside = ctx.input(|i| {
            i.pointer.any_pressed()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|p| !card.contains(p) && !anchor.contains(p))
        });
        if edit || clicked_outside {
            self.open = false;
        }
        edit
    }
}

/// Draws the whole card (also used as the live preview in Settings).
/// Returns `true` when "Edit profile" was clicked.
pub fn card(
    ui: &mut egui::Ui,
    theme: &Theme,
    profile: &Profile,
    picture: Option<&egui::TextureHandle>,
) -> bool {
    let card_fill = theme.rail_color();
    egui::Frame::new()
        .fill(card_fill)
        .stroke(egui::Stroke::new(1.0, theme.border.0))
        .corner_radius(CornerRadius::same(ROUND))
        .shadow(egui::Shadow {
            offset: [0, 8],
            blur: 24,
            spread: 0,
            color: Color32::from_black_alpha(100),
        })
        .show(ui, |ui| {
            ui.set_width(WIDTH);
            contents(ui, theme, profile, picture, card_fill)
        })
        .inner
}

/// Banner, avatar, name, bio and the button. Returns `true` on "Edit profile".
fn contents(
    ui: &mut egui::Ui,
    theme: &Theme,
    profile: &Profile,
    picture: Option<&egui::TextureHandle>,
    card_fill: Color32,
) -> bool {
    let top = ui.max_rect().left_top();
    // The banner along the top, in the accent colour.
    let banner = Rect::from_min_size(top, vec2(WIDTH, BANNER));
    let rounded_top = CornerRadius {
        nw: ROUND,
        ne: ROUND,
        sw: 0,
        se: 0,
    };
    ui.painter()
        .rect_filled(banner, rounded_top, theme.accent.0);

    // The avatar sits on the banner's bottom edge, with a ring in the
    // card's colour so it looks cut out of the banner.
    let center = egui::pos2(top.x + 16.0 + AVATAR / 2.0, banner.bottom());
    ui.painter()
        .circle_filled(center, AVATAR / 2.0 + RING, card_fill);
    avatar_at(
        ui,
        Rect::from_center_size(center, vec2(AVATAR, AVATAR)),
        theme,
        picture,
        profile.display_name(),
    );
    ui.allocate_exact_size(vec2(WIDTH, BANNER + AVATAR / 2.0 + 12.0), Sense::hover());

    let mut edit = false;
    egui::Frame::new()
        .inner_margin(egui::Margin {
            left: 16,
            right: 16,
            top: 0,
            bottom: 16,
        })
        .show(ui, |ui| {
            ui.set_width(WIDTH - 32.0);
            ui.label(
                egui::RichText::new(profile.display_name())
                    .font(semibold(theme.font_size + 6.0))
                    .color(theme.text.0),
            );
            let bio = profile.bio.trim();
            if !bio.is_empty() {
                ui.add_space(4.0);
                ui.add(egui::Label::new(egui::RichText::new(bio).color(theme.text.0)).wrap());
            }
            ui.add_space(12.0);
            let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
            ui.painter()
                .rect_filled(line, 0.0, mix(card_fill, theme.text.0, 0.12));
            ui.add_space(12.0);
            // A full-width accent button with its label centred.
            let (rect, response) =
                ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Button, true, "Edit profile")
            });
            let fill = if response.hovered() {
                mix(theme.accent.0, Color32::BLACK, 0.12)
            } else {
                theme.accent.0
            };
            ui.painter().rect_filled(rect, 4.0, fill);
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                "Edit profile",
                semibold(theme.font_size),
                theme.accent_text.0,
            );
            edit = response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked();
        });
    edit
}
