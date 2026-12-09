//! The top-level application: owns the open vault ([`Workspace`]) and draws
//! background, sidebar and the current page every frame.

use crate::app_config::AppConfig;
use crate::debounce::Debouncer;
use crate::notices::{NoticeKind, Notices};
use crate::pages::{Dirty, PageId, home};
use crate::shell::sidebar::{self, SIDEBAR_WIDTH};
use crate::shell::widgets;
use crate::theme::Theme;
use crate::theme::apply;
use crate::theme::background::Background;
use crate::workspace::Workspace;
use eframe::egui;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// How long after the last change settings, theme and profile are saved.
const AUTOSAVE_DELAY: Duration = Duration::from_millis(500);

/// Holds all of Pecchi's runtime state and draws one frame at a time.
pub struct PecchiApp {
    /// OS config folder (`None` if the OS has no home folder).
    config_dir: Option<PathBuf>,
    config: AppConfig,
    /// The open vault; `None` until one is chosen on the first-run screen.
    workspace: Option<Workspace>,
    notices: Notices,
    background: Background,
    /// The theme last applied to egui, to avoid re-applying every frame.
    applied: Option<Theme>,
    /// The custom font path fonts were last installed with.
    font_key: Option<Option<PathBuf>>,
    /// Waits for a pause in editing before saving.
    autosave: Debouncer,
    /// Window size seen last frame, saved to the app config on exit.
    window_size: Option<[f32; 2]>,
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
        let workspace = config
            .last_vault
            .as_ref()
            .filter(|p| p.is_dir())
            .and_then(|p| match Workspace::open(p, &mut notices) {
                Ok(ws) => Some(ws),
                Err(e) => {
                    notices.push(NoticeKind::Error, format!("Couldn't open vault {}: {e}", p.display()));
                    None
                }
            });
        apply::apply(&cc.egui_ctx, &Theme::dark());
        Self {
            config_dir,
            config,
            workspace,
            notices,
            background: Background::default(),
            applied: None,
            font_key: None,
            autosave: Debouncer::new(AUTOSAVE_DELAY),
            window_size: None,
        }
    }

    /// Saves the app config (last vault, window size) to the OS config folder.
    fn save_app_config(&mut self) {
        let Some(dir) = &self.config_dir else { return };
        self.config.last_vault = self.workspace.as_ref().map(|ws| ws.vault.root().to_path_buf());
        if self.window_size.is_some() {
            self.config.window_size = self.window_size;
        }
        if let Err(e) = self.config.save_to(dir) {
            self.notices.push(NoticeKind::Error, format!("Couldn't save app config: {e}"));
        }
    }

    /// Applies the workspace's theme, font and background to egui when they
    /// changed since last frame.
    fn sync_look(&mut self, ctx: &egui::Context) {
        let Some(ws) = &self.workspace else { return };
        let font = ws.font_path();
        if self.font_key.as_ref() != Some(&font) {
            if let Some(problem) = apply::install_fonts(ctx, font.as_deref()) {
                self.notices.push(NoticeKind::Error, problem);
            }
            self.font_key = Some(font);
        }
        if self.applied.as_ref() != Some(&ws.theme) {
            apply::apply(ctx, &ws.theme);
            self.applied = Some(ws.theme.clone());
        }
        if let Some(problem) = self.background.sync(ctx, ws.background_path().as_deref()) {
            self.notices.push(NoticeKind::Error, problem);
        }
    }
}

impl eframe::App for PecchiApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.notices.retain_fresh(Instant::now());
        self.sync_look(&ctx);

        let Some(ws) = &mut self.workspace else {
            // First run: replaced by the vault picker in a later step.
            egui::CentralPanel::default().show(ui, |ui| {
                ui.label("No vault opened yet.");
            });
            return;
        };

        // 1. Background (colour, then image) behind everything.
        let screen = ctx.content_rect();
        self.background.paint(
            &ctx.layer_painter(egui::LayerId::background()),
            screen,
            ws.theme.background.0,
        );

        // 2. Sidebar, slightly more opaque than cards so text stays readable.
        let mut navigate = None;
        let mut changed = Dirty::default();
        let mut actions = Vec::new();
        let sidebar_theme = egui::Frame::new()
            .fill(widgets::tint(ws.theme.panel.0, (ws.theme.panel_opacity + 0.08).min(1.0)))
            .stroke(egui::Stroke::new(1.0, ws.theme.border.0))
            .inner_margin(12.0);
        {
            let (pages, current, mut cx) = ws.parts(&mut self.notices, &mut navigate, &mut changed, &mut actions);
            egui::Panel::left("sidebar")
                .exact_size(SIDEBAR_WIDTH)
                .resizable(false)
                .frame(sidebar_theme)
                .show(ui, |ui| sidebar::show(ui, pages, current, &mut cx));
        }

        // 3. The current page. The panel itself is transparent so the
        //    background shows around the cards.
        let margin = ws.theme.spacing * 3.0;
        {
            let (pages, current, mut cx) = ws.parts(&mut self.notices, &mut navigate, &mut changed, &mut actions);
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE.inner_margin(margin))
                .show(ui, |ui| {
                    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                        if current == PageId::Home {
                            // Home first draws its welcome bar, then every
                            // other page's dashboard card.
                            let (home_page, others) = pages.split_first_mut().expect("Home page");
                            home_page.ui(ui, &mut cx);
                            ui.add_space(cx.theme.spacing * 2.0);
                            home::cards(ui, &mut cx, others);
                        } else if let Some(page) = pages.iter_mut().find(|p| p.id() == current) {
                            page.ui(ui, &mut cx);
                        }
                    });
                });
        }

        // 4. React to what happened this frame.
        let now = Instant::now();
        if let Some(id) = navigate {
            ws.current = id;
        }
        for action in actions {
            ws.apply_action(action, &mut self.notices);
        }
        if changed.any() {
            ws.dirty.merge(changed);
            self.autosave.mark_dirty(now);
        }
        // Switching theme: save edits to the old theme first.
        if ws.settings.active_theme_id() != ws.theme_id {
            ws.save_dirty(&mut self.notices);
            ws.load_active_theme(&mut self.notices);
        }
        if self.autosave.take_due(now) {
            ws.save_dirty(&mut self.notices);
        }
        if let Some(wait) = self.autosave.remaining(now) {
            ctx.request_repaint_after(wait);
        }
        self.window_size = ctx.input(|i| i.viewport().inner_rect).map(|r| [r.width(), r.height()]);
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
