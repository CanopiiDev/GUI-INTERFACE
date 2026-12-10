//! The top-level application: owns the open vault ([`Workspace`]) and draws
//! background, sidebar, the current page and notices every frame.

use crate::app_config::AppConfig;
use crate::autostart::{self, Autostart, OsAutostart};
use crate::debounce::Debouncer;
use crate::notices::{NoticeKind, Notices};
use crate::pages::first_run::{FirstRun, FirstRunChoice};
use crate::pages::{Dirty, Location, PageId, home};
use crate::shell::header;
use crate::shell::layers::{Layer, Layers};
use crate::shell::profile_card::ProfileCard;
use crate::shell::quick_switcher::{self, QuickSwitcher, Target};
use crate::shell::rail::{self, RAIL_WIDTH};
use crate::shell::settings_overlay::{SettingsOverlay, SettingsSection, WindowPrefs};
use crate::shell::sidebar::{self, SIDEBAR_WIDTH};
use crate::shell::title_bar::{self, TITLE_BAR_HEIGHT};
use crate::shell::user_panel::{self, USER_PANEL_HEIGHT};
use crate::shortcut;
use crate::theme::apply;
use crate::theme::background::{Background, load_image};
use crate::theme::{self, Theme};
use crate::update;
use crate::updater::{UpdateEvent, UpdateState, Updater};
use crate::vault::{FileKey, file_key};
use crate::workspace::Workspace;
use eframe::egui::{self, Key, KeyboardShortcut, Modifiers};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// How long after the last change settings, theme and profile are saved.
const AUTOSAVE_DELAY: Duration = Duration::from_millis(500);

/// How long a new toast takes to slide in, in seconds.
const TOAST_SLIDE: f32 = 0.2;

/// Avatars are shown at most ~96 px; 256 keeps them sharp on HiDPI screens.
const AVATAR_MAX_SIDE: u32 = 256;

/// Holds all of Pecchi's runtime state and draws one frame at a time.
pub struct PecchiApp {
    /// OS config folder (`None` if the OS has no home folder).
    config_dir: Option<PathBuf>,
    config: AppConfig,
    /// The open vault; `None` while the first-run screen is shown.
    workspace: Option<Workspace>,
    first_run: FirstRun,
    notices: Notices,
    background: Background,
    /// The avatar picture and the (file, modified time) it was loaded from.
    avatar: Option<egui::TextureHandle>,
    avatar_key: Option<FileKey>,
    /// The theme last applied to egui, to avoid re-applying every frame.
    applied: Option<Theme>,
    /// The custom font file (and its modified time) fonts were last
    /// installed with.
    font_key: Option<Option<FileKey>>,
    /// Waits for a pause in editing before saving.
    autosave: Debouncer,
    /// Window size seen last frame, saved to the app config on exit.
    window_size: Option<[f32; 2]>,
    /// The window-frame setting last sent to the OS, so a change in
    /// Settings takes effect live.
    decorations_applied: Option<bool>,
    /// Minimise on the first frame (started at login with "Start
    /// minimised" on). egui 0.38 has no builder option for this.
    pending_minimize: bool,
    /// Looks for a newer release on GitHub and installs it.
    updater: Updater,
    /// When the update toast appeared (for its slide-in).
    update_shown_at: Option<Instant>,
    /// The mini profile card above the user panel.
    profile_card: ProfileCard,
    /// What is open on top of the main window, in stacking order.
    layers: Layers,
    /// The Ctrl+K quick switcher's state.
    switcher: QuickSwitcher,
    /// The settings overlay's state.
    settings: SettingsOverlay,
    /// The OS start-up list ("Start Pecchi when my computer starts").
    autostart: OsAutostart,
    /// The running exe, registered in the start-up list.
    exe: Option<PathBuf>,
    /// Where the user panel's avatar button was drawn last frame (the
    /// profile card opens above it).
    user_area: egui::Rect,
}

impl PecchiApp {
    /// Creates the app: loads the app config and re-opens the last vault.
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut notices = Notices::default();
        let config_dir = AppConfig::config_dir();
        let config = match &config_dir {
            Some(dir) => {
                let loaded = AppConfig::load_from(dir);
                if let Some(p) = loaded.problem() {
                    notices.push(NoticeKind::Error, format!("Using default app config: {p}"));
                }
                loaded.into_value()
            }
            None => AppConfig::default(),
        };
        let workspace =
            config
                .vault_to_open()
                .and_then(|p| match Workspace::open(p, &mut notices) {
                    Ok(ws) => Some(ws),
                    Err(e) => {
                        notices.push(
                            NoticeKind::Error,
                            format!("Couldn't open vault {}: {e}", p.display()),
                        );
                        None
                    }
                });
        apply::apply(&cc.egui_ctx, &Theme::dark());
        let args: Vec<String> = std::env::args().collect();
        let pending_minimize = AppConfig::launched_at_login(&args) && config.start_minimized;
        let decorations_applied = Some(config.system_title_bar);
        // If Pecchi starts with the computer but the exe moved (e.g. a new
        // download in another folder), point the start-up entry here.
        let mut config = config;
        let exe = autostart::current_exe();
        let mut os_autostart = match &exe {
            Some(path) => OsAutostart::new(path),
            None => OsAutostart::unavailable("Pecchi couldn't find its own program file"),
        };
        if let Some(path) = &exe
            && let Ok(true) =
                autostart::sync_on_start(&mut os_autostart, config.autostart_path.as_deref(), path)
        {
            config.autostart_path = Some(path.clone());
            if let Some(dir) = &config_dir
                && let Err(e) = config.save_to(dir)
            {
                notices.push(NoticeKind::Error, format!("Couldn't save app config: {e}"));
            }
        }
        // GitHub builds: say once that an update worked, and put shortcuts on
        // the Desktop and in the Start menu the first time (Windows only).
        if let Some(running) = update::release_version() {
            let returning = config.last_vault.is_some();
            let mut changed = false;
            if let Some(msg) =
                update::updated_notice(config.last_version.as_deref(), returning, running)
            {
                notices.push(NoticeKind::Info, msg);
            }
            if config.last_version.as_deref() != Some(running) {
                config.last_version = Some(running.to_string());
                changed = true;
            }
            if let Some(path) = &exe
                && shortcut::should_create(&config, true, cfg!(windows))
            {
                // Tried once: a shortcut the user deletes is not made again.
                config.shortcuts_created = true;
                changed = true;
                if let Err(e) = shortcut::create_all(path) {
                    notices.push(
                        NoticeKind::Error,
                        format!("Couldn't create the desktop shortcut: {e}"),
                    );
                }
            }
            if changed
                && let Some(dir) = &config_dir
                && let Err(e) = config.save_to(dir)
            {
                notices.push(NoticeKind::Error, format!("Couldn't save app config: {e}"));
            }
        }
        // Builds made by GitHub look for a newer release in the background;
        // local builds (`cargo run`) don't.
        let mut updater = Updater::default();
        if let Some(current) = update::release_version() {
            let url = update::latest_url();
            let ctx = cc.egui_ctx.clone();
            updater.start_check(
                move || update::check(&url, current),
                move || ctx.request_repaint(),
            );
        }
        // A returning user (their vault went missing) keeps the start-up
        // choice the computer has now; someone new gets the switch on.
        let first_run = FirstRun::new(
            config
                .last_vault
                .as_ref()
                .map(|_| os_autostart.is_enabled().unwrap_or(false)),
        );
        Self {
            config_dir,
            config,
            workspace,
            first_run,
            notices,
            background: Background::default(),
            avatar: None,
            avatar_key: None,
            applied: None,
            font_key: None,
            autosave: Debouncer::new(AUTOSAVE_DELAY),
            decorations_applied,
            pending_minimize,
            updater,
            update_shown_at: None,
            window_size: None,
            profile_card: ProfileCard::default(),
            layers: Layers::default(),
            switcher: QuickSwitcher::default(),
            settings: SettingsOverlay::default(),
            autostart: os_autostart,
            exe,
            user_area: egui::Rect::NOTHING,
        }
    }

    /// The theme to draw with: the vault's, or the built-in dark one on the
    /// first-run screen.
    fn theme(&self) -> Theme {
        self.workspace
            .as_ref()
            .map_or_else(Theme::dark, |ws| ws.theme.clone())
    }

    /// Applies theme, font, background and avatar when they changed.
    fn sync_look(&mut self, ctx: &egui::Context) {
        let theme = self.theme();
        // The modified time is part of the key, so a font file replaced under
        // the same name is picked up too.
        let font = self
            .workspace
            .as_ref()
            .and_then(Workspace::font_path)
            .map(|p| file_key(&p));
        if self.font_key.as_ref() != Some(&font) {
            let path = font.as_ref().map(|(p, _)| p.as_path());
            if let Some(problem) = apply::install_fonts(ctx, path) {
                self.notices.push(NoticeKind::Error, problem);
            }
            self.font_key = Some(font);
        }
        if self.applied.as_ref() != Some(&theme) {
            apply::apply(ctx, &theme);
            self.applied = Some(theme);
        }
        let background = self.workspace.as_ref().and_then(Workspace::background_path);
        if let Some(problem) = self.background.sync(ctx, background.as_deref()) {
            self.notices.push(NoticeKind::Error, problem);
        }
        let avatar = self.workspace.as_ref().and_then(Workspace::avatar_path);
        self.sync_avatar(ctx, avatar.as_deref());
    }

    /// Reloads the avatar texture when the file or its contents changed.
    fn sync_avatar(&mut self, ctx: &egui::Context, path: Option<&Path>) {
        // The modified time catches a new picture saved under the same name.
        let key = path.map(file_key);
        if key == self.avatar_key {
            return;
        }
        self.avatar_key = key;
        self.avatar = path.and_then(|p| match load_image(p, AVATAR_MAX_SIDE) {
            Ok(img) => Some(ctx.load_texture("avatar", img, egui::TextureOptions::LINEAR)),
            Err(e) => {
                self.notices.push(NoticeKind::Error, e);
                None
            }
        });
    }

    /// Opens the vault chosen on the first-run screen, remembers it and,
    /// if asked, adds Pecchi to the computer's start-up list.
    fn finish_first_run(&mut self, choice: FirstRunChoice) {
        let FirstRunChoice {
            folder,
            name,
            start_with_pc,
        } = choice;
        if start_with_pc {
            let result = match &self.exe {
                Some(exe) => autostart::set(&mut self.autostart, &mut self.config, true, exe),
                None => Err("Pecchi couldn't find its own program file".to_string()),
            };
            if let Err(e) = result {
                self.notices.push(
                    NoticeKind::Error,
                    format!("Couldn't make Pecchi start with your computer: {e}"),
                );
            }
        }
        match Workspace::open(&folder, &mut self.notices) {
            Ok(mut ws) => {
                if !name.is_empty() {
                    ws.profile.name = name;
                    ws.dirty.profile = true;
                    ws.save_dirty(&mut self.notices);
                }
                self.workspace = Some(ws);
                self.save_app_config();
            }
            Err(e) => self.first_run.error = Some(format!("Couldn't use this folder: {e}")),
        }
    }

    /// Saves the app config (last vault, window size) to the OS config folder.
    fn save_app_config(&mut self) {
        let Some(dir) = &self.config_dir else { return };
        self.config.last_vault = self
            .workspace
            .as_ref()
            .map(|ws| ws.vault.root().to_path_buf());
        if self.window_size.is_some() {
            self.config.window_size = self.window_size;
        }
        if let Err(e) = self.config.save_to(dir) {
            self.notices
                .push(NoticeKind::Error, format!("Couldn't save app config: {e}"));
        }
    }

    /// Acts on a finished update job: restart into the new version, or say
    /// why the update failed.
    fn handle_update(&mut self, ctx: &egui::Context) {
        match self.updater.poll() {
            Some(UpdateEvent::Installed(exe)) => {
                // Save everything first, so the new version opens it all.
                self.autosave.flush();
                if let Some(ws) = &mut self.workspace {
                    ws.save_dirty(&mut self.notices);
                }
                self.save_app_config();
                match update::restart(&exe) {
                    Ok(()) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                    Err(e) => self.notices.push(NoticeKind::Error, e),
                }
            }
            Some(UpdateEvent::Failed(e)) => self
                .notices
                .push(NoticeKind::Error, format!("Couldn't update Pecchi: {e}")),
            None => {}
        }
    }

    /// Starts downloading and installing the offered update.
    fn start_update(&mut self, ctx: &egui::Context) {
        let ctx = ctx.clone();
        self.updater.start_download(
            |release| {
                let dest = std::env::temp_dir().join(format!(
                    "pecchi-update-{}{}",
                    release.version,
                    std::env::consts::EXE_SUFFIX
                ));
                update::download(&release, &dest)?;
                update::install(&dest)
            },
            move || ctx.request_repaint(),
        );
    }

    /// Draws the update toast (lowest) and the notices above it in the
    /// bottom-right corner, newest notice at the bottom. A new toast slides
    /// in from the right.
    fn show_notices(&mut self, ctx: &egui::Context) {
        let update = self.updater.visible().cloned();
        if update.is_none() {
            self.update_shown_at = None;
        }
        if self.notices.is_empty() && update.is_none() {
            return;
        }
        let theme = self.theme();
        let now = Instant::now();
        let mut bottom = 16.0;
        let mut sliding = false;
        if let Some(state) = update {
            let since = *self.update_shown_at.get_or_insert(now);
            let (text, button) = match &state {
                UpdateState::Downloading(r) => (format!("Downloading Pecchi {}…", r.version), None),
                UpdateState::Available(r) => {
                    (format!("Pecchi {} is available", r.version), Some("Update"))
                }
                _ => (String::new(), None),
            };
            let mut clicks = ToastClicks::default();
            let area = egui::Area::new(egui::Id::unique("update toast"))
                .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-16.0, -bottom))
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    let symbol = egui_phosphor::regular::ARROW_CIRCLE_UP;
                    let busy = matches!(state, UpdateState::Downloading(_));
                    clicks = toast(ui, &theme, theme.accent.0, symbol, &text, button, busy);
                });
            slide_in(ctx, &area.response, since, now, &mut bottom, &mut sliding);
            if clicks.action {
                self.start_update(ctx);
            } else if clicks.closed {
                self.updater.dismiss();
            }
        }

        let mut dismissed = None;
        let notices: Vec<_> = self.notices.iter().cloned().enumerate().collect();
        // Newest first, from the bottom up.
        for (i, notice) in notices.into_iter().rev() {
            let (stripe, symbol) = match notice.kind {
                NoticeKind::Error => (theme.danger_color(), egui_phosphor::regular::WARNING_CIRCLE),
                NoticeKind::Info => (theme.accent.0, egui_phosphor::regular::INFO),
            };
            let area = egui::Area::new(egui::Id::unique(("notice", i)))
                .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-16.0, -bottom))
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    if toast(ui, &theme, stripe, symbol, &notice.text, None, false).closed {
                        dismissed = Some(i);
                    }
                });
            slide_in(
                ctx,
                &area.response,
                notice.created,
                now,
                &mut bottom,
                &mut sliding,
            );
        }
        if let Some(i) = dismissed {
            self.notices.dismiss(i);
        }
        if sliding {
            ctx.request_repaint();
        } else if let Some(wait) = self.notices.next_expiry(now) {
            ctx.request_repaint_after(wait);
        }
    }
}

/// Slides the toast in `area` in from the right over [`TOAST_SLIDE`]
/// seconds after `since` (ease-out), and raises `bottom` above it for the
/// next toast. Sets `sliding` while it still moves.
fn slide_in(
    ctx: &egui::Context,
    area: &egui::Response,
    since: Instant,
    now: Instant,
    bottom: &mut f32,
    sliding: &mut bool,
) {
    *bottom += area.rect.height() + 8.0;
    let t = (now.saturating_duration_since(since).as_secs_f32() / TOAST_SLIDE).clamp(0.0, 1.0);
    let offset = (1.0 - t) * (1.0 - t) * (area.rect.width() + 16.0);
    *sliding |= t < 1.0;
    ctx.set_transform_layer(
        area.layer_id,
        egui::emath::TSTransform::from_translation(egui::vec2(offset, 0.0)),
    );
    ctx.move_to_top(area.layer_id);
}

/// What a toast's buttons did this frame.
#[derive(Default)]
struct ToastClicks {
    /// The × was clicked.
    closed: bool,
    /// The action button (e.g. "Update") was clicked.
    action: bool,
}

/// One toast: a card with a coloured stripe on the left, an icon, the
/// text, an optional accent `button` and a close button. A `busy` toast
/// (e.g. downloading) shows a spinner instead of the close button.
fn toast(
    ui: &mut egui::Ui,
    theme: &Theme,
    stripe: egui::Color32,
    symbol: &str,
    text: &str,
    button: Option<&str>,
    busy: bool,
) -> ToastClicks {
    let mut clicks = ToastClicks::default();
    let inner = egui::Frame::new()
        .fill(theme.sidebar_color())
        .stroke(egui::Stroke::new(1.0, theme.border.0))
        .corner_radius(8)
        .inner_margin(egui::Margin {
            left: 18,
            right: 10,
            top: 12,
            bottom: 12,
        })
        .shadow(egui::Shadow {
            offset: [0, 6],
            blur: 18,
            spread: 0,
            color: egui::Color32::from_black_alpha(90),
        })
        .show(ui, |ui| {
            ui.set_max_width(340.0);
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(symbol)
                        .font(apply::icon_font(18.0))
                        .color(stripe),
                );
                ui.add(egui::Label::new(egui::RichText::new(text).color(theme.text.0)).wrap());
                if let Some(label) = button {
                    let action = ui.add(
                        egui::Button::new(
                            egui::RichText::new(label)
                                .strong()
                                .color(theme.accent_text.0),
                        )
                        .fill(theme.accent.0)
                        .corner_radius(4),
                    );
                    clicks.action = action
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked();
                }
                if busy {
                    ui.add(egui::Spinner::new().size(14.0).color(theme.text_muted.0));
                } else {
                    let close = ui.add(
                        egui::Button::new(
                            egui::RichText::new(egui_phosphor::regular::X)
                                .font(apply::icon_font(14.0))
                                .color(theme.text_muted.0),
                        )
                        .frame(false),
                    );
                    clicks.closed = close.on_hover_text("Dismiss").clicked();
                }
            });
        });
    // The stripe along the left edge, inside the rounded corners.
    let rect = inner.response.rect;
    let bar = egui::Rect::from_min_size(rect.min, egui::vec2(4.0, rect.height()));
    ui.painter().rect_filled(
        bar,
        egui::CornerRadius {
            nw: 8,
            sw: 8,
            ne: 0,
            se: 0,
        },
        stripe,
    );
    clicks
}

/// Opens the settings overlay at `section` (or where it was last), on top
/// of everything, and closes the profile card and the quick switcher, so
/// the next Esc closes the window the user can see.
fn open_settings(
    layers: &mut Layers,
    settings: &mut SettingsOverlay,
    section: Option<SettingsSection>,
    ctx: &egui::Context,
) {
    if layers.is_open(Layer::Settings) {
        if let Some(section) = section {
            settings.section = section;
        }
    } else {
        settings.open_at(section, ctx.input(|i| i.time));
        layers.open(Layer::Settings);
    }
    layers.close(Layer::ProfileCard);
    layers.close(Layer::Switcher);
}

/// Takes the Esc press for the layer on top, if a layer is open. An open
/// egui popup (such as a colour picker) gets Esc first and closes itself.
fn take_escape(ctx: &egui::Context, any_layer: bool) -> bool {
    any_layer
        && !egui::Popup::is_any_open(ctx)
        && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
}

impl eframe::App for PecchiApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.notices.retain_fresh(Instant::now());
        self.handle_update(&ctx);
        // Closing mid-update could leave Pecchi half-replaced: wait for it.
        if self.updater.is_busy() && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.notices.push(
                NoticeKind::Info,
                "Pecchi is updating and will restart in a moment.",
            );
        }
        self.sync_look(&ctx);
        self.window_size = ctx
            .input(|i| i.viewport().inner_rect)
            .map(|r| [r.width(), r.height()]);

        // 1. Background (colour, then image) behind everything.
        let theme = self.theme();
        self.background.paint(
            &ctx.layer_painter(egui::LayerId::background()),
            ctx.content_rect(),
            theme.background.0,
        );

        // Window frame: apply a changed setting live; minimise once if asked.
        if self.decorations_applied != Some(self.config.system_title_bar) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(
                self.config.system_title_bar,
            ));
            self.decorations_applied = Some(self.config.system_title_bar);
        }
        if std::mem::take(&mut self.pending_minimize) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }

        // 2. Pecchi's own title bar (unless the system frame is used).
        let custom_frame = !self.config.system_title_bar;
        if custom_frame {
            let location = match &self.workspace {
                Some(_) if self.layers.is_open(Layer::Settings) => "Settings".to_string(),
                Some(ws) => ws
                    .pages
                    .iter()
                    .find(|p| p.id() == ws.current.page)
                    .map_or_else(String::new, |p| p.title().to_string()),
                None => "Welcome".to_string(),
            };
            egui::Panel::top("title_bar")
                .exact_size(TITLE_BAR_HEIGHT)
                .resizable(false)
                .frame(egui::Frame::new().fill(theme.rail_color()))
                .show(ui, |ui| title_bar::show(ui, &theme, &location));
        }

        let Some(ws) = &mut self.workspace else {
            // No vault yet: the first-run screen.
            let chosen = egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| self.first_run.ui(ui, &theme))
                .inner;
            if let Some(choice) = chosen {
                self.finish_first_run(choice);
            }
            self.show_notices(&ctx);
            if custom_frame {
                title_bar::resize_edges(&ctx);
            }
            return;
        };

        // Keys that work everywhere, even while typing in a text field.
        // Esc closes only the layer on top (the switcher before Settings).
        let (switcher_key, settings_key) = ctx.input_mut(|i| {
            (
                i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::K)),
                i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::Comma)),
            )
        });
        let escape = take_escape(&ctx, self.layers.top().is_some());
        if switcher_key {
            if self.layers.top() == Some(Layer::Switcher) {
                self.layers.close(Layer::Switcher);
            } else {
                self.switcher.reset();
                self.layers.open(Layer::Switcher);
            }
        }
        if settings_key {
            open_settings(&mut self.layers, &mut self.settings, None, &ctx);
        }
        if escape {
            self.layers.close_topmost();
        }

        // 3. The icon rail, then the current page's sidebar column.
        let mut navigate: Option<Location> = None;
        let mut go_page: Option<PageId> = None;
        let mut changed = Dirty::default();
        let mut actions = Vec::new();
        let current = ws.current;
        egui::Panel::left("rail")
            .exact_size(RAIL_WIDTH)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(ws.theme.rail_color()))
            .show(ui, |ui| {
                go_page = rail::show(ui, &ws.theme, &ws.pages, current.page);
            });
        let mut panel_event = user_panel::UserPanelEvent::default();
        if let Some(page) = ws.pages.iter().find(|p| p.id() == current.page)
            && page.sidebar()
        {
            let sidebar_fill =
                apply::with_opacity(ws.theme.sidebar_color(), ws.theme.panel_opacity);
            egui::Panel::left("sidebar")
                .exact_size(SIDEBAR_WIDTH)
                .resizable(false)
                .show_separator_line(false)
                .frame(egui::Frame::new().fill(sidebar_fill))
                .show(ui, |ui| {
                    // The user panel is pinned to the bottom, a shade darker.
                    egui::Panel::bottom("user_panel")
                        .exact_size(USER_PANEL_HEIGHT)
                        .resizable(false)
                        .show_separator_line(false)
                        .frame(egui::Frame::new().fill(theme::mix(
                            ws.theme.sidebar_color(),
                            ws.theme.rail_color(),
                            0.6,
                        )))
                        .show(ui, |ui| {
                            panel_event = user_panel::show(
                                ui,
                                &ws.theme,
                                &ws.profile,
                                self.avatar.as_ref(),
                                ws.settings.mode,
                                &mut self.user_area,
                            );
                        });
                    if let Some(view) = sidebar::show(ui, &ws.theme, page.as_ref(), current.view) {
                        navigate = Some(Location {
                            page: current.page,
                            view,
                        });
                    }
                });
        }
        if panel_event.open_card {
            if self.layers.is_open(Layer::ProfileCard) {
                self.layers.close(Layer::ProfileCard);
            } else {
                self.layers.open(Layer::ProfileCard);
            }
        }
        if panel_event.toggle_mode {
            ws.settings.mode = ws.settings.mode.toggled();
            changed.settings = true;
        }
        if panel_event.open_settings {
            open_settings(&mut self.layers, &mut self.settings, None, &ctx);
        }

        // 4. The current view: header on top, then the content, scrolling.
        let main_fill = apply::with_opacity(ws.theme.main_color(), ws.theme.panel_opacity);
        let mut search_clicked = false;
        let mut config_changed = false;
        {
            let (pages, current, mut cx) = ws.parts(
                &mut self.notices,
                &mut navigate,
                &mut changed,
                &mut actions,
                self.avatar.as_ref(),
            );
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(main_fill))
                .show(ui, |ui| {
                    if let Some(page) = pages.iter().find(|p| p.id() == current.page)
                        && let Some(view) = page.views().get(current.view)
                    {
                        if page.sidebar() {
                            search_clicked =
                                header::show(ui, cx.theme, view.icon, view.title, view.topic);
                        } else {
                            // No sidebar: the views are tabs in the header.
                            let (search, tab) =
                                header::show_tabs(ui, cx.theme, page.views(), current.view);
                            search_clicked = search;
                            if let Some(view) = tab {
                                *cx.navigate = Some(Location {
                                    page: current.page,
                                    view,
                                });
                            }
                        }
                    }
                    // Pages like the skin editor fill the area themselves.
                    let bleed = pages
                        .iter()
                        .find(|p| p.id() == current.page)
                        .is_some_and(|p| p.full_bleed(current.view));
                    if bleed {
                        let right = title_bar::scroll_margin(custom_frame);
                        egui::Frame::new()
                            .inner_margin(egui::Margin {
                                right: right as i8,
                                ..Default::default()
                            })
                            .show(ui, |ui| {
                                if let Some(page) =
                                    pages.iter_mut().find(|p| p.id() == current.page)
                                {
                                    page.ui(ui, &mut cx, current.view);
                                }
                            });
                        return;
                    }
                    // Keep the scroll bar out of the window's resize band.
                    let right = title_bar::scroll_margin(custom_frame);
                    egui::Frame::new()
                        .inner_margin(egui::Margin {
                            right: right as i8,
                            ..Default::default()
                        })
                        .show(ui, |ui| {
                            egui::ScrollArea::vertical()
                                .auto_shrink(false)
                                .show(ui, |ui| {
                                    egui::Frame::new().inner_margin(24.0).show(ui, |ui| {
                                        if current == Location::page(PageId::Home) {
                                            // The Overview shows every other page too.
                                            home::overview(ui, &mut cx, &pages[1..]);
                                        } else if let Some(page) =
                                            pages.iter_mut().find(|p| p.id() == current.page)
                                        {
                                            page.ui(ui, &mut cx, current.view);
                                        }
                                    });
                                });
                        });
                });
        }

        // 5. Things on top: the profile card, then the quick switcher.
        if search_clicked {
            self.switcher.reset();
            self.layers.open(Layer::Switcher);
        }
        if self.layers.is_open(Layer::Settings) {
            let (_, _, mut cx) = ws.parts(
                &mut self.notices,
                &mut navigate,
                &mut changed,
                &mut actions,
                self.avatar.as_ref(),
            );
            let mut window = WindowPrefs {
                config: &mut self.config,
                autostart: &mut self.autostart,
                exe: self.exe.as_deref(),
                changed: &mut config_changed,
            };
            if !self.settings.show(&ctx, &mut cx, &mut window) {
                self.layers.close(Layer::Settings);
            }
        }
        self.profile_card.open = self.layers.is_open(Layer::ProfileCard);
        let edit_profile = self.profile_card.show(
            &ctx,
            &ws.theme,
            &ws.profile,
            self.avatar.as_ref(),
            self.user_area,
        );
        if !self.profile_card.open {
            self.layers.close(Layer::ProfileCard);
        }
        if edit_profile {
            open_settings(
                &mut self.layers,
                &mut self.settings,
                Some(SettingsSection::Profile),
                &ctx,
            );
        }
        if self.layers.is_open(Layer::Switcher) {
            let entries = quick_switcher::entries(&ws.pages);
            let chosen = self.switcher.show(&ctx, &ws.theme, &entries);
            if chosen.is_some() || self.switcher.dismissed {
                self.layers.close(Layer::Switcher);
            }
            match chosen {
                Some(Target::Go(to)) => navigate = Some(to),
                Some(Target::OpenSettings(section)) => {
                    open_settings(&mut self.layers, &mut self.settings, Some(section), &ctx);
                }
                Some(Target::ToggleMode) => {
                    ws.settings.mode = ws.settings.mode.toggled();
                    changed.settings = true;
                }
                None => {}
            }
        }

        // 6. React to what happened this frame.
        let now = Instant::now();
        if let Some(page) = go_page {
            ws.go_page(page);
        }
        if let Some(to) = navigate {
            ws.go(to);
        }
        if ws.end_frame(changed, actions, &mut self.notices) {
            self.autosave.mark_dirty(now);
        }
        if self.autosave.take_due(now) {
            ws.save_dirty(&mut self.notices);
        }
        if let Some(wait) = self.autosave.remaining(now) {
            ctx.request_repaint_after(wait);
        }

        if config_changed {
            self.save_app_config();
        }

        self.show_notices(&ctx);
        // Last, so the resize cursor wins over whatever is under the edge.
        if custom_frame {
            title_bar::resize_edges(&ctx);
        }
    }

    /// Saves anything not yet saved before the window closes.
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.autosave.flush();
        if let Some(ws) = &mut self.workspace {
            ws.save_dirty(&mut self.notices);
        }
        self.save_app_config();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs `f` inside one egui pass in which Esc was pressed.
    fn with_escape_pressed(f: impl FnOnce(&egui::Context)) {
        let ctx = egui::Context::default();
        let mut input = egui::RawInput::default();
        input.events.push(egui::Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        });
        ctx.begin_pass(input);
        f(&ctx);
        // Nothing is drawn here, so the font texture egui made is dropped.
        ctx.end_pass().textures_delta.clear();
    }

    #[test]
    fn escape_is_left_to_an_open_popup() {
        with_escape_pressed(|ctx| {
            egui::Popup::open_id(ctx, egui::Id::unique("colour picker"));
            assert!(!take_escape(ctx, true));
            // The popup still sees the key and closes itself.
            assert!(ctx.input(|i| i.key_pressed(Key::Escape)));
        });
    }

    #[test]
    fn escape_closes_a_layer_when_no_popup_is_open() {
        with_escape_pressed(|ctx| {
            assert!(take_escape(ctx, true));
            assert!(!ctx.input(|i| i.key_pressed(Key::Escape)));
        });
        with_escape_pressed(|ctx| assert!(!take_escape(ctx, false)));
    }

    #[test]
    fn opening_settings_from_the_switcher_closes_it() {
        let ctx = egui::Context::default();
        let mut layers = Layers::default();
        let mut settings = SettingsOverlay::default();
        layers.open(Layer::Switcher);
        open_settings(&mut layers, &mut settings, None, &ctx);
        assert_eq!(layers.top(), Some(Layer::Settings));
        assert!(!layers.is_open(Layer::Switcher));
    }
}
