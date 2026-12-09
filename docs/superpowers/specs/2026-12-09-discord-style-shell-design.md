# Pecchi look 2: a professional, Discord-style shell

Status: agreed in conversation on 2026-12-09. The owner said "maak maar"
and asked for screenshots afterwards, so the calls marked *(my call)* were
made by the builder and are listed for review.

## Why

The first shell works but looks like a prototype ("redelijk simpel"). The
owner wants Pecchi to look and feel like a real, finished app. Discord is
the app they use every day, so it should feel like Discord: they already
know where everything is. They don't use Obsidian, so nothing is borrowed
from it. For documents and spreadsheets, Google Docs/Sheets habits apply
later (not in this project).

This project is the **base look** that everything after it builds on:
MySpace-style profiles (with GIF avatars/banners), music "now playing"
(Windows media session, no Spotify login), the skin editor (auto-shading
and layers first) and the Drive come afterwards, each as its own project.

## Goals

- The layout of Discord, with Pecchi's own colours and logo:
  1. a **custom title bar** (frameless window) with Pecchi's mark and
     minimise / maximise / close;
  2. a **rail** of round icons on the far left (like the server list):
     Home on top, a divider, then Drive, Characters, Images, Skins, Send;
  3. a **sidebar column** (like the channel list) with the current page's
     sub-views, and the **user panel** at the bottom (avatar, name, theme
     toggle, settings gear);
  4. a **main area** with a header bar (icon, title, short description,
     search pill) and the content.
- The details that make it feel like a real app: hover and selection
  animations, Discord-like tooltips, shadows, a consistent type scale,
  polished empty states instead of bare "Coming soon" text.
- **Settings as a full-screen overlay** like Discord's: categories on the
  left, content on the right, a round close button with "ESC", and `Esc`
  closes it. The profile editor moves into it ("My profile").
- **A mini profile card** pops up when you click your avatar in the user
  panel (banner, big avatar, name, bio, "Edit profile").
- **Quick switcher**: `Ctrl+K` opens a centred search box that jumps to any
  page, sub-view or action; arrows + Enter, `Esc` closes.
- A polished first-run screen and restyled toasts.
- **Start with the computer** (added by the owner mid-design): a setting
  "Start Pecchi when my computer starts", like Discord's "Open Discord",
  plus "Start minimised". The first-run screen has the first one switched
  on, so after setup Pecchi opens by itself. Uses the `auto-launch` crate
  (MIT, the one Tauri's autostart plugin uses): Windows registry Run key,
  macOS login item, Linux `~/.config/autostart`.
- Everything stays themeable: the new surface colours are part of
  `theme.json`, and old theme files keep working.

## Non-goals

- No real Drive/Characters/Images/Skins/Send features yet: their sub-views
  show designed empty states.
- No MySpace profile, GIF animation, music or skin editor yet.
- No translation: the UI stays in English for now *(my call: open-source
  audience, all existing text is English; a Dutch translation can be a
  setting later)*.

## Anti-goals

- A copy of Discord: no Discord colours (blurple), logo, names or assets.
- Anything that makes Pecchi slower to start or busy while idle:
  animations only repaint while they run; idle CPU stays at zero.

## Constraints

- Rust + egui/eframe 0.38 (glow), as before. Two small new dependencies:
  `auto-launch` (start with the computer) and `chrono` (local time for the
  greeting; std has no time zones).
- The vault format stays compatible: old `theme.json` / `settings.json`
  load without changes.

## Approaches considered

1. **Restyle the current layout** (sidebar + cards) with better colours
   and shadows. Cheap, but it still wouldn't feel like Discord.
2. **Discord's four-column layout with our own look** (chosen): rail,
   sidebar column, main area, overlays. More work, but it matches how the
   owner already works every day, and gives each future feature an
   obvious home (its sub-views in the sidebar column).
3. **Web-style UI (Tauri)**: ruled out earlier for RAM.

## Decisions

- **Colours** *(my call)*: a "peach" accent (`#ff8a65`, dark text on it)
  as Pecchi's own identity, a nod to the name. Dark surfaces in three
  levels like Discord: rail darkest, sidebar, main area lightest. Light
  theme mirrors this with a deeper coral accent and white text.
- **Theme file**: new optional colours `rail`, `sidebar`, `main`,
  `danger`, `success`. When missing they are derived from `panel` and the
  accent, so old themes still look right. The theme editor shows each with
  an "Auto" switch.
- **Title bar** *(my call)*: Pecchi draws its own, with resize handles on
  the window edges. A setting ("Use Pecchi's title bar") switches back to
  the system frame live, in case it misbehaves on some system.
- **Home** *(my call; the owner didn't pick)*: opens on an "Overview": a
  greeting banner, quick-action tiles (disabled until their feature
  exists) and one card per part of the app. Sidebar views: Overview,
  Recent, Starred.
- **Sub-views per page** *(my call)*:
  - Drive: All files, Recent, Starred, Trash.
  - Characters: All characters, Groups.
  - Images: All images, Minecraft screenshots, Albums.
  - Skins: Library, Editor, Templates.
  - Send: Nearby PCs, Received, Sent.
- **Settings categories**: My profile, Appearance (mode + theme cards),
  Theme editor, Window (title bar, start with computer, start minimised),
  Vault, About (version, shortcuts).
- **Start-up settings live in `app.json`** (they belong to this computer,
  not to the vault). The real OS registration is the source of truth: the
  toggle shows what the OS has, so it can't drift out of sync.
- **Window icon**: Pecchi's mark, drawn in code (no image file needed).

## Left to the builder

Exact sizes, spacing and animation timings (close to Discord's: rail 72
px, sidebar 240 px, headers 48 px, ~150 ms animations), icon choices from
Phosphor, and the wording of empty states.
