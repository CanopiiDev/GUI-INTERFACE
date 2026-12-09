# Pecchi GUI Shell Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A native Rust/egui window ("Pecchi") with the A + B layout — themed background, semi-transparent sidebar and Home dashboard, placeholder sections, a live theme editor with shareable theme folders, a local profile, and a file-based vault chosen on first run.

**Architecture:** Single binary crate `pecchi`. Pure, unit-tested model modules (vault I/O, settings, profile, theme, background geometry, debouncer) sit under thin egui UI modules (shell, pages). Every section is a `Page` trait object in one registry; the sidebar and Home read that registry, so new features never touch shell code.

**Tech Stack:** Rust 1.97 stable · eframe/egui 0.38 (glow renderer) · egui-phosphor 0.15 · rfd 0.18 · directories 6 · serde/serde_json 1 · image 0.25 (png, jpeg, webp) · tempfile (dev).

**Spec:** `docs/superpowers/specs/2026-12-09-gui-shell-design.md`

## Global Constraints

- Language Rust (stable); GUI eframe/egui; renderer **glow** (`eframe::Renderer::Glow`), not wgpu.
- No web view, no server, no SQL; all user data is plain JSON/image files.
- App name **Pecchi**: window title `Pecchi`, crate/binary `pecchi`, vault folder `.pecchi/`, OS config folder via `directories::ProjectDirs::from("", "", "pecchi")`.
- Vault layout: `<vault>/.pecchi/settings.json`, `profile.json`, `avatar.<ext>`, `themes/<id>/theme.json` (+ optional `background.<ext>`, `font.ttf` — paths inside `theme.json` are relative to its folder).
- Every serde struct uses `#[serde(default)]`; missing/broken JSON → defaults + non-blocking notice; never crash; never overwrite a broken file until the user changes something.
- No hard-coded UI colors/sizes in page code: everything comes from the active `Theme`.
- Repaint only on input/animation (no `request_repaint()` every frame).
- Every module and public item has a `///` / `//!` doc comment; non-obvious logic has inline comments.
- Builds on Windows, Linux, macOS (nothing Windows-only).
- Settings/theme/profile edits autosave ~0.5 s after the last change.

## Review Focus

1. **Vault folder becomes unwritable or is deleted while running** → saving shows a notice ("Couldn't save …"), the app keeps running. Test: Task 2 `save_json_into_missing_dir_errors_not_panics`.
2. **Background image missing or corrupt** → falls back to the theme's background color with a notice. Test: Task 6 `load_background_missing_or_corrupt_returns_err`.
3. **Active theme id points to a deleted/broken theme folder** → falls back to built-in `dark`/`light`; built-ins deleted by the user are re-created on start. Test: Task 4 `resolve_missing_theme_falls_back_to_builtin`, `ensure_builtins_recreates_deleted`.
4. **Huge background image (e.g. 8K)** → downscaled so its longest side ≤ 3840 px before upload, keeping RAM low. Test: Task 6 `large_image_is_downscaled`.
5. **Theme name with characters illegal in folder names** (`My/Theme: v2?`) or a duplicate name → slugified unique id (`my-theme-v2`, `my-theme-v2-2`). Test: Task 4 `theme_id_slug_and_unique`.

---

## File Structure

```
Cargo.toml
assets/fonts/Inter-Regular.ttf, Inter-SemiBold.ttf, LICENSE-Inter.txt
src/
  main.rs            window options, starts PecchiApp
  app.rs             PecchiApp: state, eframe::App impl, top-level layout
  vault.rs           Vault paths, load_json / save_json, LoadOutcome
  app_config.rs      AppConfig (last vault, window size) in OS config dir
  settings.rs        VaultSettings (mode, dark/light theme ids)
  profile.rs         Profile (name, bio, avatar)
  debounce.rs        Debouncer for autosave
  notices.rs         Notices queue (non-blocking messages)
  theme/mod.rs       Theme, HexColor, built-ins
  theme/store.rs     ThemeStore: list/load/save/ensure_builtins/unique ids
  theme/apply.rs     Theme -> egui Visuals/Style; fonts
  theme/background.rs load + downscale image, cover_rect, paint
  shell/mod.rs, shell/sidebar.rs, shell/welcome_bar.rs, shell/widgets.rs (panel frame, card helpers)
  pages/mod.rs       Page trait, PageId, AppContext, registry
  pages/home.rs, pages/placeholder.rs, pages/settings.rs, pages/profile.rs, pages/first_run.rs
```

Tests live as `#[cfg(test)] mod tests` in each model file.

---

### Task 1: Crate scaffold and empty window

**Files:** Create `Cargo.toml`, `src/main.rs`, `.gitignore`, `assets/fonts/*`

**Interfaces:** Produces binary `pecchi`; `main()` calls `eframe::run_native("Pecchi", options, Box::new(|cc| Ok(Box::new(app::PecchiApp::new(cc)))))`.

- [ ] **Step 1:** `Cargo.toml`: package `pecchi`, edition 2024; deps `eframe = { version = "0.38", default-features = false, features = ["glow", "default_fonts", "x11", "wayland"] }` (no `persistence`: Pecchi saves its own files), `egui-phosphor = "0.15"`, `rfd = "0.18"`, `directories = "6"`, `serde = { version = "1", features = ["derive"] }`, `serde_json = "1"`, `image = { version = "0.25", default-features = false, features = ["png", "jpeg", "webp"] }`; dev-dep `tempfile = "3"`. `[profile.release] lto = "thin", codegen-units = 1, strip = true`.
- [ ] **Step 2:** Download Inter 4.1, copy `Inter-Regular.ttf`, `Inter-SemiBold.ttf` and its OFL license to `assets/fonts/`.
- [ ] **Step 3:** `main.rs` with `ViewportBuilder::default().with_title("Pecchi").with_inner_size([1280.0, 800.0]).with_min_inner_size([800.0, 520.0])`, `renderer: eframe::Renderer::Glow`; a stub `PecchiApp` that draws an empty `CentralPanel`.
- [ ] **Step 4:** Run `cargo build` → succeeds; `cargo test` → 0 tests, ok.
- [ ] **Step 5:** Commit `feat: scaffold pecchi crate with empty egui window`.

### Task 2: Vault paths and JSON I/O

**Files:** Create `src/vault.rs`

**Interfaces — Produces:**
- `pub struct Vault { root: PathBuf }`; `Vault::open_or_create(root: impl Into<PathBuf>) -> io::Result<Vault>` (creates `.pecchi/themes/`); `root()`, `data_dir()` (`.pecchi`), `themes_dir()`, `settings_path()`, `profile_path()`.
- `pub enum LoadOutcome<T> { Loaded(T), Missing(T), Broken { value: T, error: String } }` with `into_value(self) -> T` and `problem(&self) -> Option<&str>`.
- `pub fn load_json<T: DeserializeOwned + Default>(path: &Path) -> LoadOutcome<T>`
- `pub fn save_json<T: Serialize>(path: &Path, value: &T) -> io::Result<()>` — pretty JSON, write `<file>.tmp` then rename (atomic-ish, a crash never leaves half a file).

- [ ] **Step 1: Tests** (`#[derive(Default, Serialize, Deserialize, PartialEq, Debug)] #[serde(default)] struct Sample { a: u32, b: String }`):
  - `open_or_create_makes_dirs`: tempdir → `themes_dir().is_dir()`.
  - `json_round_trip`: save `Sample{a:3,b:"x"}` → load is `Loaded(same)`.
  - `missing_file_gives_default`: → `Missing(Sample::default())`.
  - `broken_file_gives_default_and_is_untouched`: write `"{nope"` → `Broken{value: default, ..}`; file content still `"{nope"`.
  - `partial_json_fills_defaults`: `{"a":7}` → `Loaded(Sample{a:7,b:""})`.
  - `save_json_into_missing_dir_errors_not_panics`: path under a deleted dir → `Err`.
- [ ] **Step 2:** `cargo test vault` → fails (not defined).
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** `cargo test vault` → 6 passed.
- [ ] **Step 5:** Commit `feat: vault folder and JSON load/save with safe fallbacks`.

### Task 3: Settings, profile, app config, debouncer, notices

**Files:** Create `src/settings.rs`, `src/profile.rs`, `src/app_config.rs`, `src/debounce.rs`, `src/notices.rs`

**Interfaces — Produces:**
- `pub enum ThemeMode { Dark, Light }` (serde lowercase, default Dark), `toggled()`.
- `pub struct VaultSettings { mode: ThemeMode, dark_theme: String /*"dark"*/, light_theme: String /*"light"*/ }` with `active_theme_id(&self) -> &str`.
- `pub struct Profile { name: String, bio: String, avatar: Option<String> }` — `avatar` is a file name inside `.pecchi/`; `display_name(&self) -> &str` returns `"there"` when name is empty (for "Welcome back, there").
- `pub struct AppConfig { last_vault: Option<PathBuf>, window_size: Option<[f32; 2]> }`; `AppConfig::config_dir() -> Option<PathBuf>` (ProjectDirs), `load_from(dir: &Path) -> LoadOutcome<AppConfig>`, `save_to(&self, dir: &Path) -> io::Result<()>` (file `app.json`).
- `pub struct Debouncer { delay: Duration, dirty_since: Option<Instant> }`; `new(delay)`, `mark_dirty(&mut self, now: Instant)` (restarts the timer), `take_due(&mut self, now: Instant) -> bool` (true once when `now - last_mark >= delay`), `remaining(&self, now) -> Option<Duration>` (used for `request_repaint_after`).
- `pub struct Notices`; `push(&mut self, kind: NoticeKind /*Info|Error*/, text: impl Into<String>)`, `iter()`, `dismiss(index)`; notices expire after 6 s (`retain_fresh(now)`).

- [ ] **Step 1: Tests:** settings/profile/app_config JSON round-trips via `save_json`/`load_json`; `ThemeMode` serializes as `"dark"`; `active_theme_id` follows mode; `display_name` fallback; debouncer: not due before 500 ms, due at 500 ms exactly once, re-mark resets; notices expire after 6 s.
- [ ] **Step 2:** Run → fail. **Step 3:** Implement. **Step 4:** `cargo test` → all pass.
- [ ] **Step 5:** Commit `feat: settings, profile, app config, debouncer and notices`.

### Task 4: Theme model and theme store

**Files:** Create `src/theme/mod.rs`, `src/theme/store.rs`

**Interfaces — Produces:**
- `pub struct HexColor(pub egui::Color32)` serialized as `"#rrggbb"` or `"#rrggbbaa"`; `HexColor::parse(&str) -> Result<HexColor, String>`, `to_hex(&self) -> String`.
- `pub struct Theme { name, is_dark: bool, background, panel, text, text_muted, accent, accent_text, border: HexColor, panel_opacity: f32 (0.0–1.0), rounding: f32, font_size: f32, spacing: f32, background_image: Option<String>, font: Option<String> }`; `Theme::dark()`, `Theme::light()` with the mockup values (dark: background `#1c2a33`, panel `#0e1218`, text `#f0f2f5`, muted `#c3cad2`, accent `#8fc4ff`, accent_text `#0e1218`, border `#ffffff1a`, opacity 0.78, rounding 8, font 14, spacing 8; light: background `#f4f4f1`, panel `#ffffff`, text `#1f2024`, muted `#55565e`, accent `#3d6ae0`, accent_text `#ffffff`, border `#d6d6cf`, opacity 0.9); `Default` = dark. `clamped(self) -> Theme` clamps opacity 0–1, rounding 0–24, font 10–24, spacing 2–24.
- `pub struct ThemeStore { dir: PathBuf }`; `new(themes_dir)`, `ensure_builtins(&self) -> io::Result<()>` (writes `dark/` and `light/` only if `theme.json` is missing), `list(&self) -> Vec<ThemeEntry { id: String, name: String }>` sorted by name (skips folders without valid `theme.json`), `load(&self, id) -> LoadOutcome<Theme>`, `save(&self, id, &Theme) -> io::Result<()>`, `folder(&self, id) -> PathBuf`, `unique_id(&self, name: &str) -> String`, `resolve(&self, id: &str, mode: ThemeMode) -> (String, Theme, Option<String>)` (falls back to built-in for the mode; third item = problem text for a notice), `import_file(&self, id, src: &Path, stem: &str) -> io::Result<String>` (copies e.g. a background into the theme folder as `<stem>.<ext>`, returns the relative name).

- [ ] **Step 1: Tests:** `hex_round_trip` (`"#8fc4ff"`, `"#ffffff1a"`), `hex_invalid` (`"8fc4ff"`, `"#zzz"` → Err), `theme_json_partial_fills_defaults`, `clamped_limits`, `ensure_builtins_writes_once` (edit dark name → second call keeps edit), `ensure_builtins_recreates_deleted`, `list_skips_broken_and_sorts`, `resolve_missing_theme_falls_back_to_builtin`, `theme_id_slug_and_unique` (`"My/Theme: v2?"` → `"my-theme-v2"`, again → `"my-theme-v2-2"`; empty → `"theme"`).
- [ ] **Step 2–4:** Run fail → implement → `cargo test theme` passes.
- [ ] **Step 5:** Commit `feat: theme model with shareable theme folders`.

### Task 5: Apply theme to egui and load fonts

**Files:** Create `src/theme/apply.rs`

**Interfaces — Produces:** `pub fn install_fonts(ctx: &egui::Context, custom_font: Option<&Path>)` (Inter Regular as proportional, Inter SemiBold as family `"semibold"`, phosphor icons appended; custom font, if readable, goes first); `pub fn visuals_for(theme: &Theme) -> egui::Visuals`; `pub fn apply(ctx: &egui::Context, theme: &Theme)` (visuals + spacing + text sizes: Body = font_size, Heading = font_size × 1.6, Small = font_size × 0.85); `pub fn panel_fill(theme: &Theme) -> Color32` (panel color with `panel_opacity` alpha); `pub fn semibold(size: f32) -> FontId`.

- [ ] **Step 1: Tests:** `panel_fill_uses_opacity` (dark, opacity 0.5 → alpha 128 ±1); `visuals_follow_theme` (`visuals_for(&Theme::light()).dark_mode == false`, `selection.bg_fill == accent`, `window_fill == panel_fill`).
- [ ] **Step 2–4:** fail → implement → pass.
- [ ] **Step 5:** Commit `feat: apply themes to egui and bundle Inter font`.

### Task 6: Background image

**Files:** Create `src/theme/background.rs`

**Interfaces — Produces:** `pub const MAX_BACKGROUND_SIDE: u32 = 3840`; `pub fn load_background(path: &Path) -> Result<egui::ColorImage, String>` (decode, downscale with `image::imageops::FilterType::Triangle` when longest side > 3840); `pub fn cover_rect(image: Vec2, screen: Rect) -> Rect` (scale to cover, centered); `pub struct Background { key: Option<PathBuf>, texture: Option<TextureHandle> }` with `sync(&mut self, ctx, path: Option<&Path>) -> Option<String>` (reloads only when path changes; returns error text for a notice) and `paint(&self, painter: &Painter, screen: Rect, fallback: Color32)`.

- [ ] **Step 1: Tests:** `cover_rect_wide_image` (2000×1000 into 1000×1000 → 2000×1000 rect centered, x from -500), `cover_rect_tall_image`, `load_background_missing_or_corrupt_returns_err`, `large_image_is_downscaled` (write 5000×100 PNG → width 3840).
- [ ] **Step 2–4:** fail → implement → pass.
- [ ] **Step 5:** Commit `feat: cover-scaled background images with downscaling`.

### Task 7: Page system, shell and Home (first full UI)

**Files:** Create `src/pages/mod.rs`, `src/pages/home.rs`, `src/pages/placeholder.rs`, `src/shell/*.rs`; Modify `src/app.rs`

**Interfaces — Produces:**
- `#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)] pub enum PageId { Home, Drive, Characters, Images, Skins, Send, Settings, Profile }`.
- `pub struct AppContext<'a> { vault: &'a Vault, theme: &'a Theme, settings: &'a mut VaultSettings, profile: &'a mut Profile, notices: &'a mut Notices, navigate: &'a mut Option<PageId>, dirty: &'a mut Dirty }` where `pub struct Dirty { settings: bool, profile: bool, theme: bool }`.
- `pub trait Page { fn id(&self) -> PageId; fn title(&self) -> &str; fn icon(&self) -> &'static str; fn in_sidebar(&self) -> bool { true } fn ui(&mut self, ui: &mut egui::Ui, cx: &mut AppContext); fn home_card(&mut self, _ui: &mut egui::Ui, _cx: &mut AppContext) -> bool { false } }` (`home_card` returns true if it drew a card).
- `pub fn default_pages() -> Vec<Box<dyn Page>>` in order Home, Drive, Characters, Images, Skins, Send, Settings, Profile (the last two `in_sidebar() == false`; they're reached from the sidebar's bottom area).
- `PlaceholderPage::new(id, title, icon, card_title, empty_text)`; its `home_card` draws the card with the empty text. Home cards: Drive → "Recent files", Characters → "Characters", Send → "PCs on this network", Images → "New screenshots", Skins → "Skin library".
- `shell::widgets::panel_frame(theme) -> egui::Frame` (panel_fill, border, rounding, inner margin = spacing × 2); `shell::sidebar::show(ctx, pages, current: PageId, cx) `; `shell::welcome_bar::show(ui, cx, search: &mut String)` — greeting "Welcome back, {display_name}", status line "Your vault: {folder name}", search field (hint "Search everything…   Ctrl+K", Ctrl+K focuses it), "+ New" (disabled, tooltip "Coming with the Drive"), theme toggle button (moon/sun icon) that flips `settings.mode` and marks settings dirty.
- `PecchiApp::update`: paint background on `ctx.layer_painter(LayerId::background())`; `SidePanel::left("sidebar").exact_width(232.0)` with `panel_frame`-style fill (sidebar opacity = min(1, panel_opacity + 0.08)); `CentralPanel` with transparent fill, inside a `ScrollArea::vertical`, the current page's `ui`.

- [ ] **Step 1: Tests:** `default_pages_have_unique_ids`, `sidebar_pages_in_order` (ids of `in_sidebar()` pages == `[Home, Drive, Characters, Images, Skins, Send]`).
- [ ] **Step 2–4:** fail → implement → pass; `cargo build` ok.
- [ ] **Step 5: Manual check:** `cargo run` (with a vault path from a temp `app.json`) shows sidebar, welcome bar, 5 empty-state cards, wraps cards when the window is narrow; toggle switches Dark/Light.
- [ ] **Step 6:** Commit `feat: shell with sidebar, welcome bar, home dashboard and placeholders`.

### Task 8: Settings & themes page with autosave

**Files:** Create `src/pages/settings.rs`; Modify `src/app.rs`

**Interfaces — Consumes:** `ThemeStore`, `Debouncer`, `Background::sync`, `apply::apply`.
Page contents: theme picker for dark mode and for light mode (combo of `store.list()`), editor for the active theme (color pickers `egui::color_picker::color_edit_button_srgba` for each color, sliders for opacity/rounding/font size/spacing, "Choose background image…" via `rfd::FileDialog` filtered png/jpg/jpeg/webp → `store.import_file(id, path, "background")`, "Remove background", "Choose font…" `.ttf/.otf` → `import_file(.., "font")`), buttons "Save as new theme…" (name field → `unique_id`, copies folder contents), "Duplicate", "Reset to default" (built-ins only), "Open themes folder" (`open` the dir via `std::process::Command` per OS: `explorer`, `open`, `xdg-open`), and vault info (path).
Autosave: `PecchiApp` owns one `Debouncer(500 ms)`; any `Dirty` flag marks it; when `take_due` → save settings/profile/theme that are dirty, errors → `Notices`. `ctx.request_repaint_after(remaining)` while pending. On exit (`on_exit`) save immediately, and save `AppConfig` window size.

- [ ] **Step 1: Test** in `theme::store`: `import_file_copies_with_stem` (copy `x.PNG` → returns `"background.png"`, file exists in theme folder).
- [ ] **Step 2–4:** fail → implement → pass.
- [ ] **Step 5: Manual check:** changing accent updates the window live; after ~0.5 s `theme.json` on disk changes; "Save as new theme" creates a folder.
- [ ] **Step 6:** Commit `feat: live theme editor with autosave`.

### Task 9: Profile page, first-run flow, notices UI

**Files:** Create `src/pages/profile.rs`, `src/pages/first_run.rs`; Modify `src/app.rs`, `src/shell/sidebar.rs`

- Profile page: name field, bio (multiline), avatar "Choose image…" (copied to `.pecchi/avatar.<ext>`, shown as a round 96 px image; sidebar chip shows it at 32 px, else the first letter of the name).
- First run: shown when `AppConfig.last_vault` is `None` or the folder no longer exists; text "Choose where Pecchi keeps your files", buttons "Choose folder…" (`rfd` pick folder), name field, "Start" (enabled when a folder is chosen) → `Vault::open_or_create`, `ensure_builtins`, save profile + app config, go Home. Error opening → shown inline.
- Notices: drawn bottom-right as small panel_frame toasts with an × button.

- [ ] **Step 1: Test:** `profile::avatar_file_name("Photo.JPG") == "avatar.jpg"`.
- [ ] **Step 2–4:** fail → implement → pass.
- [ ] **Step 5: Manual check:** delete `app.json` → first-run screen; pick folder → Home with name.
- [ ] **Step 6:** Commit `feat: profile editor, first-run vault picker and notices`.

### Task 10: README, perf measurement note, final checks

**Files:** Modify `README.md`

- [ ] **Step 1:** README: what Pecchi is, status, build/run (`cargo run --release`), vault layout, how to share a theme (copy the folder), how to measure RAM (Task Manager → Details → "Memory (private working set)", idle on Home, no background image; report cold start + RAM).
- [ ] **Step 2:** `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test` → all clean.
- [ ] **Step 3:** Commit `docs: README for the shell`; push.
