//! The top-level application state and frame loop.

use eframe::egui;

/// Holds all of Pecchi's runtime state and draws one frame at a time.
pub struct PecchiApp {}

impl PecchiApp {
    /// Creates the app. Called once by eframe after the window exists.
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        Self {}
    }
}

impl eframe::App for PecchiApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ui, |_ui| {});
    }
}
