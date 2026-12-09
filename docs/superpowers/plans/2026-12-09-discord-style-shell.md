# Discord-style shell Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give Pecchi a professional, Discord-style shell (title bar, icon rail, sidebar column with user panel, header bar, settings overlay, quick switcher) in its own colours, plus "start with the computer".

**Architecture:** The app keeps one `Workspace` per vault. Navigation becomes a `Location { page, view }`. Pages gain sub-views. Settings and Profile stop being pages and become sections of a full-screen `SettingsOverlay`. Each shell piece is its own file under `src/shell/`, drawn by `app.rs` in a fixed order: title bar, rail, sidebar, header and content, then overlays and toasts. The Theme gains optional surface colours that are derived when missing.

**Tech Stack:** Rust 2024, eframe/egui 0.38 (glow), egui-phosphor, new: `auto-launch` 0.6 (autostart), `chrono` 0.4 (local time for the greeting; `default-features = false`, features `clock`, `std`).

**Spec:** `docs/superpowers/specs/2026-12-09-discord-style-shell-design.md`

## Global Constraints

- egui 0.38 API, as in the previous plan's rulings: `App::ui`, `egui::Panel::left(id).exact_size()`, `ui.scope_id()`, `Id::unique`, `resolution()`.
- No Discord colours, logo, names or assets. The accent is `#ff8a65` (dark) / `#d14a26` (light).
- The app must be idle when nothing moves. Animations use `ctx.animate_bool_with_time` / `animate_value_with_time` (about 0.15 s), which repaint only while running. There must be no per-frame disk reads.
- Old `theme.json`, `settings.json`, `profile.json` and `app.json` files must load unchanged (`#[serde(default)]`, optional new fields).
- UI text is in English. Every new module and public item has a doc comment, and the comments explain why.
- Icons always go through `apply::icon_font()` or `widgets::icon_text()` (from the earlier icon-font ruling).
- Sizes (from the spec): title bar 32 px, rail 72 px, sidebar 240 px, header 48 px, user panel 52 px.

## Review Focus

1. **The frameless window can't be moved, resized or restored on a real Windows desktop.** Expected: the title bar drags, double-click maximises/restores, the edges resize, and "Use the system title bar" switches back live. Test: Task 2 `resize_direction_*`.
2. **Upgrading an existing vault.** Built-in themes the user never edited get the new look; edited ones are kept. Test: Task 1 `ensure_builtins_upgrades_untouched_v1_defaults`, `ensure_builtins_keeps_edited_builtins`.
3. **Autostart fails** (registry denied) **or the exe moved** (a new build path). Expected: the switch shows what the OS really has, a failure posts a notice, and switching it on registers the *current* exe. Test: Task 7 `autostart_toggle_reports_failure_and_keeps_os_state`, `autostart_reregisters_moved_exe`.
4. **`Esc` with several layers open.** Expected: it closes only the top one (switcher > profile card > settings), and `Ctrl+K` works even while typing. Test: Task 6 `escape_closes_topmost_layer_only`.
5. **Idle CPU after animations end, and with Settings open.** Expected: no repaint loop and no theme-folder reads per frame (theme previews are cached). Check: Task 8 manual measurement (CPU ticks over 3 s = 0 on Home and on Settings → Appearance).

---

### Task 1: Theme surfaces, new palettes, upgrade of untouched built-ins

**Files:** Modify `src/theme/mod.rs`, `src/theme/store.rs`, `src/theme/apply.rs`, `src/pages/settings.rs` (editor rows).

**Interfaces — Produces:**
- `pub fn mix(a: Color32, b: Color32, t: f32) -> Color32` in `theme/mod.rs` (linear sRGB-space blend, t clamped 0..1, alpha blended too).
- Theme fields `rail`, `sidebar`, `main`, `danger`, `success: Option<HexColor>`, each with `#[serde(default, skip_serializing_if = "Option::is_none")]`.
- `Theme::rail_color()`, `sidebar_color()`, `main_color()`, `danger_color()`, `success_color()`, all `-> Color32`. When `None`:
  - rail = `mix(panel, BLACK, 0.25)`
  - sidebar = `panel`
  - main = `mix(panel, text, 0.05)`
  - danger = `#e5484d`
  - success = `#30a46c`
- `Theme::v1_dark()` / `Theme::v1_light()`: the old built-ins, kept only for the upgrade check.
- New built-ins:
  - **Dark:** background `#111214`, panel `#1f2126`, rail `#17181c`, main `#26282e`, text `#f2f3f5`, muted `#a3a7b2`, accent `#ff8a65`, accent_text `#1d1411`, border `#ffffff14`, opacity 0.92.
  - **Light:** background `#e4e4e8`, panel `#f2f2f4`, rail `#e3e3e7`, main `#ffffff`, text `#1d1e22`, muted `#5e616b`, accent `#d14a26`, accent_text `#ffffff`, border `#0000001a`, opacity 0.96.
  - Both: rounding 8, font 14, spacing 8.

- [ ] **Step 1: Failing tests** in `theme/mod.rs`:
  - `old_theme_json_derives_surfaces`: `{"panel":"#202020","text":"#ffffff"}` gives `rail == None` and `rail_color() == mix(#202020, BLACK, 0.25)`. A saved JSON without overrides contains no `"rail"` key.
  - `explicit_surface_wins`
  - `mix_endpoints`: t=0 gives a, t=1 gives b.
  - Update `builtins_match_mockup` to the new hexes above. It is RED until the palette changes.

  In `store.rs`:
  - `ensure_builtins_upgrades_untouched_v1_defaults`: write `Theme::v1_dark()` as `dark/theme.json`, run `ensure_builtins`, load gives `Theme::dark()`.
  - `ensure_builtins_keeps_edited_builtins`: v1 dark with the accent changed stays as it was.
- [ ] **Step 2:** `cargo test theme` → the new tests FAIL.
- [ ] **Step 3: Implement.** `ensure_builtins` replaces the file when it is missing *or* when it loads equal to `v1_*()`. `apply::visuals_for` uses `main_color()` for `panel_fill`/`window_fill`, `rail_color()` for `extreme_bg_color`, and `danger_color()` for `error_fg_color`. In the theme editor, add rows for the five optional colours with an "Auto" checkbox: unticking it fills in the current derived value.
- [ ] **Step 4:** `cargo test` → PASS.
- [ ] **Step 5:** Commit `feat(theme): surface colours, new palettes, upgrade untouched built-ins`.

### Task 2: Window chrome: logo, custom title bar, resize edges, app.json fields

**Files:** Create `src/shell/logo.rs`, `src/shell/title_bar.rs`. Modify `src/app_config.rs`, `src/main.rs`, `src/shell/mod.rs`, `src/app.rs`.

**Interfaces — Produces:**
- `logo::paint_mark(painter: &egui::Painter, rect: Rect, accent: Color32, fg: Color32)`: the mark is a rounded square (radius 28 %) in the accent colour, holding a ring and a small leaf in `fg`.
- `logo::icon_data(size: u32) -> egui::IconData`: the same mark rasterised with signed-distance anti-aliasing, for the window and taskbar icon.
- `title_bar::TITLE_BAR_HEIGHT = 32.0` and `title_bar::show(ui: &mut egui::Ui, theme: &Theme, location: &str)`:
  - draws the mark, "Pecchi", the location, and minimise/maximise/close buttons (close turns `danger_color()` on hover);
  - dragging the empty area sends `ViewportCommand::StartDrag`, and a double-click toggles `Maximized`.
- `title_bar::resize_direction(window: Rect, pos: Pos2, grip: f32) -> Option<egui::ResizeDirection>`: pure.
- `title_bar::resize_edges(ctx: &egui::Context)`: sets the resize cursor and sends `BeginResize` on a primary press. It does nothing while maximised.
- `AppConfig` fields `system_title_bar: bool` (default false) and `start_minimized: bool` (default false), plus `AppConfig::launched_at_login(args: &[String]) -> bool`, which is true when the args contain `--autostart`.
- `main.rs`:
  - `.with_decorations(config.system_title_bar)` and `.with_icon(Arc::new(logo::icon_data(64)))`;
  - `.with_minimized(true)` when `launched_at_login && start_minimized` (if 0.38 lacks `with_minimized`, send `ViewportCommand::Minimized(true)` on the first frame).

- [ ] **Step 1: Failing tests:**
  - `resize_direction_corners_and_edges`: in a 1000×800 window with grip 6, (2,2) gives NorthWest, (500,798) gives South, (998,400) gives East, and (500,400) gives None.
  - `icon_data_is_square_and_transparent_in_corners`: size 64 gives 64×64×4 bytes, the pixel (0,0) has alpha 0, and the centre has alpha 255.
  - `app_config_old_file_defaults_window_prefs`: `{}` gives both flags false.
  - `launched_at_login_detects_flag`
- [ ] **Step 2:** `cargo test` → FAIL.
- [ ] **Step 3: Implement.** `app.rs` draws the title bar as `egui::Panel::top("title_bar")` (fill `rail_color()`) when `!system_title_bar`, and calls `resize_edges` after all panels. When the setting changes, send `ViewportCommand::Decorations(system_title_bar)` live.
- [ ] **Step 4:** `cargo test` → PASS. `cargo build`. Take a screenshot under Xvfb: the title bar is visible.
- [ ] **Step 5:** Commit `feat(shell): Pecchi logo, custom title bar and resize edges`.

### Task 3: Navigation model and the icon rail

**Files:** Modify `src/pages/mod.rs`, `src/workspace.rs`, `src/pages/placeholder.rs`, `src/pages/home.rs`. Create `src/shell/rail.rs`. Add to `src/shell/widgets.rs`.

**Interfaces — Produces:**
- `PageId` loses `Settings` and `Profile`.
- `pub struct View { pub title: &'static str, pub icon: &'static str, pub topic: &'static str }`
- `Page::views(&self) -> &[View]` (default `&[]`). The content method becomes `Page::ui(&mut self, ui, cx, view: usize)`.
- `Page::description(&self) -> &str`: a short line for cards and the quick switcher.
- `pub struct Location { pub page: PageId, pub view: usize }` (Copy, Eq). `AppContext.navigate: &mut Option<Location>`.
- `Workspace.current: Location`, plus a private `last_view: HashMap<PageId, usize>`. `Workspace::go(&mut self, to: Location)` clamps the view to the page's view count and remembers it. `Workspace::go_page(&mut self, page: PageId)` re-opens that page's remembered view.
- `rail::RAIL_WIDTH = 72.0`, `rail::show(ui, theme: &Theme, pages: &[Box<dyn Page>], current: PageId) -> Option<PageId>`:
  - Home sits on top as the logo mark, then a 32×2 divider, then the other pages;
  - each button is 48 px, a circle turning into a rounded square (radius 24 → 16) on hover or selection;
  - the fill goes from the sidebar colour to the accent;
  - a white pill sits on the left edge.
- `rail::pill_height(hover: f32, selected: f32) -> f32` is pure: `max(40·selected, 20·hover)`, so 0 when both are 0.
- `widgets::side_tooltip(ctx, anchor: Rect, text: &str, theme)`: a dark bubble with a small arrow, painted in `Order::Tooltip` to the right of `anchor`.
- Placeholder views (from the spec):
  - Drive: All files / Recent / Starred / Trash
  - Characters: All characters / Groups
  - Images: All images / Minecraft screenshots / Albums
  - Skins: Library / Editor / Templates
  - Send: Nearby PCs / Received / Sent
  - Home: Overview / Recent / Starred

  Each view has a one-line topic.

- [ ] **Step 1: Failing tests:**
  - `pill_height_states`: (0,0) gives 0, (1,0) gives 20, (0,1) gives 40, (1,1) gives 40.
  - `going_back_to_a_page_restores_its_view`: go(Drive,2), go_page(Home), go_page(Drive), then current == (Drive,2).
  - `go_clamps_view_index`: go(Send,99) gives view 2.
  - `every_page_has_views`
  - Update `default_pages_order` (no Settings/Profile).
- [ ] **Step 2:** `cargo test` → FAIL / compile errors for the missing items.
- [ ] **Step 3: Implement.** Draw the rail as `egui::Panel::left("rail")`, fill `rail_color()`, no stroke. Settings and Profile keep compiling as plain modules; Task 7 reattaches them.
- [ ] **Step 4:** `cargo test` → PASS.
- [ ] **Step 5:** Commit `feat(shell): icon rail and page sub-views`.

### Task 4: Sidebar column, user panel, mini profile card

**Files:** Rewrite `src/shell/sidebar.rs`. Create `src/shell/user_panel.rs`, `src/shell/profile_card.rs`. Delete `src/shell/welcome_bar.rs` once Task 5 replaces it (it may stay until then).

**Interfaces — Produces:**
- `sidebar::SIDEBAR_WIDTH = 240.0`, `sidebar::show(ui, theme, page: &dyn Page, current_view: usize) -> Option<usize>`:
  - a 48 px header with the page title and a 1 px shadow line;
  - an uppercase muted section label;
  - view rows of 34 px with radius 4, from `widgets::view_row(ui, theme, icon, title, selected) -> Response`.
- `user_panel::USER_PANEL_HEIGHT = 52.0`, `user_panel::show(ui, theme, profile: &Profile, avatar: Option<&TextureHandle>, mode: ThemeMode) -> UserPanelEvent`:
  - `UserPanelEvent { open_card: bool, toggle_mode: bool, open_settings: bool }`, all false by default;
  - shows a 32 px avatar, the name (semibold), a muted subtitle (the first line of the bio, else "Edit profile"), and the icon buttons sun/moon and gear;
  - the buttons get tooltips via `side_tooltip`-style hover text.
- `profile_card::ProfileCard { open: bool }` and `show(&mut self, ctx, theme, profile, avatar, anchor: Rect) -> bool` (true = "Edit profile" clicked):
  - a 300 px card above the user panel;
  - an accent banner of 60 px with rounded top corners;
  - an 80 px avatar with a ring in the card colour, overlapping the banner;
  - the name, the bio, a divider and an accent "Edit profile" button.

  It closes on a click outside or on `Esc` (see Task 6 for the layer order).

- [ ] **Step 1: Failing test:** `subtitle_is_first_bio_line_or_hint`, pure `user_panel::subtitle(profile) -> String`. "a\nb" gives "a", and "" gives "Edit profile".
- [ ] **Step 2:** `cargo test` → FAIL.
- [ ] **Step 3: Implement.** In `app.rs`, draw the sidebar as `egui::Panel::left("sidebar")`, fill `sidebar_color()` with opacity, with the user panel pinned at the bottom (`Panel::bottom` inside the sidebar's ui, or `with_layout(bottom_up)`). Toggling the mode sets `changed.settings` as before.
- [ ] **Step 4:** `cargo test` → PASS. Screenshot.
- [ ] **Step 5:** Commit `feat(shell): sidebar column, user panel and profile card`.

### Task 5: Header bar, empty states, Home overview

**Files:** Create `src/shell/header.rs`. Rewrite `src/pages/home.rs`, `src/pages/placeholder.rs`. Add to `src/shell/widgets.rs`. Delete `src/shell/welcome_bar.rs`. Add `chrono` to `Cargo.toml`.

**Interfaces — Produces:**
- `header::HEADER_HEIGHT = 48.0`, `header::show(ui, theme, icon, title, topic) -> bool` (true = the search pill was clicked):
  - the icon is muted; the title is semibold, then a 1×24 divider, then the muted topic, cut with "…";
  - a search pill on the right, "Search", with key chips `Ctrl` `K`.
- `widgets::empty_state(ui, theme, icon, title, text)`: a 120 px circle with a soft accent tint and three small decorative dots, the icon at 48 px, the title semibold at 20, the muted text, and a disabled "Coming soon" button with a lock icon.
- `widgets::kbd(ui, theme, key: &str)`: a key-cap chip.
- `widgets::icon_chip(ui, theme, icon, size)`: a rounded square with an accent tint and the icon in the accent colour.
- `home::greeting(hour: u32) -> &'static str` is pure:
  - 5–11 → "Good morning"
  - 12–17 → "Good afternoon"
  - 18–22 → "Good evening"
  - else → "Good night"
- Home's Overview, inside a centred column at most 1100 px wide:
  - a hero card of 150 px: an accent-to-`main` gradient (a mesh rect), the 64 px avatar, "{greeting}, {name}" and the date "Wednesday 9 December" (chrono `Local`), with the vault name on the right;
  - a "Quick actions" row with four tiles: New document, New character, New skin, Send a file. They are disabled and have the tooltip "Arrives with Drive/…";
  - "Your space": a card per page with an icon chip, the title, the description and "Open →". The border brightens on hover.

  Recent and Starred show empty states.

- [ ] **Step 1: Failing test:** `greeting_by_hour` covers all boundaries: 4, 5, 11, 12, 17, 18, 22, 23.
- [ ] **Step 2:** `cargo test` → FAIL.
- [ ] **Step 3: Implement.** The content area is a `CentralPanel` with fill `main_color()` at opacity, no margin. The header sits on top, then a `ScrollArea` with a 24 px margin.
- [ ] **Step 4:** `cargo test` → PASS. Screenshots of Home and Drive.
- [ ] **Step 5:** Commit `feat(shell): header bar, empty states and Home overview`.

### Task 6: Layers, Esc handling and the quick switcher

**Files:** Create `src/shell/quick_switcher.rs`, `src/shell/layers.rs`. Modify `src/app.rs`.

**Interfaces — Produces:**
- `layers::Layer { Settings, ProfileCard, Switcher }`, ordered bottom to top, and `layers::Layers { open: Vec<Layer> }` with:
  - `open(l)` moves `l` to the top;
  - `close(l)`;
  - `is_open(l) -> bool`;
  - `close_topmost() -> Option<Layer>`;
  - `top() -> Option<Layer>`.
- `quick_switcher::Target { Go(Location), OpenSettings(SettingsSection), ToggleMode }`. `SettingsSection` comes from Task 7; until then, define it here with `Profile, Appearance, ThemeEditor, Window, Vault, About` and move it in Task 7.
- `quick_switcher::Entry { label: String, detail: String, icon: &'static str, target: Target }`.
- `quick_switcher::entries(pages: &[Box<dyn Page>]) -> Vec<Entry>`: every page, every view ("Drive › Recent"), every settings section, and "Toggle dark/light mode".
- `quick_switcher::filter(entries: &[Entry], query: &str) -> Vec<usize>` ranks case-insensitively:
  - label starts with the query, then
  - a word in the label starts with it, then
  - the label contains it, then
  - the query is a subsequence of the label.

  Ties keep entry order; an empty query lists everything.
- `QuickSwitcher { query, selected }` with `show(&mut self, ctx, theme, entries) -> Option<Target>`:
  - a dim backdrop (black 60 %), a 560 px card centred at 20 % from the top;
  - a big search field that is focused when it opens;
  - up to 8 results, with ↑/↓ to move and Enter to choose;
  - a hint row "↑↓ to navigate · Enter to open · Esc to close".
- Keys, handled in `app.rs` before the panels:
  - `Ctrl+K` toggles the switcher, even while a text field has focus (consume the shortcut with `ctx.input_mut(|i| i.consume_shortcut(..))`);
  - `Esc` runs `close_topmost()`;
  - `Ctrl+,` opens Settings.

- [ ] **Step 1: Failing tests:**
  - `escape_closes_topmost_layer_only`: open Settings, then Switcher, then `close_topmost()` gives Switcher, and Settings is still open.
  - `reopening_moves_layer_to_top`
  - `filter_ranks_prefix_before_word_before_substring_before_fuzzy`, with labels "Recent", "Drive › Recent", "Unrecent", "Ricent-ish" and query "rec". Expect "Recent" first, then "Drive › Recent", then "Unrecent"; "Ricent-ish" doesn't match "rec" as a subsequence (r-i-c… has no 'e' before 'c'), so it is excluded.
  - `filter_is_case_insensitive`
  - `empty_query_lists_all_in_order`
  - `entries_cover_pages_views_and_settings`
- [ ] **Step 2:** `cargo test` → FAIL.
- [ ] **Step 3:** Implement. The header's search pill opens the switcher.
- [ ] **Step 4:** `cargo test` → PASS. Screenshot of the switcher with the query "sk".
- [ ] **Step 5:** Commit `feat(shell): quick switcher and layered Esc handling`.

### Task 7: Settings overlay, profile section, autostart

**Files:** Create `src/shell/settings_overlay.rs`, `src/autostart.rs`. Turn `src/pages/settings.rs` into section functions (`appearance`, `theme_editor`) and `src/pages/profile.rs` into `profile_section`. Modify `src/app.rs` and `Cargo.toml` (`auto-launch = "0.6"`).

**Interfaces — Produces:**
- `SettingsSection` (moved here) with `title()`, `icon()` and `group() -> &'static str`:
  - "USER SETTINGS": Profile
  - "APP SETTINGS": Appearance, Theme editor, Window, Vault
  - "": About
- `SettingsOverlay { section, themes: Option<Vec<(ThemeEntry, Theme)>>, new_name }`. The theme list and loaded themes are cached and re-read only when it opens or after "Reload list" or Save as new.
- `SettingsOverlay::show(&mut self, ctx, cx: &mut AppContext, window: &mut WindowPrefs) -> bool` (false = close requested):
  - a full-window `Area` at `Order::Foreground`;
  - on the left, the `sidebar_color()` fill fills everything left of the content column (at least 218 px), with the category list right-aligned;
  - on the right, `main_color()` content at most 740 px wide;
  - a 36 px close circle with "ESC" under it;
  - it fades and scales in from 0.97 → 1.0 over 0.15 s.
- `WindowPrefs<'a> { config: &'a mut AppConfig, autostart: &'a mut dyn Autostart, changed: &'a mut bool }`.
- Sections:
  - **Profile:** the old editor plus a live `profile_card` preview on the right.
  - **Appearance:**
    - two big mode tiles (Dark/Light), each with a mini UI preview drawn from that theme's rail, sidebar, main and accent;
    - a grid of theme cards with the same mini preview; clicking a card sets it for the current mode;
    - text size and wallpaper choose/remove.
  - **Theme editor:** the old editor (colours with Auto, sliders, files, Save as new / Duplicate / Reset / folder).
  - **Window:** toggle switches for "Use the system title bar", "Start Pecchi when my computer starts" and "Start minimised" (the last is disabled when autostart is off).
  - **Vault:** the path, "Open folder".
  - **About:** the mark, "Pecchi", `env!("CARGO_PKG_VERSION")`, "Your files stay on this PC", and a shortcut table (`Ctrl+K`, `Ctrl+,`, `Esc`).
- `widgets::toggle_switch(ui, theme, on: &mut bool) -> Response`: 40×24 with an animated knob; accent when on, muted when off.
- `autostart::Autostart` trait: `is_enabled(&self) -> Result<bool, String>`, `set_enabled(&mut self, on: bool) -> Result<(), String>`. `OsAutostart` wraps `auto_launch::AutoLaunch` (app name "Pecchi", the current exe path, args `["--autostart"]`). `autostart::sync_on_start(a: &mut dyn Autostart, registered_path: Option<&Path>, current: &Path)` re-registers when it is enabled for another path.
- `AppConfig` gains `autostart_path: Option<PathBuf>`: the exe path that was registered.

- [ ] **Step 1: Failing tests**, with a `FakeAutostart { enabled, fail }`:
  - `autostart_toggle_reports_failure_and_keeps_os_state`: turning it on with `fail` gives Err, and `is_enabled` is still false.
  - `autostart_reregisters_moved_exe`: enabled for `/old/pecchi`, the current exe is `/new/pecchi`, so `sync_on_start` re-registers.
  - `settings_sections_grouped_in_order`
- [ ] **Step 2:** `cargo test` → FAIL.
- [ ] **Step 3: Implement.** The user panel's gear opens Settings, and the profile card's "Edit profile" opens Settings at Profile.
- [ ] **Step 4:** `cargo test` → PASS. Screenshots of Appearance and Window. On Linux, check that the toggle really creates `~/.config/autostart/Pecchi.desktop`, then remove it.
- [ ] **Step 5:** Commit `feat(shell): Discord-style settings overlay and start with computer`.

### Task 8: First-run, toasts, README, final checks

**Files:** Rewrite `src/pages/first_run.rs`. Modify `src/app.rs` (toasts), `README.md`. Add `docs/screenshots/*.png`.

**Interfaces — Produces:**
- `FirstRun { folder, name, start_with_pc: bool (default true), error }`. `ui` returns `Option<FirstRunChoice { folder, name, start_with_pc }>`.
- The screen:
  - the background is an accent-to-rail gradient;
  - a centred 440 px card with the 56 px mark, "Welcome to Pecchi" and the subtitle;
  - step 1: a big folder button showing the path, or "Choose a folder…";
  - step 2: the name;
  - the toggle "Start Pecchi when my computer starts";
  - a full-width primary "Get started" button.

  `finish_first_run` applies autostart, and a failure becomes a notice.
- Toasts: a card with a 4 px left stripe (`danger_color()` / `success_color()` / accent), an icon (`WARNING_CIRCLE` / `INFO`), the text and ×. They slide in from the right with `animate_value_with_time`.

- [ ] **Step 1: Failing test:** `first_run_defaults_start_with_pc_on`.
- [ ] **Step 2–3:** Implement.
- [ ] **Step 4:**
  - `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`.
  - Take the screenshot tour in release mode: first-run, Home dark and light, Drive, the switcher, Settings → Appearance and Window, the profile card.
  - Measure idle CPU ticks over 3 s on Home and on Settings → Appearance; both must be 0.
  - Update the README (new layout, shortcuts, start with computer, screenshots).
- [ ] **Step 5:** Commit `feat: polished first run and toasts; README and screenshots`. Push.
