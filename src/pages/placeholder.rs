//! A "coming soon" page used by sections that are not built yet. Each of
//! its views shows an empty state with the view's topic.

use crate::pages::{AppContext, Page, PageId, View};
use crate::shell::widgets::empty_state;
use eframe::egui;

/// A section that is not built yet: it has its views in the sidebar, and
/// each view shows what will live there.
pub struct PlaceholderPage {
    id: PageId,
    title: &'static str,
    icon: &'static str,
    /// One line about the page (cards, quick switcher).
    description: &'static str,
    /// Sub-views listed in the sidebar column.
    views: &'static [View],
}

impl PlaceholderPage {
    /// A placeholder page in the rail.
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
        }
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
        empty_state(ui, cx.theme, icon, title, topic);
    }
}
