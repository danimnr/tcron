#![cfg_attr(all(not(debug_assertions), windows), windows_subsystem = "windows")]

mod anim;
mod app;
mod audio;
mod bg;
mod clock;
mod power;
mod settings;
mod sink;
mod theme;
mod widgets;

use eframe::egui;

fn load_icon() -> Option<egui::IconData> {
    let img = image::load_from_memory(include_bytes!("../assets/icon-256.png")).ok()?.into_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData { rgba: img.into_raw(), width, height })
}

fn main() -> eframe::Result {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Tcron")
        .with_app_id("tcron")
        .with_decorations(false)
        .with_inner_size([1120.0, 720.0])
        .with_min_inner_size([620.0, 460.0]);
    if let Some(icon) = load_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        multisampling: 0,
        depth_buffer: 0,
        ..Default::default()
    };
    eframe::run_native(
        "Tcron",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}
