//! The Home page: welcome bar on top, then one card per feature.

use crate::pages::{AppContext, Page, PageId, View, home_card_order};
use crate::shell::welcome_bar;
use eframe::egui;
use egui_phosphor::regular as icon;

/// Narrowest a dashboard card may get before the grid uses fewer columns.
const MIN_CARD_WIDTH: f32 = 260.0;

/// Home's sub-views.
const VIEWS: [View; 3] = [
    View {
        title: "Overview",
        icon: icon::SQUARES_FOUR,
        topic: "Everything at a glance.",
    },
    View {
        title: "Recent",
        icon: icon::CLOCK_COUNTER_CLOCKWISE,
        topic: "What you worked on lately, across the whole app.",
    },
    View {
        title: "Starred",
        icon: icon::STAR,
        topic: "Everything you starred, in one place.",
    },
];

/// The page shown when Pecchi opens.
#[derive(Default)]
pub struct HomePage {
    /// Text in the search field (search itself comes later).
    search: String,
}

impl Page for HomePage {
    fn id(&self) -> PageId {
        PageId::Home
    }
    fn title(&self) -> &str {
        "Home"
    }
    fn icon(&self) -> &'static str {
        icon::HOUSE
    }
    fn description(&self) -> &str {
        "Your overview: recent work and every part of Pecchi at a glance."
    }
    fn views(&self) -> &[View] {
        &VIEWS
    }

    /// Draws the welcome bar on the Overview. The cards below it are drawn
    /// by [`cards`], because they belong to the other pages.
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut AppContext, view: usize) {
        match view {
            0 => welcome_bar::show(ui, cx, &mut self.search),
            _ => {
                let topic = VIEWS.get(view).map_or("", |v| v.topic);
                ui.label(egui::RichText::new(topic).color(cx.theme.text_muted.0));
            }
        }
    }
}

/// Draws the dashboard: every page's Home card in a grid that uses as many
/// columns (up to 3) as fit the window.
pub fn cards(ui: &mut egui::Ui, cx: &mut AppContext, pages: &mut [Box<dyn Page>]) {
    let order = home_card_order(pages);
    let gap = cx.theme.spacing * 2.0;
    let columns =
        (((ui.available_width() + gap) / (MIN_CARD_WIDTH + gap)).floor() as usize).clamp(1, 3);
    ui.spacing_mut().item_spacing = egui::vec2(gap, gap);
    for row in order.chunks(columns) {
        ui.columns(columns, |cols| {
            for (col, &index) in cols.iter_mut().zip(row) {
                pages[index].home_card(col, cx);
            }
        });
    }
}
