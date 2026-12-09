# GUI Shell — Design

Date: 2026-12-09
Status: draft, awaiting approval
Mockup: "A + B · Sidebar dashboard over wallpaper" on the private design canvas
(https://claude.ai/artifact/DvytQbZEoJFTchom1QKsE8#artboard-Combined)

## 1. Intent and the why

GUI-INTERFACE is a personal, open-source desktop app that replaces a set of
tools with one fast Rust program: an own "drive" (documents, spreadsheets,
Obsidian-style linked notes with a graph), a Fandom-like character wiki, an
image library fed by Minecraft screenshots (Lunar Client etc.), a Minecraft
skin editor with a skin library and 3D viewer, PC-to-PC file sending without a
server, and fully customizable themes.

The owner builds it mainly for themself, but it is open source, so things
must be customizable and the code must be readable (comments throughout).

**This document covers only the first piece: the GUI shell** — the window you
see when you open the app, its navigation, its theming, the local profile and
the vault folder. Every later feature plugs into this shell, so the shell sets
the structure the rest follows.

Why Rust + egui: the owner considers Rust "very important" because it is fast
and uses little RAM. Those two properties are the yardstick for every choice.

## 2. Goals, non-goals, anti-goals

### Goals (shell v1)

1. A native window built with **eframe/egui**, layout **A + B**:
   - full-window **background** (theme color, or an image chosen by the user),
   - a **left sidebar** (semi-transparent over the background): app name,
     sections Home / Drive / Characters / Images / Skins / Send, then at the
     bottom Settings & themes and a profile chip (avatar, name, "Edit profile"),
   - a **main area** showing the selected section.
2. A **Home** page as in the mockup: a welcome bar ("Welcome back, *name*",
   a status line, search field, "+ New" button, light/dark toggle) and
   dashboard cards: Recent files, Characters, PCs on this network,
   New screenshots, Skin library. In v1 the cards show **empty states**
   ("Nothing here yet — coming with the Drive", etc.); their real data
   arrives with later features.
3. **Section placeholders**: Drive, Characters, Images, Skins and Send each
   open a page with its title and a short "coming soon" empty state. They exist
   so the navigation and the section plug-in structure are real.
4. **Themes**, fully customizable:
   - built-in **Dark** (default) and **Light** themes,
   - a theme defines at least: background color, panel color, panel opacity
     (how much background shows through), text colors, accent color, corner
     rounding, base font size, spacing, and an optional background image path,
   - a **Settings & themes** page that edits the active theme live,
     with "Save as new theme", "Duplicate", "Reset to default",
   - themes are **plain files** (one file per theme) so people can share them,
   - the light/dark toggle in the welcome bar switches between the user's
     chosen light theme and chosen dark theme.
5. **Background**: solid color or an image (PNG/JPG/WebP), drawn behind
   everything with "cover" scaling, panels drawn on top with the theme's
   opacity.
6. **Profile** (local account): display name, avatar image, short bio.
   Editable from the sidebar profile chip. Stored in the vault. No password in
   v1.
7. **Vault folder**: on first launch the app asks the user to pick (or create)
   a vault folder. All user data lives there as plain files, Obsidian-style.
   The app remembers the last vault.
8. **Code quality**: every module and public item has a doc comment explaining
   what it is for; non-obvious logic has inline comments. The owner asked for
   comments explicitly.

### Non-goals (later projects, each brainstormed separately)

- Real document / spreadsheet / linked-notes editing and the graph view.
- Character wiki, image library, screenshot-folder watching.
- Skin editor, skin library, 3D viewer.
- PC-to-PC sending (LAN discovery + pairing, LocalSend-like).
- Search (the search field is visual only in v1; Ctrl+K focuses it).
- Auto-update via GitHub releases (mentioned in the repo description).
- Video backgrounds and Wallpaper Engine integration (see §6, open item).
- Password lock, multiple profiles.
- Plugins / scripting.

### Anti-goals (would make it a failure even if it works)

- High RAM or slow startup — anything that feels like an Electron app.
  Target: cold start well under a second on a normal PC, idle RAM in the
  tens of MB (excluding a large background image's texture).
- A web view / HTML UI. The UI is pure Rust egui.
- Hard-coded colors or sizes in UI code that a theme cannot change.
- Data locked in a database or binary format the user can't read.
- Constant repainting when nothing changes (egui should idle: repaint only on
  input or when something is animating).

## 3. Constraints

- Language: **Rust** (stable toolchain). GUI: **egui via eframe**.
- Platform: **Windows** is the owner's main platform (Lunar Client, Wallpaper
  Engine). The code must also build and run on Linux and macOS — nothing
  Windows-only in the shell.
- No server, no cloud, no SQL. Plain files in a vault folder.
- Open source; the repo is `canopiidev/gui-interface`.

## 4. Approaches considered

### GUI framework (decided: egui)

| Option | Trade-off |
|---|---|
| **egui (eframe)** — chosen | Pure Rust, light, fast; best fit for later custom-drawn tools (pixel skin editor, UV view, wgpu 3D viewer, graph view). Looks plain by default, so styling work is needed — which is what the theme system is for. Rich text editing will need extra work later. |
| Iced / Slint | Pure Rust, nicer default look; fewer ready pieces for drawing-heavy tools. |
| Tauri | Easiest looks and rich text, but UI is HTML/JS in a web view and uses more RAM — ruled out by the "Rust, fast, low RAM" priority. |

### Shell layout (decided: A + B)

Three layouts were mocked up: **A** sidebar + home dashboard, **B** launcher
tiles over a wallpaper, **C** Obsidian-style workspace with file tree and
split tabs. The owner chose **A + B**: A's sidebar and dashboard, drawn over
B's full-window background with semi-transparent panels.

## 5. Decisions on the how

### Made by the owner
- Rust; egui; layout A + B; local-only (no cloud); file-based vault, no SQL;
  local profile instead of an online account; comments in the code.

### Proposed by Claude (owner may override when reviewing this doc)
- **Renderer: glow (OpenGL)** backend of eframe. On Windows, wgpu
  (DX12/Vulkan) typically starts slower and idles at roughly 80–150 MB, while
  glow stays much closer to the low-RAM goal. egui supports custom GPU drawing
  (`PaintCallback`) with glow too, so the later 3D skin viewer remains
  possible. Switching to wgpu later is a one-line eframe option, so this is
  cheap to revisit.
- **Performance check**: early in the build, measure cold start and idle RAM
  (Windows Task Manager "Memory (private working set)", app idle on Home,
  no background image) on the owner's PC. Targets in §2 are soft goals: if
  missed, report the numbers and the cause instead of silently accepting them.
- **Icons: `egui-phosphor`** (icon font, MIT) — egui has no icon set of its own.
- **Font: Inter** bundled into the binary (SIL OFL), set as egui's
  proportional font; a theme may point to another font file.
- **File dialogs: `rfd`** (native pick-folder / pick-file dialogs).
- **Config format: JSON** via `serde` / `serde_json` (same as Obsidian, easy
  to share). Every struct uses `#[serde(default)]` so older/partial files
  still load and new fields can be added later without breaking them.
- **Where things live**:
  - App-level config (which vault was last opened, window size/position) in
    the OS config dir via the `directories` crate, e.g.
    `%APPDATA%\gui-interface\app.json`.
  - Inside the vault, a hidden settings folder like Obsidian's `.obsidian`:
    ```
    <vault>/
      .gui-interface/
        settings.json      # active light theme id, active dark theme id, current mode
        profile.json       # name, bio, avatar file name
        avatar.png
        themes/
          dark/theme.json  # built-ins are written here on first run so they can be edited
          light/theme.json
          <user-theme>/    # one FOLDER per theme, so it is self-contained when shared:
            theme.json     #   paths inside are relative to this folder
            background.png #   (optional) copied here when the user picks an image
            font.ttf       #   (optional) copied here when the user picks a font
      (later: documents, characters, images, skins … as plain folders)
    ```
- **Code structure** (single crate to start, split into a workspace later if
  needed):
  ```
  src/
    main.rs            # starts eframe, window options
    app.rs             # App struct: holds state, draws background, sidebar, current page
    vault.rs           # open/create vault, paths, read/write JSON helpers
    profile.rs         # Profile struct + load/save
    theme/
      mod.rs           # Theme struct (serde), built-in Dark/Light
      apply.rs         # Theme -> egui::Style / Visuals, fonts
      background.rs    # load image -> texture, cover-fit painting
    shell/
      sidebar.rs       # left navigation
      welcome_bar.rs   # greeting, search, + New, theme toggle
    pages/
      mod.rs           # `Page` trait: id, title, icon, fn ui(&mut self, ui, ctx)
      home.rs          # dashboard cards (empty states in v1)
      placeholder.rs   # "coming soon" page used by Drive/Characters/Images/Skins/Send
      settings.rs      # theme editor + vault info
      profile.rs       # profile editor
      first_run.rs     # pick vault folder, enter name
  ```
  Each future feature becomes a new `Page` implementation registered in one
  list, so adding a section never requires touching the sidebar code.
  The `Page` trait also has an optional `fn home_card(&mut self, ui, ctx)`
  (default: none), so each feature can bring its own Home dashboard card.
  Pages receive a shared `AppContext` (vault paths, profile, active theme,
  a way to post notices and to navigate to another page). In v1 the Home page
  draws the cards of the placeholder pages, which show empty states.
- **Sharing themes in v1**: copy a theme folder into `themes/`. The Settings
  page has an "Open themes folder" button. Import/export as a zip comes later.
- **Saving**: settings, theme and profile edits save automatically (debounced
  ~0.5 s after the last change), no Save button needed — except "Save as new
  theme", which asks for a name.
- **Missing or broken files**: if a JSON file is missing or invalid, fall back
  to defaults and show a small non-blocking notice; never crash, never
  overwrite the broken file until the user changes something.

## 6. Open items

- **Wallpaper Engine** (owner not yet asked in detail which wallpaper types
  they use). Options for later:
  1. Video backgrounds: play an MP4 from Wallpaper Engine's workshop folder.
     Requires a video decoder (e.g. ffmpeg), which adds size and complexity.
  2. **Transparent window**: eframe can create a transparent window, letting
     the live desktop wallpaper — including Wallpaper Engine "scene"
     wallpapers — show through behind the semi-transparent panels, at no
     extra cost. Needs a check that transparency works with the wgpu backend
     on Windows. Claude's current favourite.
  For v1, the theme supports solid color or image only; the background code
  should be one module so either option can be added without touching pages.
- **License** for the open-source release: owner to choose (MIT or
  MIT/Apache-2.0 are common for Rust).
- **App name**: the mockups use "[App name]"; the repo is "GUI-INTERFACE".
  The name is baked into on-disk folders (`.<app-name>/` in the vault, the OS
  config folder), so it must be settled before the first build. The paths in
  §5 use `gui-interface` as a stand-in.

## 7. Left to the builder

- Exact crate versions (use current stable releases that work together).
- Exact spacing/sizes, as long as they come from the theme and match the
  mockup's feel.
- How empty states are worded.
- Debounce timing and notice styling.
- Unit tests: at least theme/profile/settings JSON round-trips and "missing /
  broken file falls back to defaults". UI is checked by running the app.
