# Auto-update Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every merge into `main` publishes a Windows build on GitHub Releases, and Pecchi offers a one-click update when a newer release exists.

**Architecture:** `src/update.rs` holds the pure logic and blocking network calls (version compare, release JSON, download + verify, replace). `src/updater.rs` runs those calls on a background thread and exposes a small state machine the app polls each frame. The app draws an update toast from that state. A GitHub Actions workflow builds, tests and releases.

**Tech Stack:** Rust 2024, egui/eframe 0.38, ureq 3 (json), sha2 0.11, self-replace 1.5, GitHub Actions (`windows-latest`, `gh`).

**Spec:** `docs/superpowers/specs/2026-12-10-auto-update-design.md`

## Global Constraints

- Repo `CanopiiDev/GUI-INTERFACE`; API `https://api.github.com/repos/CanopiiDev/GUI-INTERFACE/releases/latest`; header `User-Agent: Pecchi-updater`.
- Assets: `pecchi-windows-x64.exe`, `pecchi-windows-x64.exe.sha256` (lower-case hex digest, may be followed by whitespace/filename).
- Version env var `PECCHI_VERSION` (`major.minor.run_number`); tag `v<version>`.
- Download cap 200 MB; size must equal the API's `size`; SHA-256 must match.
- No check without `PECCHI_VERSION`; failed checks are silent; idle CPU stays 0.
- UI text in English; code commented; no new SQL/storage.

## Review Focus

1. **No release yet / 404 / rate limit (403)**: the check returns "no update" silently. Test: Task 1 `check_treats_404_as_no_update` and a 403 case.
2. **Truncated or tampered download**: nothing is replaced, an error toast shows. Test: Task 1 `download_rejects_bad_checksum`, `download_rejects_wrong_size`.
3. **Release tagged older or equal** (re-run, manual tag): no toast. Test: Task 1 `newer_release_ignores_same_or_older`.
4. **Release without the Windows asset** (CI half-failed): no toast. Test: Task 1 `newer_release_needs_both_assets`.
5. **UI stays idle while the worker runs**: the worker wakes the UI once via `request_repaint`; no polling repaint loop. Check: Task 2 manual idle-CPU measurement.

---

### Task 1: Update core (`src/update.rs`)

**Files:** Create `src/update.rs`; modify `src/main.rs` (mod), `Cargo.toml` (ureq, sha2, self-replace).

**Interfaces — Produces:**
- `pub fn parse_version(s: &str) -> Option<(u64, u64, u64)>` (accepts a leading `v`)
- `pub fn release_version() -> Option<&'static str>` / `pub fn display_version() -> &'static str`
- `pub const ASSET: &str`, `pub const LATEST_URL: &str`
- `#[derive(Clone, Debug, PartialEq)] pub struct Release { pub version: String, pub exe_url: String, pub exe_size: u64, pub sha_url: String }`
- `pub fn newer_release(json: &str, current: &str) -> Result<Option<Release>, String>`
- `pub fn check(url: &str, current: &str) -> Result<Option<Release>, String>` (404/403 → `Ok(None)`)
- `pub fn download(release: &Release, dest: &Path) -> Result<(), String>`
- `pub fn install_and_restart(new_exe: &Path) -> Result<(), String>`

- [ ] Tests first (all in `update::tests`): `parse_version_accepts_v_prefix_and_rejects_junk`; `newer_release_offers_newer_version`; `newer_release_ignores_same_or_older`; `newer_release_needs_both_assets`; `check_treats_404_as_no_update` (+403) and `check_reads_latest_release` against a local `TcpListener` HTTP stub; `download_verifies_size_and_checksum`; `download_rejects_bad_checksum`; `download_rejects_wrong_size` (dest file absent afterwards).
- [ ] Run `cargo test update::` → FAIL (missing items).
- [ ] Implement. `download` writes to `dest.with_extension("part")`, verifies, then renames. `install_and_restart` = `self_replace::self_replace(new_exe)`, remove `new_exe`, spawn `std::env::current_exe()`.
- [ ] `cargo test` → all pass; clippy `-D warnings` clean.
- [ ] Commit `feat: update core: check GitHub releases, verified download, self-replace`.

### Task 2: Background updater and update toast

**Files:** Create `src/updater.rs`; modify `src/app.rs`, `src/shell/settings_overlay.rs` (About shows `update::display_version()`).

**Interfaces — Consumes:** Task 1. **Produces:**
- `pub enum UpdateState { Idle, Checking, Available(Release), Downloading(Release), Failed(String) }`
- `pub struct Updater` with `start_check(job, wake)`, `start_download(job, wake)`, `poll() -> Option<UpdateEvent>`, `state()`, `dismiss()`, where `job` is a `FnOnce() -> … + Send + 'static` and `wake` a `Fn() + Send + 'static` (the app passes `ctx.request_repaint`).
- `UpdateEvent::{Installed, Failed(String)}` for the app to act on.

- [ ] Tests first: `check_result_becomes_available`, `failed_check_stays_silent` (state back to Idle, no event), `no_update_stays_idle`, `download_failure_reports_error_and_offers_again`, `dismiss_hides_offer`, `worker_wakes_ui_once`.
- [ ] Run → FAIL; implement with `std::sync::mpsc` + `std::thread::spawn`.
- [ ] App: start the check in `PecchiApp::new` when `update::release_version()` is `Some` (debug builds may override the URL with env `PECCHI_UPDATE_URL`); each frame `poll()`; draw an update toast (accent stripe, `ARROW_CIRCLE_UP` icon, "Pecchi X is available", accent **Update** button, ×; while downloading: spinner + "Downloading Pecchi X…", no ×). `Installed` → save, spawn new exe (done in `install_and_restart`), close viewport. `Failed` → error notice "Couldn't update Pecchi: …".
- [ ] Manual check under Xvfb with a local stub server: toast shows, Update replaces and restarts the debug build; idle CPU 0 after the toast appears.
- [ ] `cargo test`, clippy, fmt; commit `feat: update toast with one-click update`.

### Task 3: Release workflow and README

**Files:** Create `.github/workflows/release.yml`; modify `README.md`.

- [ ] Workflow: triggers `push` (branches `main`) and `pull_request`; `permissions: contents: write`; `concurrency` group per ref; job on `windows-latest`: checkout, stable toolchain, cargo cache, set `PECCHI_VERSION` from `Cargo.toml` major.minor + `github.run_number`, `cargo test`, `cargo build --release`, copy to `pecchi-windows-x64.exe`, write `.sha256`, upload artifact; on push only `gh release create v$PECCHI_VERSION … --generate-notes --target $GITHUB_SHA`.
- [ ] Validate YAML parses (`python3 -c 'import yaml…'`).
- [ ] README: "Download and updates" section (Releases page, SmartScreen note, how updates arrive).
- [ ] Commit `ci: build and release Windows exe on every merge to main`; the PR run is the integration test (Windows build + tests green).
