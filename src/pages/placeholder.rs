//! A "coming soon" page used by sections that are not built yet.

use crate::pages::{AppContext, Location, Page, PageId, View};
use crate::shell::widgets;
use crate::theme::apply::{icon_font, semibold};
use eframe::egui::{self, RichText};

/// A section that only shows its title and a "coming soon" note, plus an
/// optional empty-state card on the Home dashboard.
pub struct PlaceholderPage {
    id: PageId,
    title: &'static str,
    icon: &'static str,
    /// One line about the page (cards, quick switcher).
    description: &'static str,
    /// Sub-views listed in the sidebar column.
    views: &'static [View],
    /// (rank, card title, empty-state text) for the Home dashboard.
    card: Option<(u32, &'static str, &'static str)>,
}

impl PlaceholderPage {
    /// A placeholder page in the rail, without a Home card.
    pub fn new(
        id: PageId,
        title: &'static str,
        icon: &'static str,
        description: &'static str,
        views: &'static [View],
    ) -> Self {
        Self {
            id,
            title,
            icon,
            description,
            views,
            card: None,
        }
    }

    /// Adds a Home dashboard card at position `rank`.
    pub fn with_card(
        mut self,
        rank: u32,
        card_title: &'static str,
        empty_text: &'static str,
    ) -> Self {
        self.card = Some((rank, card_title, empty_text));
        self
    }
}

impl Page for PlaceholderPage {
    fn id(&self) -> PageId {
        self.id
    }
    fn title(&self) -> &str {
        self.title
    }
    fn icon(&self) -> &'static str {
        self.icon
    }
    fn description(&self) -> &str {
        self.description
    }
    fn views(&self) -> &[View] {
        self.views
    }

    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut AppContext, view: usize) {
        let (icon, title, topic) = match self.views.get(view) {
            Some(v) => (v.icon, v.title, v.topic),
            None => (self.icon, self.title, self.description),
        };
        widgets::card_frame(cx.theme).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.vertical_centered(|ui| {
                ui.add_space(cx.theme.spacing * 4.0);
                ui.label(
                    RichText::new(icon)
                        .font(icon_font(48.0))
                        .color(cx.theme.accent.0),
                );
                ui.label(RichText::new(title).font(semibold(cx.theme.font_size * 1.8)));
                ui.label(RichText::new(topic).color(cx.theme.text_muted.0));
                ui.label(RichText::new("Coming soon").color(cx.theme.text_muted.0));
                ui.add_space(cx.theme.spacing * 4.0);
            });
        });
    }

    fn home_card_rank(&self) -> Option<u32> {
        self.card.map(|(rank, _, _)| rank)
    }

    fn home_card(&mut self, ui: &mut egui::Ui, cx: &mut AppContext) {
        let Some((_, card_title, text)) = self.card else {
            return;
        };
        widgets::card_frame(cx.theme).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.set_min_height(120.0);
            // A plain top-down layout: the grid's columns are "justified",
            // which would otherwise stretch the spaces in wrapped text.
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(self.icon)
                            .font(icon_font(18.0))
                            .color(cx.theme.accent.0),
                    );
                    ui.label(RichText::new(card_title).font(semibold(cx.theme.font_size + 1.0)));
                });
                ui.label(RichText::new(text).color(cx.theme.text_muted.0));
                if ui.link(format!("Open {}", self.title)).clicked() {
                    *cx.navigate = Some(Location::page(self.id));
                }
            });
        });
    }
}
