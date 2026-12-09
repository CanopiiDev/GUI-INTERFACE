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

This is the first piece: the **app shell**.

- the sidebar dashboard with a Home page;
- themes you can edit live, with background images and custom fonts;
- the profile editor;
- the first-run vault picker.

The other pages show "Coming soon" for now.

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
