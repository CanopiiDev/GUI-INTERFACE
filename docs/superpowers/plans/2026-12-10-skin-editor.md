# Skin Editor and Desktop Shortcut Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A Minecraft skin editor in Pecchi's Skins page (2D + 3D painting, layers, button-driven auto-shading with a draggable sun and heights, templates, plain-file storage), plus a one-time Desktop/Start-menu shortcut and an exe icon on Windows.

**Architecture:** Pure logic lives in `src/skin/` (geometry, document, storage, history, session, tools, 3D projection, auto-shade), each unit-tested without egui. The UI lives in `src/pages/skins/` and only calls that logic. The 3D view is CPU-projected textured quads in an `egui::Mesh` with an orthographic camera.

**Tech Stack:** Rust 2024, egui/eframe 0.38 (glow), `image` 0.25 (PNG), serde/serde_json, `mslnk` (Windows `.lnk`), `winresource` (Windows exe icon, build-dependency).

**Spec:** `docs/superpowers/specs/2026-12-10-skin-editor-design.md`

## Global Constraints

- Skins are Minecraft Java 64×64 RGBA, standard UV layout; Classic arms 4 px wide, Slim 3 px. 64×32 legacy skins are converted on import.
- Storage per skin: `<vault>/skins/<name>/skin.json`, `layer-<n>.png`, `shade.png`, `hand.png`, `skin.png`; templates under `<vault>/skins/templates/<name>/`.
- `skin.png` is always regenerated; layer PNGs + `skin.json` are the source of truth; Open imports a copy, never writes the original.
- Hidden layers are left out of `skin.png`/Export; base/overlay/body-part toggles are view-only.
- Hand work (`hand.png`, layers with `shaded = false`) is never changed by Auto-shade.
- No Mojang skins (Steve/Alex) shipped; built-in templates are original simple shapes.
- Idle CPU 0 (repaint only on input, animation or autosave timer); no auto-spinning 3D.
- UI text English; code commented; no SQL.
- Shortcut: only Windows, only GitHub builds (`update::release_version().is_some()`), only once (`AppConfig.shortcuts_created`).

## Review Focus

1. **A PNG that isn't a skin** (wrong size, not a PNG, 0 bytes): Open shows an error, nothing is created in the vault. Test: Task 3 `import_rejects_wrong_size_and_garbage`.
2. **Names with slashes, dots or an existing name** (New/Save as/Rename/Save as template): a safe, unique folder; never outside `skins/`. Test: Task 4 `names_are_safe_and_unique`.
3. **Mirror and brush near face edges and on Slim arms**: never paint into another face or into Slim's unused columns. Tests: Task 2 `slim_arm_unused_texels_have_no_owner`, Task 5 `brush_stays_on_its_face`.
4. **Undo after Apply/Bake/Fill**: one Ctrl+Z restores the whole step. Test: Task 4 `edit_is_one_undo_step`.
5. **Skin folder edited or deleted outside Pecchi while open**: saving recreates the folder; a broken `skin.json` opens as an error notice, not a crash. Test: Task 3 `load_reports_broken_json`, Task 4 `save_recreates_missing_folder`.

---

### Task 1: Desktop/Start-menu shortcut and exe icon

**Files:** Create `src/shortcut.rs`, `build.rs`, `assets/pecchi.ico`; modify `Cargo.toml`, `src/main.rs`, `src/app_config.rs`, `src/app.rs`.

**Interfaces — Produces:**
- `AppConfig.shortcuts_created: bool` (serde default false)
- `pub fn shortcut_paths(desktop: Option<&Path>, appdata: Option<&Path>) -> Vec<PathBuf>` → `[<desktop>/Pecchi.lnk, <appdata>/Microsoft/Windows/Start Menu/Programs/Pecchi.lnk]` (each only if its base is known)
- `pub fn should_create(config: &AppConfig, is_release: bool, is_windows: bool) -> bool`
- `pub fn create_all(exe: &Path) -> Result<(), String>` (Windows: `mslnk::ShellLink::new(exe)?.create_lnk(path)`; elsewhere a no-op `Ok(())`)

- [ ] Tests (`shortcut::tests`): `shortcut_paths_desktop_and_start_menu` (both paths exact; `None` bases skipped); `only_release_windows_builds_once` (`should_create` true only for `(false, true, true)`); `app_config_shortcuts_created_defaults_false` (old `app.json` without the field loads as false).
- [ ] Run → FAIL; implement; in `PecchiApp::new`, when `should_create`, call `create_all(exe)`, set `shortcuts_created = true` regardless of result, save config; a failure is one error notice "Couldn't create the desktop shortcut: …".
- [ ] Icon: a test-only helper `logo_ico_matches_committed_file` writes `assets/pecchi.ico` (16/32/48/256 px from `shell::logo::icon_data`) when `PECCHI_WRITE_ICO=1`, else asserts the committed file decodes and contains 4 sizes. `build.rs`: on `CARGO_CFG_TARGET_OS == "windows"`, `winresource::WindowsResource::new().set_icon("assets/pecchi.ico").compile()`; `winresource` under `[target.'cfg(windows)'.build-dependencies]`.
- [ ] `cargo test`, clippy, fmt; commit `feat: desktop and Start-menu shortcut on first start; exe icon`.

### Task 2: Skin geometry (`src/skin/layout.rs`)

**Interfaces — Produces:**
- `pub const SKIN: u32 = 64;`
- `enum Model { Classic, Slim }` (serde, Default Classic); `enum Part { Head, Body, RightArm, LeftArm, RightLeg, LeftLeg }`; `enum Face { Top, Bottom, Right, Front, Left, Back }`
- `struct Rect { x, y, w, h: u32 }`, `struct Cuboid { part: Part, overlay: bool, size: [u32; 3] /* w,h,d */, uv: [u32; 2], min: [f32; 3] /* model px, y up, front faces −z */, inflate: f32 }`
- `pub fn cuboids(model: Model) -> [Cuboid; 12]` (6 base then 6 overlay, same part order)
- `impl Cuboid { pub fn face_rect(&self, face: Face) -> Rect }` (MC box UV: Top `(u+d, v, w, d)`, Bottom `(u+d+w, v, w, d)`, Right `(u, v+d, d, h)`, Front `(u+d, v+d, w, h)`, Left `(u+d+w, v+d, d, h)`, Back `(u+2d+w, v+d, w, h)`)
- `pub fn face_normal(face: Face) -> [f32; 3]`
- `struct Texel { cuboid: usize, face: Face, u: u32, v: u32 }`; `pub fn texel_at(model, x, y) -> Option<Texel>`; `pub fn texel_xy(model, t: Texel) -> (u32, u32)`; `pub fn surface_point(model, t: Texel) -> [f32; 3]` (centre of the texel on the inflated box)
- `pub fn mirror(model, x, y) -> Option<(u32, u32)>` (right↔left arm/leg incl. sleeves/pants, flipped across the face; head/body mirror within themselves around the vertical centre line; side faces swap Right↔Left)
- `pub fn upgrade_legacy(img: &RgbaImage) -> RgbaImage` (64×32 → 64×64: copy top half, build left arm/leg from right ones mirrored)

- [ ] Tests: `head_and_hat_front_rects` (head Front `{8,8,8,8}`, hat Front `{40,8,8,8}`); `body_and_limbs_front_rects` (body `{20,20,8,12}`, jacket `{20,36,8,12}`, right arm Classic `{44,20,4,12}` Slim `{44,20,3,12}`, left arm `{36,52,4,12}`, left sleeve `{52,52,4,12}`, right leg `{4,20,4,12}`, left leg `{20,52,4,12}`, pants `{4,36,4,12}`, left pants `{4,52,4,12}`); `texel_round_trip` (every owned texel: `texel_xy(texel_at(x,y)) == (x,y)`); `slim_arm_unused_texels_have_no_owner` (Slim: `texel_at(54,20..32)`/back column outside 3 px → `None`; Classic owns them); `mirror_maps_right_arm_to_left_arm` (Classic `mirror(44,20) == Some((39,52))`, mirror twice = identity for all owned texels, both models); `legacy_skin_is_upgraded` (64×32 input: left-leg front equals horizontally flipped right-leg front).
- [ ] Run → FAIL; implement; run → PASS; clippy/fmt; commit `feat: skin geometry (UV layout, mirror, legacy upgrade)`.

### Task 3: Skin document and storage (`src/skin/doc.rs`, `src/skin/store.rs`)

**Interfaces — Consumes:** Task 2. **Produces:**
- `struct PaintLayer { name: String, visible: bool, opacity: f32, shaded: bool, pixels: RgbaImage }`
- `struct ShadeSettings { sun: [f32; 3], strength: f32, texture: f32, color_shift: f32 }` (Default: sun normalised `[-0.4, 0.8, -0.45]`, 0.5, 0.25, 0.4)
- `struct ShadeMap { light: Vec<i8>, hue: Vec<i8> }` (4096 each; 0 = neutral)
- `struct HeightOverride { layer: usize, color: [u8; 3], height: i8 }`
- `struct SkinDoc { name: String, model: Model, layers: Vec<PaintLayer>, active: usize, shade: ShadeMap, hand: Vec<i8>, settings: ShadeSettings, heights: Vec<HeightOverride>, palette: Vec<[u8; 4]>, shade_stale: bool }`
- `SkinDoc::new(name, model)` (one empty layer "Layer 1"); `fn flatten(&self) -> (RgbaImage, Vec<Option<usize>>)` (visible layers, opacity, alpha-over; topmost contributing layer per texel); `fn composite(&self) -> RgbaImage` (flatten → shade on texels whose top layer is shaded → hand on all); `fn bake(&mut self)`
- `pub fn apply_light(rgb: [u8; 3], light: i8, hue: i8) -> [u8; 3]` (HSL: L += light/127·0.5 clamped; hue rotates by hue/127·30°, toward blue for negative; saturation += |hue|/127·0.15)
- `store`: `skins_dir(&Vault) -> PathBuf`, `templates_dir(&Vault) -> PathBuf`, `save(dir, &SkinDoc) -> io::Result<()>`, `load(dir) -> Result<SkinDoc, String>`, `import_png(bytes: &[u8], name: &str) -> Result<SkinDoc, String>`, `export_png(&SkinDoc, path) -> io::Result<()>`, `struct SkinEntry { name: String, dir: Option<PathBuf>, loose_png: Option<PathBuf> }`, `list(parent: &Path) -> Vec<SkinEntry>` (folders with `skin.json` + loose `*.png`, skipping `templates`, sorted by name)
- `shade.png`: R = light+128, G = hue+128, B = 128, A = 255; `hand.png`: R = light+128, rest as shade.

- [ ] Tests: `new_doc_is_blank_classic_one_layer`; `hidden_layer_left_out_of_composite`; `opacity_blends`; `unshaded_layer_pixels_ignore_shade` (shade −60 everywhere: texel from a `shaded=false` top layer unchanged, from a shaded layer darker); `hand_applies_on_top_of_everything`; `bake_moves_shade_and_hand_into_layers` (composite before == composite after; maps all 0; `shade_stale` false); `apply_light_neutral_is_identity`; `save_load_round_trip` (layers, names, settings, heights, palette, maps equal; `skin.png` equals `composite()`); `save_removes_stale_layer_files` (3 layers saved then 1 → `layer-1.png`, `layer-2.png` gone); `import_rejects_wrong_size_and_garbage` (32×32, empty bytes, text → `Err`, message mentions "64×64"); `import_64x32_upgrades`; `load_reports_broken_json` (`Err` naming the file); `list_finds_folders_and_loose_pngs` (skips `templates`).
- [ ] Run → FAIL; implement; run → PASS; commit `feat: skin document, compositing and plain-file storage`.

### Task 4: History and editing session (`src/skin/history.rs`, `src/skin/session.rs`)

**Interfaces — Consumes:** Task 3. **Produces:**
- `struct History` with `push(&mut self, before: SkinDoc)`, `undo(&mut self, doc: &mut SkinDoc) -> bool`, `redo(&mut self, doc: &mut SkinDoc) -> bool`; cap 100; a push clears redo.
- `struct Session { doc: SkinDoc, dir: PathBuf, history: History, dirty_since: Option<Instant> }`
- `Session::new_empty(skins: &Path, model: Model) -> io::Result<Session>` ("Untitled skin", "Untitled skin 2", …, saved at once); `from_template(skins, template_dir) -> Result<Session, String>`; `open(dir) -> Result<Session, String>`; `import(skins, png: &Path) -> Result<Session, String>`
- `fn edit(&mut self, now: Instant, f: impl FnOnce(&mut SkinDoc))` (one undo step; marks dirty; sets `shade_stale` when layers changed); `begin_stroke(now)` / `end_stroke()` so a drag is one step; `undo(now)`, `redo(now)`
- `fn save(&mut self) -> io::Result<()>` (creates the folder if missing); `save_as(&mut self, skins, name) -> Result<(), String>` (copy, continue in copy); `rename(&mut self, skins, name) -> Result<(), String>`; `save_as_template(&self, templates: &Path, name) -> Result<PathBuf, String>`
- `fn autosave_in(&self, now) -> Option<Duration>` (1 s after the last edit; `Some(ZERO)` when due)
- `pub fn unique_dir(parent: &Path, wanted: &str) -> Option<PathBuf>` (via `vault::safe_child`; appends " 2", " 3"…)

- [ ] Tests: `undo_redo_round_trip`; `history_caps_at_100`; `edit_is_one_undo_step` (an edit changing 2 layers + shade undoes in one call); `stroke_is_one_undo_step`; `new_empty_creates_untitled_folders` (twice → "Untitled skin", "Untitled skin 2", both with `skin.json`); `names_are_safe_and_unique` ("a/b", "..", "" → `Err` or sanitised inside `skins/`; existing name → " 2"); `save_as_switches_to_copy`; `rename_moves_folder`; `save_as_template_appears_in_templates`; `save_recreates_missing_folder`; `autosave_due_one_second_after_edit`.
- [ ] Run → FAIL; implement; run → PASS; commit `feat: skin editing session with undo/redo and autosave`.

### Task 5: Paint tools (`src/skin/tools.rs`)

**Interfaces — Consumes:** Tasks 2–3. **Produces:**
- `enum Tool { Pencil, Eraser, Fill, Eyedropper, Lighten, Darken, Line, Noise }`
- `struct Brush { size: u32 /* 1..=4 */, mirror: bool, noise: f32, color: [u8; 4], step: i8 /* default 16 */ }`
- `pub fn stamp(doc: &mut SkinDoc, tool: Tool, brush: &Brush, x: u32, y: u32, seed: u64)` (Pencil/Eraser/Noise write the active layer; Lighten/Darken change `doc.hand` by ±step, clamped; square of `size` texels anchored at the texel, clipped to the same face; mirror applies the same to `layout::mirror`)
- `pub fn fill(doc, x, y, color: [u8; 4], mirror: bool)` (4-connected texels of equal colour in the active layer, on the same face)
- `pub fn line(doc, tool, brush, from: (u32, u32), to: (u32, u32))` (Bresenham in texture space, stamping only owned texels)
- `pub fn pick_color(doc, x, y) -> Option<[u8; 4]>` (from `composite`)
- `pub fn recolor(doc: &mut SkinDoc, layer: usize, from: [u8; 3], to: [u8; 3])` (also moves matching `HeightOverride`s)

- [ ] Tests: `pencil_paints_active_layer_only`; `brush_stays_on_its_face` (size 4 at a face's last column paints nothing on the neighbour face); `mirror_paints_both_arms`; `eraser_clears_alpha`; `fill_stops_at_face_and_colour_edges`; `darken_changes_hand_not_layers` (and clamps at −127); `noise_is_deterministic_per_seed`; `line_skips_unowned_texels`; `recolor_moves_height_override`.
- [ ] Run → FAIL; implement; run → PASS; commit `feat: skin paint tools`.

### Task 6: 3D view maths (`src/skin/view3d.rs`)

**Interfaces — Consumes:** Task 2. **Produces:**
- `struct Camera { yaw: f32, pitch: f32, zoom: f32 }` (Default yaw 0.35, pitch 0.15, zoom 1.0; pitch clamped ±1.4, zoom 0.5..4)
- `struct Visibility { base: bool, overlay: bool, parts: [bool; 6] }` (Default all true)
- `pub fn project(cam: &Camera, rect: egui::Rect, p: [f32; 3]) -> egui::Pos2` (orthographic; model centred, 32 px tall fills 80 % of rect height at zoom 1)
- `pub fn mesh(model, skin: &RgbaImage, tex: egui::TextureId, rect, cam, vis) -> egui::Mesh` (one quad per visible, front-facing face; boxes sorted far→near, each overlay right after its base; UVs at texel corners)
- `pub fn pick(model, skin: &RgbaImage, rect, cam, vis, pos: egui::Pos2) -> Option<(u32, u32)>` (nearest hit; an overlay texel with alpha 0 is passed through)
- `pub fn sun_from_screen(cam, rect, pos: egui::Pos2) -> [f32; 3]` and `sun_to_screen(cam, rect, sun) -> egui::Pos2` (sun on a sphere around the model, front hemisphere toward the viewer)

- [ ] Tests: `front_camera_pick_hits_head_front` (yaw 0, pitch 0: centre of the head → texel in `{8,8,8,8}`); `pick_passes_transparent_overlay` (opaque hat texel → hat; transparent → head); `back_faces_are_culled` (yaw 0: no quad uses a Back face rect); `hidden_part_not_pickable`; `sun_screen_round_trip`.
- [ ] Run → FAIL; implement; run → PASS; commit `feat: orthographic 3D skin view maths and picking`.

### Task 7: Auto-shade (`src/skin/shade.rs`)

**Interfaces — Consumes:** Tasks 2–3. **Produces:**
- `struct Region { layer: usize, color: [u8; 3], texels: Vec<(u32, u32)> }`; `pub fn regions(doc) -> (Vec<Region>, Vec<Option<usize>>)` (per face, 4-connected equal flat colour and same top layer)
- `pub fn guess_height(doc, regions, i) -> i8` (layer index ×4 as base; overlay +8; skin-tone hue (15–50°, low-mid saturation) −1; an area touching one region on two opposite sides (crossing) +1; an area fully enclosed by one region +1)
- `pub fn heights(doc, regions) -> Vec<i8>` (guess, then `doc.heights` overrides by (layer, colour))
- `pub fn auto_shade(doc: &SkinDoc) -> ShadeMap`:
  - **volume:** rounded normal = normalise(face normal + 0.6·(surface point − box centre)/half-size); light = dot(normal, sun); maps to ±strength·90
  - **cast shadow:** for each texel, look 1 and 2 texels toward the sun on the same face (and across a face edge via `surface_point` neighbours); a higher region there darkens by strength·60 (1 px) / ·30 (2 px)
  - **texture:** hash(x, y) noise ±texture·25
  - **colour shift:** hue = −color_shift·(darkness)·127 for darker texels, +color_shift·(lightness)·60 for lit ones
  - texels with no top layer, or whose top layer is unshaded, get 0.

- [ ] Tests: `lit_side_brighter` (flat grey body, sun from above: Top face light > Bottom; front top row > bottom row); `belt_casts_shadow_below` (belt layer 2 over shirt layer 1: shirt texel right under the belt darker than 3 rows lower; texel right above the belt not darkened); `overlay_casts_on_base`; `single_layer_guess_crossing_and_skin` (skin tone < shirt < belt crossing the shirt); `override_raises_area`; `deterministic`; `shadows_shift_cool` (darkest texel has hue < 0); `unshaded_layer_gets_no_shade`; `hand_work_survives_reshade` (applying `auto_shade` via `Session::edit` leaves `hand` unchanged).
- [ ] Run → FAIL; implement; run → PASS; commit `feat: auto-shade: volume, cast shadows, texture, colour shift, heights`.

### Task 8: Editor screen

**Files:** Create `src/pages/skins/{mod.rs, editor.rs, color.rs, canvas.rs}`; modify `src/pages/mod.rs`, `src/workspace.rs`, `src/app.rs`.

**Interfaces — Consumes:** Tasks 2–7. **Produces:**
- `trait Page` gains `fn full_bleed(&self, view: usize) -> bool { false }` (app skips the scroll area and 24 px margin) and `fn save_now(&mut self, notices: &mut Notices) {}` (called by `Workspace::save_dirty` and on exit).
- `SkinsPage` (views Library 0, Editor 1, Templates 2) holding `Option<Session>`, tool state, `Camera`, `Visibility`, view mode `enum ViewMode { ThreeD, TwoD, Both }`, a cached `TextureHandle` updated only when the composite changes.
- Layout per spec: top bar (File/Edit/View menus, Model switch, undo/redo, 3D|2D|Both, Export), left column (colour: hue ring + SV square, RGB/HSL/HSV sliders, hex, eyedropper; tools; size; noise; mirror; palette + last 12 colours), middle (3D drag-rotate with right/left-drag split: left paints, right or middle rotates, scroll zooms; 2D zoomed texture with face outlines; grid toggle), right column (placeholder for Task 9: visibility toggles).
- File menu: New ▸ Empty (Classic/Slim), Open… (rfd), Save, Save as…, Rename…, Export PNG… (rfd). Edit: Undo/Redo. Ctrl+Z / Ctrl+Y / Ctrl+Shift+Z when no text field has focus.
- With no session, the Editor view shows an empty state with "New skin" and "Open…" buttons.

- [ ] Tests (`pages::skins::tests`): `texture_rebuilt_only_after_change` (the page's `needs_upload` flag false after an idle frame); `editor_is_full_bleed_library_is_not`.
- [ ] Manual under Xvfb: New empty, paint on 2D and 3D, mirror, undo/redo, Export PNG; idle CPU 0 with the editor open; screenshot.
- [ ] `cargo test`, clippy, fmt; commit `feat: skin editor screen (canvas, colour, tools, File menu)`.

### Task 9: Layers, visibility, Library and Templates

**Files:** Create `src/pages/skins/{layers.rs, library.rs}`, `src/skin/templates.rs`; modify `src/pages/skins/editor.rs`, `src/pages/skins/mod.rs`.

**Interfaces — Produces:**
- Layers panel: list top→bottom, active highlight, eye toggle, opacity slider, "Auto-shade this layer" toggle, rename (double-click), add, delete (not the last), move up/down; every change through `Session::edit`.
- Visibility: Base, Overlay, six body-part toggles (view only).
- `templates::builtin() -> Vec<SkinDoc>` ("Base – Classic", "Base – Slim": one flat colour per body part, skin-tone head with simple eyes), written to `templates/` on first use if missing.
- Library view: grid of `store::list(skins)` with a front thumbnail (`view3d::mesh` at yaw 0 into a small rect) and name; click opens it in the Editor; loose PNGs show "Import". Templates view: the same over `templates/` with "New from template". File ▸ New ▸ Template ▸ lists templates; File ▸ Save as template….

- [ ] Tests: `builtin_templates_are_valid` (64×64, both models present, no Mojang names); `layer_move_keeps_active_layer_selected` (pure helper `move_layer(doc, from, to)` in `skin::doc`).
- [ ] Manual: layers reorder/hide/opacity; template round trip; Library opens skins; screenshot.
- [ ] commit `feat: skin layers panel, Library and Templates`.

### Task 10: Auto-shade panel

**Files:** Create `src/pages/skins/shade_panel.rs`; modify `editor.rs`.

- Right column button **Auto-shade** (with a dot when `doc.shade_stale`). Opens a panel: presets (Above, Top-left, Top-right, Front), sliders Strength/Texture/Colour shift, "Heights: click an area → ↑ higher / ↓ lower" with the selected area outlined in 2D and 3D, **Apply**, **Cancel**, and **Bake shading** (confirm dialog).
- While open: a sun handle in the 3D view (`view3d::sun_to_screen`), dragged with the left button; the preview composite uses a temporary `ShadeMap` computed only when sun/slider/heights change (not per frame).
- Apply = one `Session::edit` setting `shade`, `settings`, `heights`, `shade_stale = false`. Cancel restores nothing (preview only). Bake = one `edit` calling `bake`.

- [ ] Tests: `preview_recomputed_only_on_change` (panel state flag); `cancel_leaves_doc_untouched`; `apply_is_one_undo_step`.
- [ ] Manual under Xvfb: paint flat shirt + belt + hair, Auto-shade with sun above vs top-left, adjust a height, Apply; hand-darken a fold, recolour shirt, re-apply: the fold stays; screenshots.
- [ ] commit `feat: auto-shade panel with draggable sun and heights`.

### Task 11: README, screenshots, final checks

- [ ] README: a "Skin editor" section (File menu, tools, layers, Auto-shade with sun and heights, where files live, shortcuts) and the desktop shortcut line under "Download and updates"; screenshots in `docs/screenshots/skin-*.png`.
- [ ] Release-build tour: start-up time, idle CPU (Skins Editor open, Auto-shade panel open), RSS.
- [ ] commit `docs: skin editor in README with screenshots`.
