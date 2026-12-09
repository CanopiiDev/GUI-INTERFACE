//! The Ctrl+K quick switcher, like Discord's: type a few letters to jump
//! to any page, view or settings section.

use crate::pages::{Location, Page};
use crate::shell::widgets::{kbd, tint};
use crate::theme::apply::{icon_font, semibold};
use crate::theme::{Theme, mix};
use eframe::egui::{self, Align2, Color32, FontId, Key, Modifiers, Sense, vec2};
use egui_phosphor::regular as icon;

/// Width of the switcher card.
const WIDTH: f32 = 560.0;
/// Most results shown at once.
const MAX_RESULTS: usize = 8;
/// Height of one result row.
const ROW: f32 = 40.0;

/// A section of the settings overlay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsSection {
    Profile,
    Appearance,
    ThemeEditor,
    Window,
    Vault,
    About,
}

impl SettingsSection {
    /// Every section, in the order the overlay lists them.
    pub const ALL: [SettingsSection; 6] = [
        SettingsSection::Profile,
        SettingsSection::Appearance,
        SettingsSection::ThemeEditor,
        SettingsSection::Window,
        SettingsSection::Vault,
        SettingsSection::About,
    ];

    /// Name shown in the overlay's list.
    pub fn title(self) -> &'static str {
        match self {
            SettingsSection::Profile => "My profile",
            SettingsSection::Appearance => "Appearance",
            SettingsSection::ThemeEditor => "Theme editor",
            SettingsSection::Window => "Window",
            SettingsSection::Vault => "Vault",
            SettingsSection::About => "About",
        }
    }

    /// Phosphor icon for the section.
    pub fn icon(self) -> &'static str {
        match self {
            SettingsSection::Profile => icon::USER_CIRCLE,
            SettingsSection::Appearance => icon::PALETTE,
            SettingsSection::ThemeEditor => icon::PAINT_BRUSH_BROAD,
            SettingsSection::Window => icon::APP_WINDOW,
            SettingsSection::Vault => icon::VAULT,
            SettingsSection::About => icon::INFO,
        }
    }
}

/// What choosing an entry does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Go(Location),
    OpenSettings(SettingsSection),
    ToggleMode,
}

/// One line in the switcher.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// What is matched against the query, e.g. "Drive › Recent".
    pub label: String,
    /// A muted line beside it (the page's description, "Settings", …).
    pub detail: String,
    pub icon: &'static str,
    pub target: Target,
}

/// Everything the switcher can jump to: each page, each of its views,
/// each settings section and the light/dark switch.
pub fn entries(pages: &[Box<dyn Page>]) -> Vec<Entry> {
    let mut list = Vec::new();
    for page in pages {
        list.push(Entry {
            label: page.title().to_string(),
            detail: page.description().to_string(),
            icon: page.icon(),
            target: Target::Go(Location::page(page.id())),
        });
        for (i, view) in page.views().iter().enumerate() {
            list.push(Entry {
                label: format!("{} › {}", page.title(), view.title),
                detail: view.topic.to_string(),
                icon: view.icon,
                target: Target::Go(Location {
                    page: page.id(),
                    view: i,
                }),
            });
        }
    }
    for section in SettingsSection::ALL {
        list.push(Entry {
            label: format!("Settings › {}", section.title()),
            detail: "Settings".to_string(),
            icon: section.icon(),
            target: Target::OpenSettings(section),
        });
    }
    list.push(Entry {
        label: "Toggle dark/light mode".to_string(),
        detail: "Appearance".to_string(),
        icon: icon::CIRCLE_HALF,
        target: Target::ToggleMode,
    });
    list
}

/// Indices into `entries` matching `query`, best first. Case doesn't
/// matter. Labels that start with the query come first, then labels with a
/// word starting with it, then labels containing it, then labels holding
/// its letters in order. Ties keep the entries' order; an empty query
/// lists everything.
pub fn filter(entries: &[Entry], query: &str) -> Vec<usize> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return (0..entries.len()).collect();
    }
    let mut ranked: Vec<(u8, usize)> = entries
        .iter()
        .enumerate()
        .filter_map(|(i, e)| rank(&e.label.to_lowercase(), &query).map(|r| (r, i)))
        .collect();
    // Sorting by (rank, index) keeps the entries' order within a rank.
    ranked.sort_unstable();
    ranked.into_iter().map(|(_, i)| i).collect()
}

/// How well `label` matches `query` (both lowercase): 0 is best, `None` is
/// no match.
fn rank(label: &str, query: &str) -> Option<u8> {
    if label.starts_with(query) {
        Some(0)
    } else if label
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| word.starts_with(query))
    {
        Some(1)
    } else if label.contains(query) {
        Some(2)
    } else if is_subsequence(query, label) {
        Some(3)
    } else {
        None
    }
}

/// Whether the letters of `small` appear in `big` in the same order.
fn is_subsequence(small: &str, big: &str) -> bool {
    let mut rest = big.chars();
    small.chars().all(|c| rest.any(|b| b == c))
}

/// The switcher's state while it is open.
#[derive(Default)]
pub struct QuickSwitcher {
    /// What was typed.
    pub query: String,
    /// Index into the filtered results of the highlighted row.
    pub selected: usize,
    /// Set when the backdrop was clicked: the app closes the switcher.
    pub dismissed: bool,
}

impl QuickSwitcher {
    /// Starts fresh: empty query, first row highlighted.
    pub fn reset(&mut self) {
        *self = QuickSwitcher::default();
    }

    /// Draws the switcher over everything. Returns the chosen target when
    /// Enter is pressed or a row is clicked.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        theme: &Theme,
        entries: &[Entry],
    ) -> Option<Target> {
        let found = filter(entries, &self.query);
        let shown = found.len().min(MAX_RESULTS);
        // Keys first, so the search field doesn't also act on them.
        let (up, down, enter) = ctx.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::ArrowUp),
                i.consume_key(Modifiers::NONE, Key::ArrowDown),
                i.consume_key(Modifiers::NONE, Key::Enter),
            )
        });
        if shown > 0 {
            if down {
                self.selected = (self.selected + 1) % shown;
            }
            if up {
                self.selected = (self.selected + shown - 1) % shown;
            }
        }
        self.selected = self.selected.min(shown.saturating_sub(1));
        let mut chosen = (enter && shown > 0).then(|| entries[found[self.selected]].target);

        // A dim backdrop; clicking it closes the switcher.
        let screen = ctx.content_rect();
        egui::Area::new(egui::Id::unique("switcher-backdrop"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let response = ui.allocate_rect(screen, Sense::click());
                ui.painter()
                    .rect_filled(screen, 0.0, Color32::from_black_alpha(153));
                if response.clicked() {
                    self.dismissed = true;
                }
            });

        let area = egui::Area::new(egui::Id::unique("switcher"))
            .order(egui::Order::Foreground)
            .fixed_pos(egui::pos2(
                screen.center().x,
                screen.top() + screen.height() * 0.2,
            ))
            .pivot(Align2::CENTER_TOP)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(theme.sidebar_color())
                    .stroke(egui::Stroke::new(1.0, theme.border.0))
                    .corner_radius(8)
                    .inner_margin(16.0)
                    .shadow(egui::Shadow {
                        offset: [0, 12],
                        blur: 32,
                        spread: 0,
                        color: Color32::from_black_alpha(120),
                    })
                    .show(ui, |ui| {
                        ui.set_width(WIDTH - 32.0);
                        self.search_field(ui, theme);
                        ui.add_space(12.0);
                        if shown == 0 {
                            ui.label(
                                egui::RichText::new("Nothing matches. Try another word.")
                                    .color(theme.text_muted.0),
                            );
                        }
                        for (row, &index) in found.iter().take(shown).enumerate() {
                            let response =
                                result_row(ui, theme, &entries[index], row == self.selected);
                            if response.hovered()
                                && ui.input(|i| i.pointer.delta() != egui::Vec2::ZERO)
                            {
                                self.selected = row;
                            }
                            if response.clicked() {
                                chosen = Some(entries[index].target);
                            }
                        }
                        ui.add_space(12.0);
                        hints(ui, theme);
                    });
            });
        ctx.move_to_top(area.response.layer_id);
        chosen
    }

    /// The big search field with a magnifying glass. It always has focus
    /// while the switcher is open.
    fn search_field(&mut self, ui: &mut egui::Ui, theme: &Theme) {
        egui::Frame::new()
            .fill(theme.rail_color())
            .corner_radius(6)
            .inner_margin(egui::Margin::symmetric(12, 10))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(icon::MAGNIFYING_GLASS)
                            .font(icon_font(20.0))
                            .color(theme.text_muted.0),
                    );
                    let edit = egui::TextEdit::singleline(&mut self.query)
                        .hint_text("Where would you like to go?")
                        .font(FontId::proportional(18.0))
                        .frame(egui::Frame::NONE)
                        .desired_width(f32::INFINITY);
                    let response = ui.add(edit);
                    if response.changed() {
                        self.selected = 0;
                    }
                    response.request_focus();
                });
            });
    }
}

/// One result: icon, label and a muted detail, highlighted when selected.
fn result_row(ui: &mut egui::Ui, theme: &Theme, entry: &Entry, selected: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, true, selected, &entry.label)
    });
    let painter = ui.painter();
    if selected {
        painter.rect_filled(rect, 4.0, tint(theme.text.0, 0.10));
    }
    let color = if selected {
        theme.text.0
    } else {
        mix(theme.text.0, theme.text_muted.0, 0.4)
    };
    painter.text(
        rect.left_center() + vec2(18.0, 0.0),
        Align2::CENTER_CENTER,
        entry.icon,
        icon_font(18.0),
        if selected {
            theme.accent.0
        } else {
            theme.text_muted.0
        },
    );
    let label = painter.layout_no_wrap(entry.label.clone(), semibold(theme.font_size + 1.0), color);
    let label_width = label.size().x;
    painter.galley(
        rect.left_center() + vec2(40.0, -label.size().y / 2.0),
        label,
        color,
    );
    // The detail, cut short to the space that is left.
    let left = rect.left() + 40.0 + label_width + 12.0;
    let room = rect.right() - 12.0 - left;
    if room > 40.0 {
        let mut job = egui::text::LayoutJob::simple_singleline(
            entry.detail.clone(),
            FontId::proportional(theme.font_size - 1.0),
            theme.text_muted.0,
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width(room);
        job.halign = egui::Align::RIGHT;
        let galley = painter.layout_job(job);
        let pos = egui::pos2(rect.right() - 12.0, rect.center().y - galley.size().y / 2.0);
        painter.galley(pos, galley, theme.text_muted.0);
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// "↑ ↓ to navigate · Enter to open · Esc to close", with key caps.
fn hints(ui: &mut egui::Ui, theme: &Theme) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let muted = |ui: &mut egui::Ui, text: &str| {
            ui.label(egui::RichText::new(text).small().color(theme.text_muted.0));
        };
        kbd(ui, theme, "↑");
        kbd(ui, theme, "↓");
        muted(ui, "to navigate");
        ui.add_space(10.0);
        kbd(ui, theme, "Enter");
        muted(ui, "to open");
        ui.add_space(10.0);
        kbd(ui, theme, "Esc");
        muted(ui, "to close");
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::{PageId, default_pages};

    fn entry(label: &str) -> Entry {
        Entry {
            label: label.into(),
            detail: String::new(),
            icon: "",
            target: Target::ToggleMode,
        }
    }

    fn labels<'a>(entries: &'a [Entry], found: &[usize]) -> Vec<&'a str> {
        found.iter().map(|&i| entries[i].label.as_str()).collect()
    }

    #[test]
    fn filter_ranks_prefix_before_word_before_substring_before_fuzzy() {
        let list: Vec<Entry> = [
            "Ricent-ish",
            "Unrecent",
            "Drive › Recent",
            "Recent",
            "Ring Eclipse",
        ]
        .into_iter()
        .map(entry)
        .collect();
        assert_eq!(
            labels(&list, &filter(&list, "rec")),
            ["Recent", "Drive › Recent", "Unrecent", "Ring Eclipse"]
        );
    }

    #[test]
    fn filter_is_case_insensitive() {
        let list = vec![entry("Skins › Library")];
        assert_eq!(filter(&list, "SKIN"), [0]);
        assert_eq!(filter(&list, "library"), [0]);
    }

    #[test]
    fn empty_query_lists_all_in_order() {
        let list: Vec<Entry> = ["b", "a", "c"].into_iter().map(entry).collect();
        assert_eq!(filter(&list, ""), [0, 1, 2]);
        assert_eq!(filter(&list, "   "), [0, 1, 2]);
    }

    #[test]
    fn entries_cover_pages_views_and_settings() {
        let pages = default_pages();
        let list = entries(&pages);
        let has = |label: &str| list.iter().any(|e| e.label == label);
        assert!(has("Drive"));
        assert!(has("Drive › Recent"));
        assert!(has("Skins › Editor"));
        assert!(has("Settings › Appearance"));
        let recent = list.iter().find(|e| e.label == "Drive › Recent").unwrap();
        assert_eq!(
            recent.target,
            Target::Go(Location {
                page: PageId::Drive,
                view: 1
            })
        );
        assert!(list.iter().any(|e| e.target == Target::ToggleMode));
        let views: usize = pages.iter().map(|p| p.views().len()).sum();
        assert_eq!(
            list.len(),
            pages.len() + views + SettingsSection::ALL.len() + 1
        );
    }
}
