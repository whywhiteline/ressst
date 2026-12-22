#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod boost;
mod game;
mod launch;
mod skin;
mod shaders;
mod ui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([960.0, 600.0])
            .with_resizable(false)
            .with_decorations(false)
            .with_transparent(true)
            .with_title("Frost Client"),
        ..Default::default()
    };
    eframe::run_native("Frost Client", options, Box::new(|cc| Ok(Box::new(ui::App::new(cc)))))
}
