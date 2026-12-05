//! InkBear desktop entrypoint.

mod app;
mod canvas;
mod icons;
mod picker;
mod presets;
mod select;
mod theme;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1500.0, 950.0])
            .with_min_inner_size([1000.0, 640.0])
            .with_title("InkBear"),
        ..Default::default()
    };
    eframe::run_native(
        "InkBear",
        options,
        Box::new(|cc| Ok(Box::new(app::InkApp::new(cc)))),
    )
}
