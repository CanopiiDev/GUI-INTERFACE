# LOTC Skin Editor Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give Pecchi's skin editor a LOTC-style auto-shading engine with presets, materials and full controls, plus the missing editor tools: zoom and pan, bottom view, line, rectangle and move, locks, mirror modes, palettes, and Classic/Slim export.

**Architecture:**
- The engine stays in `src/skin/shade.rs`. It produces a `ShadeMap` (lightness, hue, saturation), composited non-destructively in `doc.rs`.
- Editor tools stay in `src/skin/tools.rs` and `select.rs`.
- The UI stays in `src/pages/skins/*`.
- There are no new crates.

**Tech Stack:** Rust 2024, egui/eframe 0.38, image, serde_json.

**Spec:** `docs/superpowers/specs/2026-12-10-lotc-skin-editor-design.md`

## Global Constraints

- No new dependencies.
- Code has comments.
- App UI text is English.
- Old skin folders still load: new settings fields are `#[serde(default)]`, and a missing saturation map reads as zero.
- The layers are never changed by Auto-shade until Apply/Bake.
- Every task ends with `$SP/check.sh` green: fmt, clippy `-D warnings`, and tests.

## Review Focus

1. A skin that is already fully shaded must come out nearly unchanged. The adaptive intensity is what ensures this. Test: `shaded_skin_changes_little`.
2. Near-white and near-black areas must not clip to 255 or 0. Test: `white_never_burns_out_black_never_crushes`.
3. Old `skin.json` files without the new settings must load. Test: `old_settings_load_with_defaults`.
4. Panning or zooming must not break picking in 3D or 2D. Test: `pick_follows_pan_and_zoom`.
5. Move with an empty selection, or on a locked layer, does nothing and makes no undo step. Test: `move_needs_a_selection_and_an_unlocked_layer`.

---

### Task 1: LOTC shading engine

**Files:**
- Modify: `src/skin/doc.rs` (ShadeMap.sat, ShadeSettings fields, `apply_shade`).
- Modify: `src/skin/shade.rs` (engine).
- Modify: `src/skin/store.rs` (sat map stored in `shade.png`'s blue channel).

**Interfaces:**
- `ShadeMap { light: Vec<i8>, hue: Vec<i8>, sat: Vec<i8> }`
- `pub enum Material { Auto, Skin, Hair, Fabric, Leather, Metal, Armour, Fur, Cloth }`
- `pub struct MaterialOverride { layer: usize, color: [u8; 3], material: Material }`
- `SkinDoc.materials: Vec<MaterialOverride>`
- `pub enum Preset { SoftLotc, DetailedLotc, RichArtistic }`
- `ShadeSettings` gains the fields `preset`, `highlight`, `shadow`, `ao`, `saturation`, `contrast`, `softness`, `light`, `temperature`, plus `fn for_preset(Preset) -> ShadeSettings`.
- `pub fn apply_shade(rgb, light: i8, hue: i8, sat: i8) -> [u8; 3]` replaces the use of `apply_light` in `shade_texel`.
- `pub fn material_of(doc, regions, region_of, i) -> Material` (the auto guess plus the override).

Tests:
- `top_is_lighter_than_sides`
- `limb_bottom_third_is_darker_than_upper_middle`
- `area_edges_darker_than_middle`
- `steps_are_whole_pixel_art_steps`
- `back_is_lit_like_the_front`
- `no_side_is_left_dark`
- `detailed_area_is_shaded_less_than_flat`
- `white_never_burns_out_black_never_crushes`
- `shadows_richer_highlights_paler`
- `hair_gets_strands`
- `metal_has_sharper_highlights_than_fabric`
- `presets_order_by_strength`
- `old_settings_load_with_defaults`
- `shaded_skin_changes_little`

There is also an ignored test, `calibrate`, that reads `PECCHI_REFS`/`PECCHI_OUT`.

### Task 2: Shade panel presets and controls

**Files:** `src/pages/skins/shade_panel.rs`, `src/pages/skins/editor.rs` (Compare and Original, the Auto-shade on/off toggle).

**Interfaces:**
- `SkinDoc.shade_on: bool`, default true and stored in the meta.
- `ShadePanel.compare: bool`, `ShadePanel.material(area, Material)`.

Tests:
- `preset_fills_sliders_and_reset_restores`
- `material_pick_changes_preview_once`
- `shade_off_hides_but_keeps_the_map`

### Task 3: Camera zoom and pan in 3D and 2D, bottom view

**Files:** `src/skin/view3d.rs` (Camera.pan, target zoom, Bottom), `src/pages/skins/canvas.rs` (View2d{zoom,pan}), `editor.rs`.

**Interfaces:**
- `Camera { pan: Vec2, target_zoom: f32 }`
- `fn zoom_at(&mut self, factor, pointer, rect)`
- `fn step(&mut self, dt) -> bool` (returns whether it is still moving)
- `canvas::View2d { zoom, pan }`
- `fn texture_rect_in(area, &View2d)`

Tests:
- `pick_follows_pan_and_zoom`
- `zoom_keeps_point_under_pointer`
- `zoom_eases_and_stops`
- `bottom_view_looks_up`
- `zoom_2d_keeps_texel_under_pointer`

### Task 4: Line, Rectangle, Move, locks

**Files:** `src/skin/tools.rs`, `src/skin/doc.rs` (PaintLayer.locked), `editor.rs`, `layers.rs`.

**Interfaces:**
- `Tool::{Line, Rect, Move}`
- `tools::line_texels(a, b)`
- `tools::rect_texels(a, b)`
- `tools::move_selection(doc, sel, dx, dy) -> Selection`
- `PaintLayer.locked`
- `Editor.lock_base/lock_outer`

Tests:
- `line_is_pixel_perfect`
- `rect_outline`
- `move_selection_moves_pixels_and_selection`
- `move_needs_a_selection_and_an_unlocked_layer`
- `locked_layer_is_not_painted`
- `locked_outer_is_not_painted`
- `line_in_3d_stays_on_one_face`

### Task 5: Mirror modes and palettes

**Files:** `src/skin/tools.rs` (Mirror{sym,h,v}), `src/skin/palettes.rs` (new), `editor.rs`.

Tests:
- `vertical_mirror_flips_within_face`
- `horizontal_and_symmetry_combine`
- `palette_save_load_delete`

### Task 6: Export as Classic or Slim

**Files:** `src/skin/store.rs` (`convert_model(img, from, to)`), `editor.rs` (File ▸ Export as Classic/Slim).

Tests:
- `classic_to_slim_to_classic_keeps_the_outer_columns`
- `export_is_64x64_rgba_with_alpha`

### Task 7: 3D view settings, UI refinement, README, manual checks

Covers lighting on/off and strength, the background colour, and the grid toggle in the view menu.

Manual checks in Xvfb:
- every preset on a flat skin and on the reference skins;
- zoom, pan and the bottom view;
- line, rectangle and move;
- locks.

Also update the README and the PR body, then run the final review.
