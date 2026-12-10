# Advanced skin editor with LOTC auto-shading: design

Status: the user said "begin maar" (go ahead without more questions) on
2026-12-10 and supplied nine LOTC-shaded reference skins. The calls below
marked *builder's call* were made without the user.

## Why

The user wants Pecchi's skin editor to feel like PMC Skin3D × Blockbench and,
above all, to turn a flat skin into one that looks hand-shaded by an
experienced Lord of the Craft (LOTC) skin artist: subtle, warm, textured,
evenly lit, with no heavy outlines, no blur, no cel shading and no
plastic look. The full brief lists 16 sections. This design covers what is
still missing from the editor that already exists (see the 2026-12-10
skin-editor design).

## What exists already (kept)

- Java 64×64 skins, Classic and Slim models, correct UV, base and overlay
  cuboids, 64×32 import, PNG export, and 2D and 3D painting kept in sync.
- Pencil, eraser, fill, picker, noise, lighter/darker, HSL shift, and selection
  (colour, lasso, block). Left/right mirror. Undo and redo. Paint layers with
  visibility, opacity and order.
- A colour wheel with RGB/HSL/HSV sliders, hex input, recent colours and the
  skin palette.
- The Auto-shade panel (preview, apply, bake, ↑/↓ area heights), front, back,
  left, right and top views, and the 3D floor grid.
- Layout: colour on the left, layers and outliner on the right. The tabs sit
  in the header.

## Measured LOTC style (nine reference skins)

The measurements were made per face, inside the face's dominant colour, with
value relative to that colour's mean:

| What | Measured |
|---|---|
| Step between neighbouring pixels of one colour | median 2% lightness, p90 4.7% |
| Distance from the face edge, 0/1/2/3+ px | −1.5% / +1.3% / +2.4% / +3.8% |
| Face corners | −4% |
| Front and sides, top→bottom in sixths | 0, +5, +12, +6, −10, −11 % |
| Back, top→bottom | nearly flat, within ±2% |
| Columns, left→right | −1.9, +1.7, +1.4, −1.2 % (a gentle pillow) |
| Mean of each face kind | top 101.6 · bottom 96.5 · front 93.4 · sides 93.1–93.6 · back 91.9 |
| Saturation | darker pixels +0.010, lighter pixels −0.012 |
| Hue | ≈0°; skin and yellow shadows shift toward red by 0.3–1.4° |

What this means:
- LOTC shading is a **form gradient per area plus small steps**, not
  directional sun lighting.
- The sides of the player are lit equally. Tops are lighter.
- The lightest band sits a little above the middle of a part, and the lowest
  third goes darker.
- Shadows get a touch richer, highlights a touch paler.
- Hue barely moves.

This matches Ivory's LOTC guide: shade by 1–4% per click, darker in the
corners and lighter in the middle, and shade less on detailed areas.

## Decisions

### Shading engine (core of this work)

One engine. Its output stays a non-destructive `ShadeMap` (lightness, hue,
and now **saturation** per texel). It is made from:

1. **Form.** The measured vertical profile along each cuboid's height on its
   side faces. The back face gets a flatter copy. Top faces are lighter and
   bottom faces a little darker. A gentle horizontal pillow is added.
2. **Area box gradient.** Inside each area (touching texels of one colour on
   one face), texels next to the area's border are darker and the inner
   texels lighter, as in the edge-distance row of the table.
3. **Ambient occlusion and cast shadow.** These come from the existing area
   heights: higher areas (overlay, belts, hair) darken the texels next to
   them. The AO slider controls this. The sun only *biases* which side the
   shadow falls on, and the light-intensity slider sets how much the sun
   counts.
4. **Materials.** Each area gets a material, either auto-detected from colour
   and place or picked by the user per (layer, colour), the same way heights
   are. The materials are skin, hair, fabric, leather, metal, armour, fur and
   cloth. Each one sets contrast, highlight and shadow colour, saturation
   behaviour, and pattern:
   - Hair gets directional strands: column variation, lighter at the top
     of the head.
   - Metal and armour get sharper, brighter highlights.
   - Fur gets an irregular texture.
   - Skin gets warm shadows.
   - White cloth gets grey-blue shadows and a highlight cap, so it never
     turns pure white.
   - Black cloth gets charcoal tones and cool highlights.
   - Leather gets warm, rich shadows.
5. **Adaptive intensity.** Each texel's colour variance in its 3×3
   neighbourhood within the face lowers the shading. Large flat areas get
   full shading and detailed areas get little. Light added to bright pixels
   and dark added to dark pixels are compressed, so nothing burns out or
   goes black.
6. **Pixel-art steps.** The final lightness change is quantised to whole
   steps of about 2% lightness. Smooth, blur-like ramps are never produced.

### Presets and controls

Settings (`ShadeSettings`, serde-defaulted so old skins still load):
- preset;
- intensity (the old `strength`);
- highlight, shadow and AO;
- colour variation (the old `texture`);
- hue shift (the old `color_shift`);
- saturation, contrast and softness;
- light direction (the sun) and light intensity;
- colour temperature.

The three presets are **Soft LOTC** (the default), **Detailed LOTC** and
**Rich Artistic**. Each one fills the sliders, and the sliders can then be
changed. The panel also offers:
- a live preview;
- **Compare**: hold to see the original;
- an **Original** toggle;
- **Reset**: back to the preset values, with heights and materials cleared;
- **Apply**: one undo step;
- **Bake**.

A document-level **Auto-shade on/off** toggle shows or hides the stored shade
without losing it.

### Editor

1. **3D view.**
   - Zoom eases toward the pointer, over a wider range.
   - Right or middle drag pans.
   - A **Bottom** view is added.
   - A 0 / Reset view control is added.
   - 3D view settings: lighting on/off and strength (the preview shading of
     faces), background colour and floor-grid toggle.
   - Idle CPU stays at zero, because frames are only requested while the
     zoom eases.
2. **2D view.** Scroll zooms toward the pointer, and middle or right drag
   pans. The grid toggle and UV face outlines stay.
3. **Tools.**
   - **Line** and **Rectangle** (outline) work in texture space. In 3D,
     they only draw when both ends are on the same face.
   - **Move** shifts the selected texels of the active layer by whole
     pixels, as one undo step.
   - **Layer lock** applies to paint layers: a locked layer is not painted.
   - **Base / Outer lock** applies to the Minecraft layers: locked parts are
     not painted.
4. **Mirror.** Left/right body symmetry (the existing mirror), plus
   **horizontal** and **vertical** mirroring within a face. Each has its own
   toggle, and they combine.
5. **Palettes.** Custom palettes are saved as plain JSON files in the vault
   (`<vault>/skins/.palettes/<name>.json`). They can be created from the
   skin's colours, colours can be added and removed, and they can be deleted.
6. **Export.** Export **as Classic** or **as Slim**, converting the arm
   pixels when the model differs. Export is always the 64×64 RGBA texture,
   with transparency kept. Import validation already exists.

## Non-goals

- Bedrock formats, 128×128 HD skins, and custom geometry.
- Any network access, including fetching skins by player name.
- A new dependency. Everything uses `image`, `egui` and `serde`, which are
  already in the project.

## Anti-goals

These count as failures even if the code works:
- shading that reads as a filter: blur, noise speckle, black outlines or
  cel bands;
- a dark back or dark side;
- destroying the original pixels before Apply/Bake.

## Testing

Every engine rule gets a unit test. An ignored **calibration test** does
three things:
1. It flattens the reference skins by merging near-equal colours per face
   into their mean.
2. It shades the flat skins with each preset.
3. It reports the same statistics as the table above, plus the correlation
   between our change and the artist's change (original minus flat).

The goal is the right sign and order of size on every row, with no row
reversed. The references live outside the repository, in the scratchpad,
because they are the user's skins and are not ours to commit.

## Left to the builder

- Exact per-material numbers, within the measured ranges.
- Slider ranges.
- Icon choice and widget layout inside the existing columns.
