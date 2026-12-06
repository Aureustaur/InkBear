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

use sha2::{Digest, Sha256};
use std::io::Write;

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

/// `--version` prints what this copy is and leaves without opening a window. The launcher can be
/// running either the host build or the container asset a release ships, and their digests are the
/// only way to tell them apart, so this hashes the executable that is running rather than any file
/// beside it: started from `release/inkbear-linux-x86_64`, the line matches its sidecar.
fn print_version() -> std::io::Result<()> {
    let exe = std::env::current_exe()?;
    let bytes = std::fs::read(exe)?;
    let mut out = std::io::stdout().lock();
    writeln!(out, "inkbear {}", env!("CARGO_PKG_VERSION"))?;
    writeln!(out, "sha256 {:x}", Sha256::digest(&bytes))?;
    out.flush()
}

/// True when the arguments ask for the version. The desktop entry passes the file to open, so the
/// flag is looked for anywhere among them.
fn wants_version(args: impl IntoIterator<Item = String>) -> bool {
    args.into_iter()
        .any(|arg| arg == "--version" || arg == "-V")
}

fn main() -> eframe::Result<()> {
    if wants_version(std::env::args().skip(1)) {
        if let Err(err) = print_version() {
            // `inkbear --version | head -1` closes the pipe early; that is not a failure.
            if err.kind() == std::io::ErrorKind::BrokenPipe {
                std::process::exit(0);
            }
            eprintln!("inkbear: {err}");
            std::process::exit(1);
        }
        return Ok(());
    }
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

#[cfg(test)]
mod tests {
    use super::wants_version;
    use sha2::{Digest, Sha256};

    #[test]
    fn the_version_flag_is_found_among_file_arguments() {
        assert!(wants_version(["--version".to_string()]));
        assert!(wants_version(["-V".to_string()]));
        assert!(wants_version([
            "drawing.rpsd".to_string(),
            "--version".to_string()
        ]));
        assert!(!wants_version(["drawing.rpsd".to_string()]));
        assert!(!wants_version(Vec::new()));
    }

    #[test]
    fn the_digest_prints_as_lowercase_hex() {
        let digest = format!("{:x}", Sha256::digest(b"abc"));
        assert_eq!(
            digest,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
