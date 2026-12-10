//! The bar along the top of the content area, like a Discord channel
//! header: the view's icon and name, a divider, its topic, and a search
//! pill on the right that opens the quick switcher.

use crate::pages::View;
use crate::shell::widgets::{icon_text, paint_kbd};
use crate::theme::apply::{icon_font, semibold};
use crate::theme::{Theme, mix};
use eframe::egui::{self, Align2, Color32, FontId, Rect, Sense, pos2, vec2};
use egui_phosphor::regular as icon;

/// Height of the header in points (the sidebar header matches it).
pub const HEADER_HEIGHT: f32 = 48.0;

/// Width of the search pill.
const SEARCH_WIDTH: f32 = 200.0;

/// Draws the header with the page's views as tabs on the left (for pages
/// without the sidebar column). Returns whether the search pill was
/// clicked, and the tab that was clicked.
pub fn show_tabs(
    ui: &mut egui::Ui,
    theme: &Theme,
    views: &[View],
    current: usize,
) -> (bool, Option<usize>) {
    let (bar, pill, search) = bar_and_search(ui, theme);
    let left = Rect::from_min_max(
        pos2(bar.left() + 12.0, bar.top()),
        pos2(pill.left() - 12.0, bar.bottom()),
    );
    let mut clicked = None;
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(left)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
        |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (i, view) in views.iter().enumerate() {
                let mut job = icon_text(view.icon, view.title, theme.font_size);
                for section in &mut job.sections {
                    section.format.color = Color32::PLACEHOLDER;
                }
                let tab = ui
                    .add(egui::Button::selectable(i == current, job))
                    .on_hover_text(view.topic);
                if tab.clicked() {
                    clicked = Some(i);
                }
            }
        },
    );
    (search, clicked)
}

/// The bar itself with its shadow line and the search pill on the right.
/// Returns the bar, the pill and whether the pill was clicked.
fn bar_and_search(ui: &mut egui::Ui, theme: &Theme) -> (Rect, Rect, bool) {
    let (bar, _) =
        ui.allocate_exact_size(vec2(ui.available_width(), HEADER_HEIGHT), Sense::hover());
    let painter = ui.painter().clone();
    let mid = bar.center().y;

    // A thin shadow line, like the sidebar header's.
    painter.rect_filled(
        Rect::from_min_max(bar.left_bottom() - vec2(0.0, 1.0), bar.right_bottom()),
        0.0,
        mix(theme.main_color(), Color32::BLACK, 0.35),
    );

    // The search pill on the right.
    let pill = Rect::from_center_size(
        pos2(bar.right() - 16.0 - SEARCH_WIDTH / 2.0, mid),
        vec2(SEARCH_WIDTH, 28.0),
    );
    let response = ui
        .interact(pill, ui.scope_id().with("header-search"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Search"));
    let hovered = response.hovered();
    painter.rect_filled(
        pill,
        6.0,
        mix(
            theme.rail_color(),
            theme.text.0,
            if hovered { 0.06 } else { 0.0 },
        ),
    );
    let muted = theme.text_muted.0;
    painter.text(
        pill.left_center() + vec2(10.0, 0.0),
        Align2::LEFT_CENTER,
        icon::MAGNIFYING_GLASS,
        icon_font(15.0),
        muted,
    );
    painter.text(
        pill.left_center() + vec2(32.0, 0.0),
        Align2::LEFT_CENTER,
        "Search",
        FontId::proportional(theme.font_size),
        muted,
    );
    // The key caps "Ctrl" "K" at the pill's right end.
    let mut right = pill.right_center() - vec2(6.0, 0.0);
    for key in ["K", "Ctrl"] {
        right.x = paint_kbd(&painter, theme, key, right).left() - 4.0;
    }
    (bar, pill, response.clicked())
}

/// Draws the header across the top of `ui`. Returns `true` when the search
/// pill was clicked.
pub fn show(ui: &mut egui::Ui, theme: &Theme, view_icon: &str, title: &str, topic: &str) -> bool {
    let (bar, pill, clicked) = bar_and_search(ui, theme);
    let painter = ui.painter().clone();
    let mid = bar.center().y;
    let muted = theme.text_muted.0;

    // Left side: icon, title, divider, topic (cut short before the pill).
    let mut x = bar.left() + 16.0;
    painter.text(
        pos2(x + 10.0, mid),
        Align2::CENTER_CENTER,
        view_icon,
        icon_font(20.0),
        muted,
    );
    x += 30.0;
    let title_galley = painter.layout_no_wrap(
        title.to_string(),
        semibold(theme.font_size + 2.0),
        theme.text.0,
    );
    let title_width = title_galley.size().x;
    painter.galley(
        pos2(x, mid - title_galley.size().y / 2.0),
        title_galley,
        theme.text.0,
    );
    x += title_width + 12.0;
    let space_for_topic = pill.left() - 16.0 - (x + 13.0);
    if !topic.is_empty() && space_for_topic > 40.0 {
        painter.rect_filled(
            Rect::from_center_size(pos2(x, mid), vec2(1.0, 24.0)),
            0.0,
            mix(theme.main_color(), theme.text.0, 0.15),
        );
        x += 13.0;
        let mut job = egui::text::LayoutJob::simple_singleline(
            topic.to_string(),
            FontId::proportional(theme.font_size),
            muted,
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width(space_for_topic);
        let galley = painter.layout_job(job);
        painter.galley(pos2(x, mid - galley.size().y / 2.0), galley, muted);
    }
    clicked
}
