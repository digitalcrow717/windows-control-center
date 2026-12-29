// В release-сборке не открываем чёрное окно консоли.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod monitor;
mod sys;
mod ui;
mod util;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1180.0, 760.0])
            .with_min_inner_size([900.0, 560.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Windows Control Center",
        options,
        Box::new(|cc| Ok(Box::new(ui::App::new(cc)))),
    )
}
