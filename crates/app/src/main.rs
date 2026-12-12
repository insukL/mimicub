#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio_engine;
mod logo;
mod platform;
mod presets;
mod ui;

use eframe::egui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Mimicub — Real-Time Voice Changer")
            .with_inner_size([920.0, 620.0])
            .with_min_inner_size([740.0, 520.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Mimicub",
        options,
        Box::new(|cc| Ok(Box::new(ui::MimicubApp::new(cc)))),
    )
}
