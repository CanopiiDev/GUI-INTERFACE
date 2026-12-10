//! Pecchi — entry point.
//!
//! Opens the native window and hands control to [`app::PecchiApp`].
//! Everything the user sees is drawn by egui; nothing here is web-based.

// Hide the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod app_config;
mod autostart;
mod debounce;
mod notices;
mod os;
mod pages;
mod profile;
mod settings;
mod shell;
mod shortcut;
#[allow(dead_code)] // Auto-shade and Bake are wired in by the Auto-shade panel
mod skin;
mod theme;
mod update;
mod updater;
mod vault;
mod workspace;

fn main() -> eframe::Result {
    let config = app_config::AppConfig::config_dir()
        .map(|dir| app_config::AppConfig::load_from(&dir).into_value())
        .unwrap_or_default();
    // Re-open at the size the window had last time, if known.
    let size = config
        .window_size
        .filter(|[w, h]| *w >= 800.0 && *h >= 520.0)
        .unwrap_or([1280.0, 800.0]);
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Pecchi")
            .with_inner_size(size)
            .with_min_inner_size([800.0, 520.0])
            // Pecchi draws its own title bar unless the user chose the
            // system one (Settings → Window).
            .with_decorations(config.system_title_bar)
            .with_icon(std::sync::Arc::new(shell::logo::icon_data(64))),
        // OpenGL renderer: lower startup time and idle RAM than wgpu on Windows.
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "Pecchi",
        options,
        Box::new(|cc| Ok(Box::new(app::PecchiApp::new(cc)))),
    )
}
