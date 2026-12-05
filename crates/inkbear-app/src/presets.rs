//! Brush presets on disk: a small text file per preset plus a PNG thumbnail painted with the
//! brush it describes, so a saved preset shows what it does without being loaded first.

use std::fs;
use std::path::{Path, PathBuf};

use editor_core::{
    BlendMode, BrushSettings, BrushTipShape, CanvasDoc, ColorRgba8, StrokeMode, StrokeSession,
    decode_image_bytes_rgba, encode_png_rgba8,
};
use egui::{ColorImage, TextureHandle, TextureOptions};

const THUMB_W: u32 = 96;
const THUMB_H: u32 = 56;
const INK: ColorRgba8 = ColorRgba8::from_rgba(232, 236, 242, 255);

/// The presets a painter starts with, so the saved row has something in it before they have
/// made anything. Only the values that differ from the engine defaults are spelled out.
pub(crate) const STARTERS: [(&str, &str, BrushSettings); 3] = [
    (
        "Calligraphic",
        "Calligraphy",
        BrushSettings {
            diameter: 26.0,
            hardness: 0.9,
            flow: 0.9,
            spacing: 0.05,
            tip_shape: BrushTipShape::WetEdge,
            roundness: 0.25,
            angle_deg: -35.0,
            smoothing: 0.3,
            blend_mode: BlendMode::Multiply,
            ..BrushSettings::DEFAULT_INIT
        },
    ),
    (
        "Chalk",
        "Dry Media",
        BrushSettings {
            diameter: 30.0,
            hardness: 0.55,
            opacity: 0.85,
            flow: 0.7,
            spacing: 0.12,
            tip_shape: BrushTipShape::Chalk,
            roundness: 0.9,
            angle_deg: 20.0,
            scatter: 0.25,
            texture_strength: 0.65,
            smoothing: 0.1,
            ..BrushSettings::DEFAULT_INIT
        },
    ),
    (
        "Wet ink",
        "Wet Media",
        BrushSettings {
            diameter: 16.0,
            hardness: 0.75,
            opacity: 0.95,
            spacing: 0.04,
            smoothing: 0.45,
            ..BrushSettings::DEFAULT_INIT
        },
    ),
];

/// A preset read from disk, with its thumbnail uploaded the first time the panel draws it.
pub struct Preset {
    pub name: String,
    pub category: String,
    pub settings: BrushSettings,
    thumb: Option<ColorImage>,
    texture: Option<TextureHandle>,
}

impl Preset {
    pub fn texture(&mut self, ctx: &egui::Context) -> Option<&TextureHandle> {
        if self.texture.is_none()
            && let Some(thumb) = &self.thumb
        {
            self.texture = Some(ctx.load_texture(
                format!("preset {}", self.name),
                thumb.clone(),
                TextureOptions::LINEAR,
            ));
        }
        self.texture.as_ref()
    }
}

/// `~/.config/inkbear/presets`, following `XDG_CONFIG_HOME` when it is set.
pub fn dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    Some(base.join("inkbear").join("presets"))
}

/// A file-name-safe form of a preset name, so "Ink 2 (dry)" becomes `ink-2-dry`.
pub fn slug(name: &str) -> String {
    let mut out = String::new();
    let mut dashed = false;
    for ch in name.chars().flat_map(char::to_lowercase) {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            dashed = false;
        } else if !dashed && !out.is_empty() {
            out.push('-');
            dashed = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        "brush".to_string()
    } else {
        out
    }
}

fn tip_key(tip: BrushTipShape) -> &'static str {
    match tip {
        BrushTipShape::Round => "round",
        BrushTipShape::Square => "square",
        BrushTipShape::Chalk => "chalk",
        BrushTipShape::Charcoal => "charcoal",
        BrushTipShape::Spatter => "spatter",
        BrushTipShape::WetEdge => "wet_edge",
        BrushTipShape::Bristle => "bristle",
        BrushTipShape::Halftone => "halftone",
    }
}

fn tip_from_key(key: &str) -> Option<BrushTipShape> {
    BrushTipShape::ALL
        .into_iter()
        .find(|tip| tip_key(*tip) == key)
}

// The keys are the engine's own names, so a hand-edited preset reads the way the enum does and
// every blend mode the brush can paint with survives a save and a load.
fn blend_key(mode: BlendMode) -> &'static str {
    match mode {
        BlendMode::Normal => "normal",
        BlendMode::Dissolve => "dissolve",
        BlendMode::Darken => "darken",
        BlendMode::Multiply => "multiply",
        BlendMode::ColorBurn => "color_burn",
        BlendMode::LinearBurn => "linear_burn",
        BlendMode::DarkerColor => "darker_color",
        BlendMode::Lighten => "lighten",
        BlendMode::Screen => "screen",
        BlendMode::ColorDodge => "color_dodge",
        BlendMode::LinearDodge => "linear_dodge",
        BlendMode::LighterColor => "lighter_color",
        BlendMode::Overlay => "overlay",
        BlendMode::SoftLight => "soft_light",
        BlendMode::HardLight => "hard_light",
        BlendMode::VividLight => "vivid_light",
        BlendMode::LinearLight => "linear_light",
        BlendMode::PinLight => "pin_light",
        BlendMode::HardMix => "hard_mix",
        BlendMode::Difference => "difference",
        BlendMode::Exclusion => "exclusion",
        BlendMode::Subtract => "subtract",
        BlendMode::Divide => "divide",
        BlendMode::Hue => "hue",
        BlendMode::Saturation => "saturation",
        BlendMode::Color => "color",
        BlendMode::Luminosity => "luminosity",
    }
}

fn blend_from_key(key: &str) -> Option<BlendMode> {
    BlendMode::ALL
        .into_iter()
        .find(|mode| blend_key(*mode) == key)
}

/// One text file per preset: readable, diffable and hand-editable.
pub fn serialize(name: &str, category: &str, s: BrushSettings) -> String {
    let name = name.replace(['\n', '\r'], " ");
    let category = match category.trim() {
        "" => "Custom",
        category => category,
    }
    .replace(['\n', '\r'], " ");
    format!(
        "# InkBear brush preset\n\
         name = {name}\n\
         category = {category}\n\
         diameter = {}\n\
         hardness = {}\n\
         opacity = {}\n\
         flow = {}\n\
         spacing = {}\n\
         tip = {}\n\
         roundness = {}\n\
         angle = {}\n\
         scatter = {}\n\
         texture = {}\n\
         curl = {}\n\
         hairs = {}\n\
         strand = {}\n\
         taper = {}\n\
         coverage = {}\n\
         hair_dir = {}\n\
         smoothing = {}\n\
         wet = {}\n\
         blend = {}\n",
        s.diameter,
        s.hardness,
        s.opacity,
        s.flow,
        s.spacing,
        tip_key(s.tip_shape),
        s.roundness,
        s.angle_deg,
        s.scatter,
        s.texture_strength,
        s.curl,
        s.hair_count,
        s.strand_length,
        s.taper,
        s.hair_coverage,
        s.hair_angle_deg
            .map_or("follow".to_string(), |a| a.to_string()),
        s.smoothing,
        s.wet_mix,
        blend_key(s.blend_mode),
    )
}

/// Reads a preset back, ignoring comments and unknown keys, and clamping whatever is out of
/// range. A file without a name is not a preset.
pub fn parse(text: &str) -> Option<(String, String, BrushSettings)> {
    let mut settings = BrushSettings::DEFAULT_INIT;
    let mut name: Option<String> = None;
    let mut category: Option<String> = None;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        match key {
            "name" => name = Some(value.to_string()),
            "category" => category = Some(value.to_string()),
            "diameter" => settings.diameter = number(value, settings.diameter),
            "hardness" => settings.hardness = number(value, settings.hardness),
            "opacity" => settings.opacity = number(value, settings.opacity),
            "flow" => settings.flow = number(value, settings.flow),
            "spacing" => settings.spacing = number(value, settings.spacing),
            "roundness" => settings.roundness = number(value, settings.roundness),
            "angle" => settings.angle_deg = number(value, settings.angle_deg),
            "scatter" => settings.scatter = number(value, settings.scatter),
            "texture" => settings.texture_strength = number(value, settings.texture_strength),
            "curl" => settings.curl = number(value, settings.curl),
            "hairs" => {
                if let Ok(count) = value.parse::<u32>() {
                    settings.hair_count = count;
                }
            }
            "strand" => settings.strand_length = number(value, settings.strand_length),
            "taper" => settings.taper = number(value, settings.taper),
            "coverage" => settings.hair_coverage = number(value, settings.hair_coverage),
            "hair_dir" => {
                settings.hair_angle_deg = if value == "follow" {
                    None
                } else {
                    // A direction is a line, not a heading: 190 degrees is 10, and the engine wraps
                    // whatever it is given into the same range.
                    value
                        .parse::<f32>()
                        .ok()
                        .filter(|angle| angle.is_finite())
                        .map(|angle| angle.rem_euclid(180.0))
                };
            }
            "smoothing" => settings.smoothing = number(value, settings.smoothing),
            "wet" => settings.wet_mix = number(value, settings.wet_mix),
            "tip" => {
                if let Some(tip) = tip_from_key(value) {
                    settings.tip_shape = tip;
                }
            }
            "blend" => {
                if let Some(mode) = blend_from_key(value) {
                    settings.blend_mode = mode;
                }
            }
            _ => {}
        }
    }
    let name = name.filter(|n| !n.is_empty())?;
    let category = category
        .filter(|c| !c.is_empty())
        .unwrap_or_else(|| "Custom".to_string());
    Some((name, category, settings.sanitized()))
}

fn number(value: &str, fallback: f32) -> f32 {
    value
        .parse::<f32>()
        .ok()
        .filter(|v| v.is_finite())
        .unwrap_or(fallback)
}

/// Paints one short stroke with `settings` so the preset carries a picture of itself.
pub fn thumbnail(settings: BrushSettings) -> (u32, u32, Vec<u8>) {
    let mut doc = CanvasDoc::new_blank("Thumbnail", THUMB_W, THUMB_H, None);
    // Clamp the size into the thumbnail so a hairline and a wall brush both read as a stroke.
    let settings = BrushSettings {
        diameter: settings.diameter.clamp(3.0, 22.0),
        ..settings
    };
    let bottom = THUMB_H as f32 - 12.0;
    if let Some(mut session) =
        StrokeSession::begin(&mut doc, (10.0, bottom), StrokeMode::Brush(INK), settings)
    {
        session.continue_to(&mut doc, (THUMB_W as f32 * 0.5, 12.0));
        session.continue_to(&mut doc, (THUMB_W as f32 - 10.0, bottom));
        session.finish(&mut doc);
    }
    (doc.width, doc.height, doc.export_flattened_rgba8())
}

pub fn save_to(
    root: &Path,
    name: &str,
    category: &str,
    settings: BrushSettings,
) -> Result<(), String> {
    fs::create_dir_all(root).map_err(|e| format!("could not create {}: {e}", root.display()))?;
    let slug = slug(name);
    let (w, h, rgba) = thumbnail(settings);
    let png = encode_png_rgba8(w, h, &rgba)?;
    let write = |path: PathBuf, bytes: &[u8]| {
        fs::write(&path, bytes).map_err(|e| format!("could not write {}: {e}", path.display()))
    };
    write(root.join(format!("{slug}.png")), &png)?;
    write(
        root.join(format!("{slug}.brush")),
        serialize(name, category, settings).as_bytes(),
    )
}

pub fn load_from(root: &Path) -> Vec<Preset> {
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut presets = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("brush") {
            continue;
        }
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let Some((name, category, settings)) = parse(&text) else {
            continue;
        };
        let thumb = fs::read(path.with_extension("png")).ok().and_then(|bytes| {
            let (w, h, rgba) = decode_image_bytes_rgba(&bytes).ok()?;
            Some(ColorImage::from_rgba_unmultiplied(
                [w as usize, h as usize],
                &rgba,
            ))
        });
        presets.push(Preset {
            name,
            category,
            settings,
            thumb,
            texture: None,
        });
    }
    presets.sort_by_key(|p| (p.category.to_lowercase(), p.name.to_lowercase()));
    presets
}

pub fn load() -> Vec<Preset> {
    dir().map(|root| load_from(&root)).unwrap_or_default()
}

/// Writes the starter presets into `root` the first time it is used. A folder that already
/// exists belongs to the painter, so it is never touched again: deleting a starter keeps it
/// deleted. Returns what was seeded, or `None` when the folder was already there.
pub fn seed_into(root: &Path) -> Option<Vec<Preset>> {
    if root.exists() {
        return None;
    }
    let mut wrote = false;
    for (name, category, settings) in STARTERS {
        wrote |= save_to(root, name, category, settings).is_ok();
    }
    wrote.then(|| load_from(root))
}

/// Seeds the user's preset folder on first run.
pub fn seed() -> Option<Vec<Preset>> {
    let root = dir()?;
    seed_into(&root)
}

pub fn remove(name: &str) -> Result<(), String> {
    let root = dir().ok_or_else(|| "no configuration directory".to_string())?;
    remove_from(&root, name)
}

/// Removes a preset from `root`; a file that is already gone counts as removed.
pub fn remove_from(root: &Path, name: &str) -> Result<(), String> {
    let slug = slug(name);
    for extension in ["brush", "png"] {
        let path = root.join(format!("{slug}.{extension}"));
        match fs::remove_file(&path) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("could not remove {}: {e}", path.display())),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn calligraphic() -> BrushSettings {
        BrushSettings {
            diameter: 41.5,
            hardness: 0.87,
            opacity: 0.63,
            flow: 0.42,
            spacing: 0.08,
            tip_shape: BrushTipShape::WetEdge,
            roundness: 0.28,
            angle_deg: -37.0,
            scatter: 0.4,
            texture_strength: 0.7,
            smoothing: 0.35,
            blend_mode: BlendMode::Multiply,
            wet_mix: 0.0,
            curl: 0.6,
            hair_count: 11,
            strand_length: 1.7,
            taper: 1.3,
            hair_coverage: 0.85,
            hair_angle_deg: Some(35.0),
        }
    }

    #[test]
    fn settings_survive_a_round_trip() {
        let mut settings = calligraphic();
        settings.wet_mix = 0.45;
        let text = serialize("Chisel wet", "Calligraphy", settings);
        let (name, category, parsed) = parse(&text).expect("preset should parse");
        assert_eq!(name, "Chisel wet");
        assert_eq!(category, "Calligraphy");
        assert_eq!(parsed, settings);
    }

    #[test]
    fn every_blend_mode_survives_a_preset_round_trip() {
        for mode in BlendMode::ALL {
            let settings = BrushSettings {
                blend_mode: mode,
                ..calligraphic()
            };
            let text = serialize("Blend", "General", settings);
            let (_, _, parsed) = parse(&text).expect("preset should parse");
            assert_eq!(parsed.blend_mode, mode, "{mode:?} should round-trip");
        }
    }

    #[test]
    fn parsing_ignores_noise_and_clamps_bad_values() {
        let text = "junk line\n# comment\nname = Rough\nhardness = nope\nscatter = 12\n";
        let (name, category, settings) = parse(text).expect("preset should parse");
        assert_eq!(name, "Rough");
        assert_eq!(
            category, "Custom",
            "a file without a category is a custom brush"
        );
        assert_eq!(settings.hardness, BrushSettings::DEFAULT_INIT.hardness);
        assert_eq!(settings.scatter, 1.0);
        assert!(parse("hardness = 0.5\n").is_none(), "no name, no preset");
    }

    #[test]
    fn slugs_stay_file_name_safe() {
        assert_eq!(slug("Ink 2 (dry)"), "ink-2-dry");
        assert_eq!(slug("  Wet Edge!!  "), "wet-edge");
        assert_eq!(slug("***"), "brush");
        assert_eq!(slug("Kraft/Paper"), "kraft-paper");
    }

    #[test]
    fn thumbnails_are_painted_at_the_stated_size() {
        let (w, h, rgba) = thumbnail(calligraphic());
        assert_eq!((w, h), (THUMB_W, THUMB_H));
        assert_eq!(rgba.len(), (w * h * 4) as usize);
        assert!(
            rgba.as_chunks::<4>().0.iter().any(|px| px[3] > 0),
            "the thumbnail stroke should leave ink"
        );
    }

    #[test]
    fn the_first_run_seeds_the_starter_presets_once() {
        let root = std::env::temp_dir().join(format!("inkbear-seed-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);

        let seeded = seed_into(&root).expect("a missing folder should be seeded");
        assert_eq!(seeded.len(), STARTERS.len());
        for (name, category, settings) in STARTERS {
            let found = seeded
                .iter()
                .find(|p| p.name == name)
                .unwrap_or_else(|| panic!("{name} should be seeded"));
            assert_eq!(found.category, category, "{name} should keep its category");
            assert_eq!(found.settings, settings, "{name} should keep its values");
            assert!(found.thumb.is_some(), "{name} should carry its thumbnail");
        }

        // The folder now exists, so a painter who deletes a starter keeps it deleted.
        assert!(seed_into(&root).is_none(), "the seed runs once");
        fs::remove_file(root.join(format!("{}.brush", slug("Chalk")))).expect("remove chalk");
        assert_eq!(load_from(&root).len(), STARTERS.len() - 1);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn saving_writes_a_brush_file_and_its_thumbnail() {
        let root = std::env::temp_dir().join(format!("inkbear-presets-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);

        save_to(&root, "Ink 2 (dry)", "Calligraphy", calligraphic()).expect("preset should save");
        assert!(root.join("ink-2-dry.brush").exists());
        assert!(root.join("ink-2-dry.png").exists());

        let loaded = load_from(&root);
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].name, "Ink 2 (dry)");
        assert_eq!(loaded[0].category, "Calligraphy");
        assert_eq!(loaded[0].settings, calligraphic());
        assert!(loaded[0].thumb.is_some(), "the thumbnail should load back");

        let _ = fs::remove_dir_all(&root);
    }
}
