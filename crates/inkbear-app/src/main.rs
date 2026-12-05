//! InkBear desktop entrypoint.

mod app;
mod canvas;
mod icons;
mod picker;
mod presets;
#[cfg(test)]
mod presets_goldens;
mod select;
mod theme;

/// The window icon is the same traced icon the desktop entry installs, decoded once at startup.
fn app_icon() -> Option<egui::IconData> {
    let (width, height, rgba) =
        editor_core::decode_image_bytes_rgba(include_bytes!("../../../assets/inkbear-icon.png"))
            .ok()?;
    Some(egui::IconData {
        rgba,
        width,
        height,
    })
}

fn main() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1500.0, 950.0])
        .with_min_inner_size([1000.0, 640.0])
        .with_title("InkBear");
    if let Some(icon) = app_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "InkBear",
        options,
        Box::new(|cc| Ok(Box::new(app::InkApp::new(cc)))),
    )
}
