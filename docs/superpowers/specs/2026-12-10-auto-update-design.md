# Auto-update from GitHub Releases: design

## Why

Pecchi will gain features one by one (skin editor, Drive, profiles…). The user
should not have to rebuild or re-download the app each time: every change
merged into `main` should reach their PC by itself.

## What the user asked for

1. **GitHub builds the app.** Every merge into `main` builds a Windows `.exe`
   and publishes it as a new GitHub Release, with a version number that goes up
   by itself.
2. **An in-app notice.** At start-up Pecchi checks GitHub in the background.
   When a newer version exists, a toast shows "Pecchi X is available" with an
   **Update** button. Update downloads the new `.exe`, replaces the running
   program and restarts it. × hides the toast until the next start.

Not wanted now: a "Check for updates" button or an "update automatically"
switch in Settings.

## Goals, non-goals, anti-goals

- Goals: hands-off releases; one click to update; the vault, themes, profile,
  app config and the autostart entry all survive an update.
- Non-goals: Linux/macOS builds, delta updates, release notes in the app, code
  signing.
- Anti-goals: an update check that slows start-up or wakes the UI while idle;
  a failed or partial download that leaves a broken program; nagging when
  offline; installing anything not built by this repository's workflow.

## Approach

Considered:

- **`self_update` crate**: does check + download + replace in one call, but
  pulls in `reqwest`/tokio-sized dependencies and has its own UI assumptions.
- **Small pieces (chosen)**: `ureq` (blocking HTTP, small) on a background
  thread, `sha2` to verify the download against a checksum published with the
  release, and `self_replace` to swap the running `.exe` (Windows cannot
  overwrite a running program directly). Lightest on RAM and binary size,
  matching the project's "speed, low RAM" rule.
- **An external updater/installer** (MSI, Squirrel): a second program to ship
  and maintain; overkill for a personal app.

## Decisions

- **Versions.** `Cargo.toml` keeps `major.minor` (now `0.1`). The workflow sets
  `PECCHI_VERSION=<major>.<minor>.<run number>` at build time, tags the release
  `v<version>`. The app reads it with `option_env!("PECCHI_VERSION")`.
  Builds without it (local `cargo run`) never check for updates and show the
  `Cargo.toml` version in Settings → About.
- **Where.** `https://api.github.com/repos/CanopiiDev/GUI-INTERFACE/releases/latest`.
  The repo is public, so no token. Release assets:
  `pecchi-windows-x64.exe` and `pecchi-windows-x64.exe.sha256` (hex digest).
- **Safety.** The download must match the size GitHub reports and the SHA-256
  in the checksum asset, or nothing is replaced. The download is capped at
  200 MB. Only a version strictly newer than the running one is offered.
- **Failure.** A failed check (offline, rate limit, no release yet) is silent.
  A failed download or replace shows an error toast; the current version keeps
  running.
- **Restart.** After the replace, Pecchi starts the new program (same path, so
  the autostart entry stays valid) and closes itself; unsaved changes are saved
  on exit as usual.
- **CI.** One workflow on `windows-latest`: on pull requests it runs
  `cargo test` and builds (no release); on pushes to `main` it also creates the
  release with `gh release create`.
- **UI text** stays English, like the rest of the app.

## Left to the builder

Exact toast layout (reuse the existing toast look, add an accent button and a
spinner while downloading), module boundaries, and test seams.
