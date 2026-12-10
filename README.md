# Pecchi

Pecchi is a personal desktop app, written in Rust with [egui](https://github.com/emilk/egui),
that keeps your own things on your own PC. No cloud, no server, no database: everything lives
as plain files in a folder you choose (your *vault*), the way Obsidian does it.

What it will hold:

- **Drive**: documents, spreadsheets and Obsidian-style linked notes with a graph
- **Characters**: your own wiki of characters, linkable to documents
- **Images**: an image library that picks up Minecraft screenshots (Lunar Client and others)
- **Skins**: a Minecraft skin editor (layers, selection, templates, LOTC-style auto-shading, UV view) and a skin library with a 3D viewer
- **Send**: send files from one PC to another on your network, without a server
- **Profile** and fully customizable light/dark **themes**

## Status

This is the **app shell**, laid out like Discord:

- a server rail on the far left with one icon per part of the app;
- a channel-style sidebar with each part's views, and your profile at the bottom;
- a header with the current view and a search pill;
- a Home overview with a greeting, quick actions and cards for every part;
- a full-screen Settings window (profile, appearance, theme editor, window, vault, about);
- themes you can edit live, with background images and custom fonts;
- a profile card that pops up from your avatar.

**Skins** works (see [Skin editor](#skin-editor) below); the other parts show "Coming soon" for now.

![Home](docs/screenshots/home.png)

| | |
|---|---|
| ![Quick switcher](docs/screenshots/quick-switcher.png) | ![Settings](docs/screenshots/settings.png) |
| ![Profile card](docs/screenshots/profile-card.png) | ![Light mode](docs/screenshots/home-light.png) |
| ![First run](docs/screenshots/first-run.png) | |

### Shortcuts

| Keys | What it does |
|---|---|
| `Ctrl` + `K` | Quick switcher: jump to any page, view or setting |
| `Ctrl` + `,` | Open Settings |
| `Esc` | Close the topmost window, card or switcher |

On macOS use `Cmd` instead of `Ctrl`.

### Start with your computer

The first-run screen has a switch for *Start Pecchi when my computer starts* (on by default).
You can change it later in **Settings → Window**, together with *Start minimised*.
Pecchi registers itself the normal way for each system: the Run key for your user on Windows,
a Launch Agent on macOS and an autostart `.desktop` file on Linux. If you move the program,
it fixes the entry the next time it starts.

## Skin editor

Open **Skins** in the rail. It has three views:

- **Library**: your skins as small 3D players. Click one to edit it. A PNG you drop into
  the `skins` folder shows up with an **Import** button.
- **Editor**: laid out like Blockbench's Paint mode.
- **Templates**: starting points for new skins. Pecchi ships two plain bases
  (*Base – Classic* and *Base – Slim*); save your own with **File → Save as template…**.

![Skin editor](docs/screenshots/skin-editor.png)

**The editor**

- **Top bar**: **File** (new empty skin or from a template, open a PNG, save, save as, rename,
  save as template, **Export PNG…**, and **Export as Slim/Classic…**, which writes a copy
  with the other arm width and leaves your skin as it is), **Edit** (undo, redo), the arm
  width (**Classic** 4 px or **Slim** 3 px), undo/redo, the skin's name (• means not saved
  yet; it saves itself after a second) and **Export PNG**.
- **Tool bar**: pencil, eraser, fill, colour picker, noise brush, lighter/darker for shading
  by hand, **HSL shift** (a brush that turns hue, saturation and lightness), **Line** and
  **Rectangle** (drag from one end to the other; on the 3D player they stay on one face),
  **Select** (by colour, lasso or block; `Shift` adds, `Ctrl` takes away, and the tools then
  only paint inside it) and **Move** (drags the selected pixels of the layer). Then the
  brush size and the mirrors, which combine: **Mirror** paints the other arm or leg too,
  the next two flip within the face left ↔ right and top ↔ bottom. Fill with `Shift`
  changes that colour everywhere on the layer.
- **Viewport**: the player in 3D on a grid floor, or the flat texture (**3D | 2D**). Scroll
  to zoom smoothly toward the pointer; drag with the right mouse button to pan; drag with
  the middle button (or the left one next to the player) to turn. **Front, Back, Right,
  Left, Top, Bottom** turn the camera straight to a side. The sliders button sets the
  view's **light** (Minecraft-style darker sides, with a strength; off by default so you
  see your colours as they are), the **background** colour and the **floor grid**. In 2D,
  scroll zooms, the right or middle button pans, and the grid button shows pixel lines.
- **Left panel**: the other view (the flat texture, "UV", next to the 3D player), which you
  can paint on too; the **colour** wheel (RGB, HSL, HSV and hex); and the **palette**: the
  skin's own colours (right-click one to remove it or recolour it), recent colours and
  **saved palettes**. Make a saved palette from the skin's colours (type a name, **From
  skin**), add the current colour with **+**, right-click a colour to remove it. Saved
  palettes are shared by all skins.
- **Right panel**: **Layers**, the **Outliner** and **Auto-shade**. The Outliner has an eye
  for the base layer, the overlay (hat, jacket, sleeves, trousers) and each body part, and a
  lock for the base layer and the overlay. Eyes only change the view; the exported skin
  keeps everything. A lock keeps every tool off. The side panels fold and can be made wider
  by dragging their edge.

**Layers** work like in an image editor: add, delete, move up/down, hide, lock, opacity, and
double-click to rename. A layer can be set not to get Auto-shade (eyes, a logo).

**Auto-shade** shades a flat skin in a hand-pixelled style, measured from real shaded skins:
soft steps of about 2 % lightness, a slightly darker edge around each colour area, a lighter
top, the lower part of each limb darker, shadow under belts and overlays, and colour shifts
that stay subtle (darker pixels a little richer, lighter ones a little paler). It never
lightens white to pure white or darkens black to pure black, and it shades busy, detailed
areas less than flat ones, so a skin that is already shaded barely changes.

- Pick a preset: **Soft LOTC** (the default, subtle), **Detailed LOTC** or **Rich Artistic**.
- Tune **Intensity**, **Highlights**, **Shadows** and **Ambient occlusion**; under *Colour
  and texture*: colour variation, hue shift, saturation, contrast, softness and temperature;
  under *Light*: the light direction (or drag the **sun** around the player) and its
  strength.
- Pecchi guesses which areas sit higher (a belt over a shirt, a jacket over the body) and what
  they are made of (skin, hair, leather, fabric); click an area to correct either.
- Hold **Compare** to see the skin before, toggle **Original** to see it with no
  Auto-shade at all, and **Reset** goes back to the preset.
- **Apply** keeps it (one undo step), **Cancel** throws it away. **Show Auto-shade** turns it
  off and on without losing it. Your own lighter/darker strokes are kept separately, so they
  survive every re-shade and recolour. **Bake shading…** paints all shading into the layers
  for good. A dot next to the Auto-shade button means you painted since it was applied.

![Auto-shade](docs/screenshots/skin-autoshade.png)

| Keys | What it does |
|---|---|
| `Ctrl` + `Z` / `Ctrl` + `Y` (or `Ctrl` + `Shift` + `Z`) | Undo / redo |
| `Ctrl` + `S` | Save now |
| `Alt` + click | Pick the colour under the pointer |
| `1` – `6`, `0` | Camera: front, back, right, left, top, bottom; `0` resets angle, zoom and pan |
| `+` / `-` | Zoom in / out |
| `Ctrl` + `A` / `Ctrl` + `I` / `Esc` | Select all / invert the selection / select nothing |
| `Delete` | Clear the selected pixels |

**Where the files live**: each skin is a folder in `<vault>/skins/<name>/` with `skin.png`
(the finished skin, ready for Minecraft), one `layer-<n>.png` per layer, `shade.png` and
`hand.png` (the shading, kept apart from your paint) and `skin.json` (names, settings).
Templates are the same kind of folder in `<vault>/skins/templates/`. Saved palettes are small
JSON files in `<vault>/skins/.palettes/`.

![Skin library](docs/screenshots/skin-library.png)

## Download and updates

Every change merged into `main` is built by GitHub and published on the
[Releases page](https://github.com/CanopiiDev/GUI-INTERFACE/releases) as
`pecchi-windows-x64.exe`. Download it once, put it in a folder of your own
(for example `Documents\Pecchi`) and start it.

After that you never have to download it again. When a newer version is out,
Pecchi shows a message in the bottom-right corner at start-up:

> Pecchi 0.1.58 is available &nbsp; **Update**

Click **Update**: Pecchi downloads the new version, checks it against the
checksum published with the release, saves your work, replaces itself and
restarts. Your vault, themes, profile and the "start with my computer"
setting stay as they are. Click × to be asked again next time.

The first time it starts, Pecchi puts a **Pecchi** shortcut on your desktop and in the
Start menu (with its icon), so you can find it again. Delete them if you don't want them;
they are not made again.

After an update, Pecchi tells you once which version it is now ("Pecchi was updated to …").

The `.exe` is not code-signed, so the first time you run it Windows may show
"Windows protected your PC". Click *More info* → *Run anyway*.

Builds you make yourself with `cargo run` don't look for updates.

## Build and run

You need Rust (stable, 1.85 or newer): <https://rustup.rs>

```bash
cargo run --release
```

The first start asks you to pick a folder for your vault. Pecchi remembers it in your OS config
folder (`app.json`: `%APPDATA%\pecchi` on Windows, `~/.config/pecchi` on Linux,
`~/Library/Application Support/pecchi` on macOS).

On Linux you also need the usual desktop libraries (for example on Debian/Ubuntu:
`libxkbcommon-x11-0 libgl1-mesa-dri`).

Run the tests with:

```bash
cargo test
```

## The vault

Everything Pecchi stores is a readable file. The app's own files sit in a hidden `.pecchi`
folder inside your vault:

```text
<your vault>/
└── .pecchi/
    ├── settings.json        which theme is used for dark and light mode
    ├── profile.json         your name and bio
    ├── avatar.png           your profile picture (any image type)
    └── themes/
        ├── dark/theme.json  the built-in themes (recreated if you delete them)
        ├── light/theme.json
        └── my-theme/
            ├── theme.json   colors, opacity, rounding, font size, spacing
            ├── background.png   optional background image
            └── font.ttf         optional custom font
```

You can edit these files by hand. If a file is broken, Pecchi uses the defaults, shows a notice,
and leaves your file alone so you can fix it.

## Themes

Open **Settings & themes** from the bottom of the sidebar to:

- pick a theme for dark mode and one for light mode (the sun/moon button switches between them);
- edit colors, panel opacity, rounding, font size and spacing (changes save automatically);
- set a background image or a custom font;
- save a theme as a new one, duplicate it, or reset a built-in theme.

**Sharing a theme:** a theme is just its folder. To share one, zip up
`.pecchi/themes/<theme>/` and send it. To install a theme, unzip it into your own
`.pecchi/themes/` folder and click **Reload list** in Settings.

## Measuring speed and memory

Pecchi is written in Rust so that it starts fast and uses little memory. To check this on Windows:

1. Build with `cargo build --release`, then start `target\release\pecchi.exe`.
2. Note how long it takes for the window to appear (cold start).
3. Leave it idle on the Home page, using a theme with no background image.
4. Open Task Manager → **Details**, right-click a column header → **Select columns** →
   tick **Memory (private working set)**, and read the value for `pecchi.exe`.

A background image adds roughly its decoded size (width × height × 4 bytes, and images are
capped at 3840 px on the longest side).

## License

Not chosen yet. The bundled Inter font is under the SIL Open Font License
(`assets/fonts/LICENSE-Inter.txt`).
