# Pecchi visual identity and UI redesign — design

Date: 2026-12-10. Status: awaiting the user's approval. Builder check done.

## Intent

Pecchi's look has to become its own. Two things currently make it read as
Claude/Anthropic branding: the orange ring logo and the orange/coral accent
(`#ff8a65`). On top of that, the accent is used for almost everything
(tabs, segmented controls, tool buttons, the Home hero, export button,
RGB/HSL switch), so nothing stands out and the UI looks loud.

The goal is a calm, professional desktop app for creative work that feels
deliberate and consistent. It keeps the Discord-style structure people
already know in Pecchi: far-left rail, contextual sidebar, main area.

This is a **visual redesign only**. Behaviour, features, file formats and
integrations stay as they are.

## Scope (decided with the user: "option A")

**In scope:** everything that exists today.
- The shell: title bar, rail, sidebar column, user panel, header and
  search, quick switcher, settings overlay, profile card, toasts, layers.
- Pages: Home, Settings, Profile, first run.
- Skins: the library, the editor (toolbars, UV panel, colour panel, 3D/2D
  view chrome, layers, outliner, auto-shade panel, palettes, menus).
- The empty state that the not-yet-built workspaces show (Drive,
  Characters, Images, Send). It gets a clean, honest design.

**Not in scope:**
- Building Drive/Documents, Spreadsheets, Screenshots, Characters or Send.
  Each of those is its own later project. It will use this design system.
- Any change to the skin engine, auto-shade, vault, settings semantics,
  updater or autostart.

## Goals

1. A new original logo (concept **C · Fold**, chosen by the user), with:
   - a primary lockup (mark plus "Pecchi" wordmark);
   - a compact icon;
   - a monochrome version;
   - a version for light backgrounds;
   - a version for dark backgrounds.
2. A refined dark colour system with exactly one accent, **Lagoon
   `#34b3a0`**. This was my call because the user picked only the logo; the
   user can swap it, and only one value changes. The light theme gets the
   same system.
3. A typography scale (display, title, heading, body, small/metadata,
   overline, mono) built on the existing Inter fonts.
4. One component kit that every screen uses. It covers:
   - buttons, icon buttons and segmented controls/tabs;
   - inputs and search;
   - dropdowns and menus, modals and panels;
   - cards and list rows;
   - empty and loading states;
   - tooltips, keyboard hints, toggles and scrollbars.
5. Every screen in scope moved onto the kit. After each section, check it
   in the running app.
6. Desktop responsiveness:
   - a resizable sidebar;
   - long names truncated with an ellipsis, and the full name on hover;
   - usable at the minimum window size (800×520).

## Non-goals and anti-goals

- **Non-goals:**
  - new features;
  - new workspaces;
  - a new language or framework;
  - backend rewrites;
  - new dependencies.
- **Anti-goals:** any of these makes the work a failure even if it compiles.
  - **Looking like Claude/Anthropic:** orange/coral, peach, starbursts,
    serif wordmarks, or a letter in a circle.
  - **Generic AI-app styling:** purple/neon gradients, glow effects, or
    random extra accent colours.
  - **Accent overuse:** filled accent buttons for every selected state.
  - **Lost user work:** a user's own themes are overwritten or stop
    loading.
  - **Fake workspaces:** placeholder screens that pretend features exist.
  - **Changed behaviour:**
    - a shortcut stops working;
    - a click target moves somewhere unexpected;
    - a setting is lost.

## Constraints

- Rust, egui/eframe 0.38, egui_phosphor 0.15. No new crates.
- Code comments, as everywhere in Pecchi. App UI text stays English.
- **Themes are user files.** A theme is `<vault>/.pecchi/themes/<id>/theme.json`.
  - Any field missing from the file takes its value from the built-in dark
    theme.
  - New fields must be optional (`Option`, `skip_serializing_if`), so old
    and hand-written files keep loading.
- **Built-in themes the user never changed get upgraded; edited ones stay.**
  - `ensure_builtins` already upgrades untouched v1 built-ins. It
    recognises them through `Theme::v1_dark()`/`v1_light()`.
  - Today's built-ins become v2 (`Theme::v2_dark()`/`v2_light()`, with the
    current `#ff8a65`/`#d14a26` values) so they upgrade the same way.
  - A user who edited a built-in keeps their edit.
- **The logo stays drawn in code.**
  - `src/shell/logo.rs` draws it for the in-app logo and rasterises it for
    the window icon. `icon_ico` builds the `.ico`.
  - `assets/pecchi.ico` is regenerated from the new mark, because `build.rs`
    embeds it in the Windows exe.
- The user's reference skins must never be committed or shown in committed
  screenshots. Use template skins such as "Untitled skin N".
- Every commit must pass `cargo fmt --check`, `cargo clippy -D warnings`
  and `cargo test`. CI runs on Windows.

## Approaches considered

1. **Shared design system, then screen by screen** (chosen by the user).
   - Tokens (surfaces, text levels, type scale, radii, spacing) and a
     component kit live in one place.
   - Each screen is then moved onto them, and checked in the running app
     after each section.
   - Most work, but consistent, and later workspaces inherit it.
2. **Only restyle egui's visuals in `apply.rs`.** Fast, but everything
   Pecchi paints itself would keep the old look: the rail, header, quick
   switcher, cards and editor chrome. Rejected: it gives an inconsistent
   half-redesign.
3. **Rebuild each screen from scratch.** Rejected: it touches far more
   behaviour than needed and risks regressions.

## Visual identity

### Logo: "Fold"

- **The mark:**
  - a rounded square (corner radius 0.20 of its size);
  - the top-right corner is cut off diagonally (0.34 of the size), with
    the folded-down flap drawn in that spot;
  - one small square "pixel" is knocked out near the bottom-left;
  - read together: a page (documents, notes) plus a pixel (skins,
    screenshots).
- **The wordmark:** "Pecchi" in Inter SemiBold, sitting to the right of the
  mark and vertically centred on it. The gap between them is 0.18 × the
  mark size.
- **Variants:**

| Variant | Body | Flap | Pixel |
|---|---|---|---|
| Primary / dark bg | accent | accent mixed 50 % to white | the background colour |
| Light bg | accent | accent mixed 50 % to white | the background colour |
| Monochrome (dark) | text colour `#e8eaed` | 55 % text over bg | the background colour |
| Monochrome (light) | `#1b1d21` | 55 % text over bg | the background colour |
| Compact icon | primary mark, no wordmark, on the rail colour as a rounded tile | | |

- **Small sizes:** at 16 px the pixel is kept, because the concept sheet
  showed it still reads. If it doesn't read in the real raster, the builder
  may drop it below 20 px.
- **The pixel is a hole, not paint.** It is cut out of the body. The
  painter version draws it in the surface colour behind the mark. The
  raster icon leaves it transparent, so the icon works on any taskbar.
- **Where the mark appears:**
  - title bar (16 px);
  - rail top (32 px; replaces today's ring);
  - settings overlay "About";
  - first run (large);
  - window icon and exe icon.
- **Brand assets for the repo, in `docs/brand/`:**
  - PNGs of the mark variants, made by the same rasteriser as the window
    icon. They are written by an `#[ignore]`d test
    (`cargo test -- --ignored write_brand_assets`), like the `.ico`. The
    crate is binary-only, so an example can't import `shell::logo`;
  - a brand sheet screenshot that shows the lockups.

### Colour system

**Dark (built-in default)**

| Token | Value | Used for |
|---|---|---|
| `rail` | `#0f1113` | far-left rail, sunk inputs |
| `sidebar` | `#16181b` | sidebar column, menus, popups |
| `main` | `#1b1e22` | main content area |
| `elevated` | `#23272c` | cards, toolbars, inactive buttons, list hover |
| `border` | `#ffffff12` | 1 px separators and outlines |
| `text` | `#e8eaed` | primary text |
| `text_muted` | `#9aa0a8` | secondary text, metadata |
| `text_faint` | `#6b7178` | placeholders, disabled |
| `accent` | `#34b3a0` | see the accent rules |
| `accent_text` | `#0b1f1c` | text/icons on a filled accent |
| `danger` | `#e5534b` | destructive actions, errors |
| `success` | `#46a758` | success toasts |
| `warning` | `#d4a72c` | warnings |
| `background` | `#0b0c0e` | behind everything (only visible with transparency) |

**Light**

| Token | Value | Used for |
|---|---|---|
| `rail` | `#e9e9e6` | far-left rail, sunk inputs |
| `sidebar` | `#f0f0ed` | sidebar column, menus, popups |
| `main` | `#fbfbfa` | main content area |
| `elevated` | `#ffffff` | cards, toolbars, inactive buttons, list hover |
| `border` | `#0000001a` | 1 px separators and outlines |
| `text` | `#1b1d21` | primary text |
| `text_muted` | `#5d636b` | secondary text, metadata |
| `text_faint` | `#8d9299` | placeholders, disabled |
| `accent` | `#17786a` | darker teal: 5.3 : 1 for white text on it, 4.7 : 1 as text on `sidebar` |
| `accent_text` | `#ffffff` | text/icons on a filled accent |
| `danger`, `success`, `warning` | darker variants | the builder picks values that reach 4.5 : 1 on white |
| `background` | `#e4e4e1` | behind everything |

**Accent rules.** The accent is used only for:
- the selected item's indicator (rail pill, sidebar row text/icon, list row
  bar);
- **one** primary action per view, as a filled button (for example "New
  skin" or "Export PNG");
- the focus ring on inputs;
- the active editor tool's icon;
- links, toggles that are on, slider fill, and selection outlines (for
  example the selected library card).

Selected tabs and segmented controls use the `elevated` surface with
`text`, not a filled accent:
- Library / Editor / Templates;
- Classic / Slim;
- 3D / 2D;
- RGB / HSL / HSV;
- view buttons.

Hover is a surface step (`elevated`, or `text` at ~6 % over the surface),
never accent.

**Theme fields.**
- New optional fields on `Theme`: `elevated`, `text_faint` and `warning`.
- Each one is derived when it is missing:
  - `elevated` = `main` mixed 6 % towards `text`;
  - `text_faint` = `text_muted` mixed 35 % towards `main`;
  - `warning` = `#d4a72c`.
- Default `rounding` becomes 6 (was 8). `clamped()` keeps the user-set
  range.
- **Transparency:**
  - The v3 built-ins are solid (`panel_opacity` 1.0), so what renders is
    exactly the hex values above.
  - Kit surfaces (cards, `elevated`, rows) follow `panel_opacity` the way
    panels already do (`with_opacity`), so a user theme with a background
    image keeps its see-through look.
  - Popups and menus stay solid, as today.
- **Theme editor (Settings):** the new tokens get no new rows. They are
  worked out automatically, and can be set by hand in `theme.json`. This
  keeps Settings' behaviour unchanged.

### Typography

- **Fonts:** Inter Regular and Inter SemiBold (already bundled). Monospace
  is egui's built-in monospace font, so no new font file.
- **The scale is relative to `theme.font_size`** (default 14), so the
  user's text-size setting still scales everything.

| Style | Size (at 14) | Weight | Use |
|---|---|---|---|
| Display | 22 | SemiBold | page greeting, first-run title |
| Title | 17 | SemiBold | page titles in header, modal titles, empty-state titles |
| Heading | 14 | SemiBold | card titles, panel section headers |
| Body | 14 | Regular | default |
| Small | 12.5 | Regular | metadata, hints, status lines (muted) |
| Overline | 11 | SemiBold, uppercase, +0.6 letter spacing | sidebar group labels ("BROWSE"), panel group labels |
| Mono | 12.5 | Regular | hex colours, sizes, percentages, key hints |

- egui's `TextStyle`s map onto these: Small, Body, Button, Monospace and
  Heading = Title.
- Named helpers (`type_display(theme)` etc.) live next to `semibold()` in
  `apply.rs`.

### Spacing, radii, separators

- **Spacing:** a 4-pt scale (4, 8, 12, 16, 24, 32). `theme.spacing`
  (default 8) stays the base unit.
- **Radii:**
  - small = `rounding × 0.66`: chips, checkboxes, list rows inside panels;
  - medium = `rounding`: buttons, inputs, list rows;
  - large = `rounding × 1.66`: cards, panels, modals, menus.
- **Separators:** 1 px `border`. No heavy outlines around everything:
  - panels are set apart by a change of surface;
  - borders go on inputs, cards and popups.
- **Shadows:** only on floating layers (menus, modals, tooltips, quick
  switcher). Keep them soft and small, through egui's
  `popup_shadow`/`window_shadow`, with low alpha.
- **Scrollbars:** thin floating bars that widen on hover. Use egui's
  `ScrollStyle::floating()`, styled with the `text` colour at low alpha.

### Micro-interactions

- Hover and press: surface colours fade over ~100 ms with
  `ctx.animate_bool_with_time`.
- The rail pill keeps its grow animation, shortened to ~120 ms.
- Collapsible panel headers rotate their caret.
- No bounce, no glow, no long transitions.

## Component kit

New module `src/shell/kit.rs`, or a folder if it grows. Every component:
- takes `&Theme`;
- returns an egui `Response`;
- keeps keyboard focus and tooltips working.

Existing helpers in `widgets.rs` (`view_row`, `kbd`, `toggle_switch`,
`empty_message`, `icon_chip`, tooltips) are restyled in place or moved
into the kit. Their callers keep working.

| Component | Variants / notes |
|---|---|
| Button | primary (accent fill), secondary (elevated + border), ghost (no fill, hover surface), danger; normal and compact heights (32/28 px) |
| Icon button | ghost square, 28/32 px; `selected` state = elevated + accent icon (editor tools) |
| Segmented control | for tab-like choices; selected = elevated pill + text, others muted |
| Text input / search | sunk `rail` fill, border, accent focus ring; search has the icon and an optional kbd hint |
| Dropdown / menu | sidebar fill, large radius, border, soft shadow, 28 px rows, muted shortcut text on the right |
| Modal / overlay panel | as menus; title in Title style; footer buttons right-aligned |
| Panel section header | Overline or Heading with a caret, 1 px separator below |
| List row | 28–32 px, icon + label + trailing meta; hover = elevated; selected = accent text/icon + 2 px accent bar on the left |
| Card | elevated fill, border, large radius; hover border slightly brighter; selected = accent outline |
| Empty state | 48 px icon in a muted rounded tile (no decorative dots), Title, one muted line, optional action button |
| Loading state | small spinner + muted text; used where something loads today (e.g. library thumbnails, update check) |
| Tooltip | sidebar fill, border, Small text, short delay |
| Keyboard hint | Mono in a small bordered chip |
| Toggle / slider | accent when on/filled; track in `elevated` |
| Badge | small muted chip, e.g. "Not built yet" on Home cards |

## Screens

### Shell
- **Title bar:**
  - 16 px Fold mark plus "Pecchi" in Small SemiBold;
  - the window title is centred in muted text;
  - the window buttons keep their behaviour.
- **Rail:**
  - the Fold mark tile at the top;
  - buttons are 40 px rounded squares (not circles that morph);
  - the active one gets an elevated fill, an accent icon and the accent
    pill on the left;
  - hover = elevated;
  - tooltips stay.
- **Sidebar column:**
  - resizable by dragging its edge, between 200 and 360 px, default 240;
  - the chosen width is remembered in `settings.json` as an optional field
    with that default;
  - Overline group labels;
  - kit list rows;
  - the user panel at the bottom is restyled; its behaviour is unchanged.
- **Header:**
  - page title in Title style;
  - description in muted Small, truncated with an ellipsis when narrow;
  - search field as in the kit, with the Ctrl K hint;
  - the search field shrinks before the title truncates.
- **Quick switcher, settings overlay, profile card, toasts and layers:**
  modal/menu kit styling. Behaviour is unchanged.

### Home
- **Greeting:**
  - Display style, with a muted date line;
  - the big orange gradient hero goes;
  - instead there is a calm elevated band with at most a faint 6 % accent
    wash at one edge (no gradient across the whole band).
  - The avatar and vault name stay.
- **Quick actions:** they keep their behaviour.
  - They stay hover-only tiles with the "Arrives with …" tooltip,
    including "New skin".
  - They are restyled as kit tiles: elevated fill, a muted icon and
    muted text, so they don't look clickable.
  - Making "New skin" actually create a skin is a separate follow-up.
    It would be new behaviour.
- **Recent and Starred views:** they use the kit empty state with the
  line "This view isn't built yet."
- **"Your space" cards:**
  - kit cards;
  - workspaces that aren't built show a muted "Not built yet" badge (my
    call, for honesty);
  - their "Open" still opens their page, as today.

### Not-built workspaces (Drive, Characters, Images, Send)
- Their sidebar views stay as they are.
- The empty state uses the kit: icon tile, view title, its topic line, and
  one muted line: "This workspace isn't built yet."
- The disabled "Coming soon" button goes. The line says the same thing
  without a dead control.

### Settings, Profile, First run
- Sections in kit panels with Overline labels.
- Form rows: label left, control right; long labels wrap.
- Theme picker cards are kit cards.
- First run:
  - the large Fold mark, the Display title, and the existing steps;
  - one primary button per step.

### Skins
- **Library:**
  - kit cards in a responsive grid;
  - the skin name is truncated with an ellipsis, and the full name shows
    in the hover tooltip;
  - selected = accent outline;
  - "New skin" is the one primary button.
- **Editor top bar:**
  - Library / Editor / Templates as a segmented control;
  - File / Edit as ghost menu buttons;
  - Classic / Slim as a segmented control;
  - undo/redo as ghost icon buttons;
  - skin name in Heading, truncated;
  - "Export PNG" as the single primary button.
- **Tool bar:**
  - ghost icon buttons; the active tool = elevated + accent icon;
  - groups separated by 1 px separators;
  - size and mirror controls in kit style;
  - at narrow widths the bar wraps to a second row instead of clipping.
- **View bar:**
  - the Front…Bottom presets as compact ghost buttons;
  - 3D / 2D as a segmented control;
  - the view-settings button as an icon button.
- **Side panels** (UV, Colour, Layers, Outliner, Auto-shade, Palettes):
  - kit panel section headers;
  - list rows for layers and the outliner;
  - the selected layer row = accent bar + accent text, not a filled
    brown/orange block;
  - lock and eye toggles as small ghost icon buttons (the closed lock
    stays accent-coloured);
  - RGB / HSL / HSV as a segmented control;
  - hex values in Mono.
- **The 3D/2D canvas content** (skin, grid, guides) is not restyled except
  where it uses the accent for UI chrome.

### Stray circle
The current screenshots show a large faint accent disc floating in the
main area, on both Home and the editor. It is most likely an
`empty_message` drawn where nothing is meant to show. The builder finds
the cause and fixes it as part of the empty-state work.

## Verification

- **Tests:**
  - Unit tests for tokens: derived fields, built-in values, and the v2 →
    v3 built-in upgrade.
  - Edited built-ins and custom themes survive.
  - Old theme JSON without the new fields still loads.
  - Contrast checks in both themes:
    - `text`, `text_muted` and accent-as-text on `sidebar`/`main`/`elevated`,
      and `accent_text` on `accent`: at least 4.5 : 1;
    - `text_faint`: at least 3 : 1. It is only for placeholders and
      disabled text, which WCAG exempts; today's values reach 3.4 : 1 dark
      and 3.0 : 1 light.
  - The settings width field round-trips and clamps.
  - The logo rasteriser: the pixel is transparent, the flap is lighter.
- **Run the app after each section** on Xvfb:
  - screenshot each screen at 1280×800 and at 800×520 (the minimum);
  - compare against the "before" set in the scratchpad;
  - fix layout issues before moving on;
  - check that clicks, shortcuts (Ctrl K, undo/redo, tools) and settings
    still work.
- **README:** update its screenshots (template skins only) and the logo.

## Left to the builder

- The exact module split of the kit, and which `widgets.rs` helpers move.
- The exact light-theme danger/success/warning values, within the 4.5 : 1
  contrast rule.
- Whether the pixel stays below 20 px.
- Animation timings within the ~100–150 ms range.
- How the brand sheet screenshot is produced.
