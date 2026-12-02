#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod state;
mod theme;
mod tray;
mod ui_dashboard;
mod ui_login;
mod ui_selector;

use eframe::egui;
use phantom_core::config::APP_NAME;
use phantom_core::winapi::acquire_single_instance;

use crate::state::PhantomApp;
use crate::tray::load_egui_icon;

fn main() -> eframe::Result<()> {
    // Garantiza una única instancia activa; si ya está abierto en bandeja, lo restaura y sale.
    let Some(_instance_guard) = acquire_single_instance() else {
        return Ok(());
    };

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([840.0, 640.0])
        .with_min_inner_size([800.0, 600.0])
        .with_title(APP_NAME);

    if let Some(icon) = load_egui_icon() {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        APP_NAME,
        options,
        Box::new(|cc| Ok(Box::new(PhantomApp::new(cc)))),
    )
}
