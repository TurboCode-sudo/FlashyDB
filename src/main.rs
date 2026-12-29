#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod db;
mod glass;
mod icons;
mod model;
mod session;
mod sql_utils;
mod style;
mod theme;
mod ui;
mod vault;
mod water_shader;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("FlashyDB")
        .with_decorations(false)
        .with_transparent(!cfg!(target_os = "windows"))
        .with_inner_size([1340.0, 840.0])
        .with_min_inner_size([920.0, 580.0]);

    if let Some(icon) = icons::app_window_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        multisampling: 4,
        ..Default::default()
    };

    eframe::run_native(
        "FlashyDB",
        options,
        Box::new(|cc| Ok(Box::new(app::FlashyApp::new(cc)))),
    )
}
