# Skin editor and desktop shortcut: design

Status: approved by the user on 2026-12-10.

## Why

Pecchi's user makes Minecraft skins and wants a calm, fast editor built into
the app that handles the basics without clutter, and, above all, gives real
**auto-shading**: the soft, painterly depth seen on good community skins
(volume, shadows under hair/collars/belts, cloth texture, cool shadows and
warm light), from flat colours, without losing hand work. Prior art they use
today: PMCSkin3D (planetminecraft.com/skin-editor). Pecchi should match its
layout and basics in Pecchi's own (Discord-like) style, and beat it at
shading.

Separately, Pecchi should put a shortcut on the Windows desktop by itself.

## Part A: desktop and Start-menu shortcut (small)

- On the first start of a **GitHub-built** Pecchi on Windows (when
  `update::release_version()` is `Some`), create `Pecchi.lnk` on the user's
  Desktop and in the Start menu (`%APPDATA%\Microsoft\Windows\Start
  Menu\Programs`), pointing at the running `.exe`.
- Only once: `AppConfig.shortcuts_created = true` afterwards, even if one of
  the two failed (a failure is a quiet error notice, never repeated). A
  shortcut the user deletes is not recreated. Updates keep the exe path, so
  shortcuts stay valid.
- Builds made with `cargo run` and non-Windows systems create nothing.
- The `.exe` gets the Pecchi logo embedded as its icon (Windows resource), so
  the shortcut, the taskbar and the file itself show the logo. The `.ico` is
  generated once from `shell::logo` and committed under `assets/`.
- Builder's call (decided): the `mslnk` crate writes the `.lnk`; the Desktop
  path comes from `directories::UserDirs::desktop_dir()` (follows OneDrive
  redirection); `winresource` in a Windows-only `build.rs` embeds the icon.

## Part B: skin editor

### What the user decided

- **Start:** File ▸ New ▸ **Empty** (blank 64×64) or **Template ▸ …**;
  File ▸ Open (a skin `.png`, to remix); Save; Save as…; **Save as template**;
  **Export PNG** (64×64, for Minecraft/Lunar, uploaded by the user).
- **Templates are made by the user**: any skin can be saved as a template and
  then appears under New ▸ Template and in the *Templates* view.
- **Models:** Classic (4 px arms) and Slim (3 px arms), chosen at New and
  switchable in the toolbar.
- **Painting** on the flat 2D skin **and directly on the 3D model**; a calm 3D
  view that only moves when the user drags it (no auto-spin, no showroom
  background, theme-coloured backdrop).
- **Layers** like Photoshop (name, show/hide, opacity, order), plus switching
  Minecraft's base layer and overlay (2nd layer) and single body parts on/off.
- **Auto-shading by a button**, not live:
  - **Auto-shade** opens a panel; a **sun** appears in the 3D view and is
    dragged around the model to set where light comes from (quick presets:
    above, top-left, top-right, front). Sliders: strength, texture, colour
    shift. The result previews live while the panel is open;
    **Apply**/**Cancel**.
  - It adds: **volume** (lighter towards the sun, darker away, rounded across
    each body part), **cast/contact shadows** where something higher lies over
    something lower (1–2 px, on the side away from the sun), **texture** (subtle
    per-pixel variation), **colour shift** (shadows cooler/more saturated,
    light warmer).
  - "What lies on top" comes from **heights per colour area**: higher layers
    lie higher; the overlay always lies above the base; **without layers** the
    editor guesses (skin tones lowest; an area crossing another, e.g. a belt,
    lies above it; a small area inside a bigger one, e.g. a buckle, lies
    above it). In the panel the user clicks an area and presses **↑ higher /
    ↓ lower**. Heights and the sun position are saved with the skin.
  - **Hand work always survives** re-shading and recolouring:
    - the **lighter/darker brush** is stored as a relative change ("20 %
      darker here") and follows a recolour;
    - a layer can be set to **not be auto-shaded** (eyes, buttons,
      highlights): its pixels stay exactly as painted.
    - **Bake shading** turns the current shading into plain pixels for those
      who want to finish fully by hand.
- **Tools:** pencil, eraser, fill bucket, eyedropper, lighter/darker brush,
  line, noise brush; brush size; noise strength; **mirror** (left↔right
  arms/legs/body halves); colour picker (wheel, RGB/HSL/HSV sliders, hex);
  palette per skin + last-used colours; undo/redo (Ctrl+Z / Ctrl+Y); autosave.
- **Layout** (Pecchi style, Blockbench Paint-mode arrangement — changed on
  the user's request "make the skin editor also like blockbench"; the
  PMCSkin3D basics stay):
  - top bar: File / Edit menus, model switch, undo/redo, name, Export;
  - tool bar under it: the tools in a row, then the chosen tool's options
    (size, noise/strength, mirror);
  - middle: one big viewport — the 3D player on a grid floor (red x and
    blue z axis), or the flat texture; a bar with camera angles (Front,
    Back, Right, Left, Top, reset; keys 1–5 and 0) and 3D | 2D;
  - left panel (resizable): the other view ("UV" texture, or the 3D
    preview), paintable too; an outliner with an eye per layer (base,
    overlay) and per body part;
  - right panel (resizable): colour, palette, recent colours, layers,
    **Auto-shade**.

### Goals, non-goals, anti-goals

- Goals: everything above; fast (no lag while painting); idle CPU stays 0;
  skins stored as plain files in the vault.
- Non-goals (later projects): uploading to the Minecraft account (Microsoft
  login), AI help, capes/elytra (separate textures), HD skins (128×128+),
  animation/poses, multiple lights, sharing/publishing, a 3D library grid.
- Anti-goals: clutter and distracting animation; auto-shading that destroys
  hand work; shipping Mojang's default skins (Steve/Alex) as templates;
  a format that only Pecchi can read (the exported PNG is always a normal
  skin).

### Constraints

- Rust, egui/eframe 0.38 (glow), low RAM, commented code, no SQL.
- Skin format: Minecraft Java 64×64 RGBA; standard UV layout for Classic and
  Slim. Opening a legacy 64×32 skin converts it (left limbs mirrored from the
  right). Overlay areas are their own UV regions of the same texture.

### Storage (Obsidian-like plain files)

```
<vault>/skins/<name>/skin.json        model, layers (name, visible, opacity,
                                      shaded, order), sun, sliders, height
                                      overrides per colour, palette, version
<vault>/skins/<name>/layer-<n>.png    each paint layer, 64×64 RGBA
<vault>/skins/<name>/shade.png        last auto-shade result (relative, see below)
<vault>/skins/<name>/hand.png         lighter/darker brush strokes (relative)
<vault>/skins/<name>/skin.png         the flattened skin, always current
<vault>/skins/templates/<name>/…      same layout
```

Relative maps encode per-pixel lightness change (and, for `shade.png`, hue
shift) around a neutral mid value, so they can be applied to any colour.

### Behaviour details (builder check; marked as calls where the user did not decide)

- **Already-shaded skins** (user: option A). Auto-shading is meant for flat
  colours. An opened, already-shaded skin can be painted on and touched up
  with the lighter/darker brush; Auto-shade still runs on it, but its height
  guesses work per exact colour and may be poor. A "Simplify colours" step
  (cluster near-identical shades into flat colours) is a possible later
  addition (option B), not part of this work.
- **Shading is a snapshot** (call). Apply stores `shade.png` for the pixels
  as they are. Later edits keep it: a recoloured area keeps its shading
  (relative map); newly painted shapes stay unshaded until the user presses
  Auto-shade again. While the stored shading is older than the paint, the
  Auto-shade button shows a small dot ("out of date"). Re-applying keeps
  hand work.
- **Compositing order** (call): visible paint layers bottom→top (opacity,
  alpha) → `shade.png` applied to pixels whose topmost contributing layer is
  *shaded* → `hand.png` applied to every pixel (it is the user's explicit
  hand work). **Bake** writes shade + hand into the layers (each pixel into
  its topmost contributing layer) and clears both maps; it is one undo step.
- **Height overrides** are stored per (layer, colour) (call): two areas of
  the same colour in the same layer share a height (they are the same
  material). Recolouring with the editor's colour tools carries the override
  to the new colour.
- **Saving** (call): like the rest of Pecchi, a skin autosaves into its own
  folder. File ▸ New creates `skins/Untitled skin N/` at once. *Save* saves
  now (and confirms); *Save as…* writes a copy under a new name and continues
  in the copy; *Rename…* renames the folder.
- **Source of truth** (call): `skin.json` + layer PNGs; `skin.png` is always
  regenerated from them. File ▸ Open (and a bare `.png` dropped in
  `skins/`, shown in the Library as "not yet opened") imports a **copy** into
  the vault as a one-layer skin; the original file is never written.
- **Visibility** (call): hidden *layers* are left out of `skin.png` and
  Export (as in Photoshop); the base/overlay and body-part toggles only
  affect the view.

### Approaches considered (3D view)

1. **Textured quads in egui, orthographic (chosen).** Each box face of the
   model is one quad in an `egui::Mesh` textured with the skin (nearest
   filtering); vertices are projected on the CPU; back faces culled; boxes
   drawn far-to-near, each overlay box right after its base box. With an
   orthographic camera the 2D affine texture mapping is exact. About 150
   quads, so negligible cost; no GL code; painting on 3D via CPU ray–box
   picking.
2. **OpenGL through `PaintCallback` with a depth buffer.** Pixel-perfect depth
   in every angle, but custom shaders and GL state inside egui, more code and
   more ways to break.
3. **A 3D engine crate (e.g. three-d / bevy).** Far too heavy for one model;
   conflicts with the low-RAM rule.

Approach 1 is the call, with approach 2 as the fallback if far-to-near box
ordering shows visible errors at some angles.

### Left to the builder

The exact shading maths (within the intent above); the region heuristics'
details; widget looks within Pecchi's theme; undo depth (≥ 100 steps);
keyboard shortcuts beyond Ctrl+Z/Y; built-in starter templates (simple
original base shapes with a colour per body part, not Mojang skins); how the
Library view lists skins (flat front thumbnails are fine for now).
