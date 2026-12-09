//! Pecchi — entry point.
//!
//! Opens the native window and hands control to [`app::PecchiApp`].
//! Everything the user sees is drawn by egui; nothing here is web-based.

// Hide the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod app_config;
mod debounce;
mod notices;
mod pages;
mod profile;
mod settings;
mod shell;
mod theme;
mod vault;
mod workspace;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Pecchi")
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([800.0, 520.0]),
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
