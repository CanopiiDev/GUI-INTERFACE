# Pecchi

Pecchi is a personal desktop app, written in Rust with [egui](https://github.com/emilk/egui),
that keeps your own things on your own PC. No cloud, no server, no database: everything lives
as plain files in a folder you choose (your *vault*), the way Obsidian does it.

What it will hold:

- **Drive**: documents, spreadsheets and Obsidian-style linked notes with a graph
- **Characters**: your own wiki of characters, linkable to documents
- **Images**: an image library that picks up Minecraft screenshots (Lunar Client and others)
- **Skins**: a Minecraft skin editor (templates, auto-shading, UV view) and a skin library with a 3D viewer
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
  save as template, export PNG), **Edit** (undo, redo), the arm width (**Classic** 4 px or
  **Slim** 3 px), undo/redo, the skin's name (• means not saved yet; it saves itself after a
  second) and **Export PNG**.
- **Tool bar**: pencil, eraser, fill, colour picker, line, noise brush, and lighter/darker
  for shading by hand; then the brush size and **Mirror** (paints the other arm or leg too).
  Fill with `Shift` changes that colour everywhere on the layer.
- **Viewport**: the player in 3D on a grid floor, or the flat texture (**3D | 2D**). Drag
  with the right or middle mouse button (or with the left one next to the player) to turn,
  scroll to zoom. **Front, Back, Right, Left, Top** turn the camera straight to a side.
- **Left panel**: the other view (the flat texture, "UV", next to the 3D player), which you
  can paint on too, and the **Outliner**: an eye for the base layer, the overlay (hat,
  jacket, sleeves, trousers) and each body part. Hiding only changes the view; the exported
  skin keeps everything.
- **Right panel**: the colour wheel (with RGB, HSL, HSV and hex), the skin's own **palette**
  (right-click a colour to remove it or recolour it), recent colours, **Layers** and
  **Auto-shade**. The side panels fold and can be made wider by dragging their edge.

**Layers** work like in an image editor: add, delete, move up/down, hide, opacity, and
double-click to rename. A layer can be set not to get Auto-shade (eyes, a logo).

**Auto-shade** shades a flat skin for you: light, shadow, a little texture and a slight
colour shift (shadows lean cool, light warm). Open it, drag the **sun** around the player in
the 3D view (or pick *Above*, *Top-left*, *Top-right*, *Front*), and tune *Strength*,
*Texture* and *Colour shift*; you see the result straight away. Pecchi guesses which areas
sit higher (a belt over a shirt, a jacket over the body); click an area and use **Higher** /
**Lower** to correct it. **Apply** keeps it (one undo step), **Cancel** throws it away.
Your own lighter/darker strokes are kept separately, so they survive every re-shade and
recolour. **Bake shading…** paints all shading into the layers for good. A dot next to the
Auto-shade button means you painted since it was applied.

![Auto-shade](docs/screenshots/skin-autoshade.png)

| Keys | What it does |
|---|---|
| `Ctrl` + `Z` / `Ctrl` + `Y` (or `Ctrl` + `Shift` + `Z`) | Undo / redo |
| `Ctrl` + `S` | Save now |
| `Alt` + click | Pick the colour under the pointer |
| `1` – `5`, `0` | Camera: front, back, right, left, top; `0` resets |

**Where the files live**: each skin is a folder in `<vault>/skins/<name>/` with `skin.png`
(the finished skin, ready for Minecraft), one `layer-<n>.png` per layer, `shade.png` and
`hand.png` (the shading, kept apart from your paint) and `skin.json` (names, settings).
Templates are the same kind of folder in `<vault>/skins/templates/`.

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
