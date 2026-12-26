mod app;
mod cache;
mod download;
mod filename;
mod jobs;
mod preview_cache;
mod settings;
mod shell;
mod showcase;
mod tag_counts;
mod theme;
mod ui;
mod wallhaven;

use app::App;

fn main() -> eframe::Result {
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1440.0, 900.0])
        .with_min_inner_size([1040.0, 720.0])
        .with_title("jarwalls");
    if let Ok(icon) =
        eframe::icon_data::from_png_bytes(include_bytes!("../assets/logo/iler_RETRIEVE_dark.png"))
    {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "jarwalls",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}
