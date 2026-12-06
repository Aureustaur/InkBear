//! InkBear — a SAI / Clip Studio Paint / Procreate style painting shell over the ImageBear
//! document engine. All raster work (tiles, strokes, blending, history, RPSD/PSD) is
//! `editor-core`; this crate only owns the painting UI.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Duration;

use editor_core::{
    BUILTIN_BRUSH_PRESETS, BlendMode, BrushSettings, BrushTipShape, CanvasDoc, ColorRgba8,
    EraserMode, FillToolMode, FilterBrushMode, FilterBrushSession, FilterBrushSettings,
    GradientSettings, GradientType, HistoryAction, HistoryEntry, LayerId, MarqueeMode, PixelRect,
    PressureSettings, SelectionOp, StrokeMode, StrokeSession, apply_gradient, apply_paint_bucket,
    load_rpsd_file, save_png_file, save_rpsd_file,
};
use egui::{
    Color32, FontId, Frame, Margin, Modifiers, Pos2, Rect, RichText, ScrollArea, Sense, Shape,
    Stroke, StrokeKind, Ui, Vec2, ViewportCommand, pos2, vec2,
};

use sha2::{Digest, Sha256};

use crate::canvas::{CanvasTextures, View, visible_tiles};
use crate::icons::{self, Icon, IconButton};
use crate::picker::ColorPicker;
use crate::presets::{self, Preset};
use crate::select::{self, Drag};
use crate::theme;
use crate::updates;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tool {
    Brush,
    Eraser,
    Bucket,
    Smudge,
    Gradient,
    Dropper,
    Marquee,
    Lasso,
    Wand,
    Hand,
}

impl Tool {
    const ALL: [Tool; 10] = [
        Tool::Brush,
        Tool::Eraser,
        Tool::Bucket,
        Tool::Smudge,
        Tool::Gradient,
        Tool::Dropper,
        Tool::Marquee,
        Tool::Lasso,
        Tool::Wand,
        Tool::Hand,
    ];

    fn icon(self) -> Icon {
        match self {
            Tool::Brush => Icon::Brush,
            Tool::Eraser => Icon::Eraser,
            Tool::Bucket => Icon::Bucket,
            Tool::Smudge => Icon::Smudge,
            Tool::Gradient => Icon::Gradient,
            Tool::Dropper => Icon::Dropper,
            Tool::Marquee => Icon::Marquee,
            Tool::Lasso => Icon::Lasso,
            Tool::Wand => Icon::Wand,
            Tool::Hand => Icon::Hand,
        }
    }

    /// Tools that work the pixels, so Alt doubles as the eyedropper for them.
    fn paints(self) -> bool {
        matches!(
            self,
            Tool::Brush | Tool::Eraser | Tool::Bucket | Tool::Smudge | Tool::Gradient
        )
    }

    fn name(self) -> &'static str {
        match self {
            Tool::Brush => "Brush",
            Tool::Eraser => "Eraser",
            Tool::Bucket => "Fill",
            Tool::Smudge => "Smudge",
            Tool::Gradient => "Gradient",
            Tool::Dropper => "Colour picker",
            Tool::Marquee => "Marquee",
            Tool::Lasso => "Lasso",
            Tool::Wand => "Magic wand",
            Tool::Hand => "Pan canvas",
        }
    }

    fn key(self) -> egui::Key {
        match self {
            Tool::Brush => egui::Key::B,
            Tool::Eraser => egui::Key::E,
            Tool::Bucket => egui::Key::G,
            Tool::Smudge => egui::Key::S,
            Tool::Gradient => egui::Key::D,
            Tool::Dropper => egui::Key::I,
            Tool::Marquee => egui::Key::M,
            Tool::Lasso => egui::Key::L,
            Tool::Wand => egui::Key::W,
            Tool::Hand => egui::Key::H,
        }
    }

    /// Rail tooltip: the tool and the key that selects it.
    fn hint(self) -> &'static str {
        match self {
            Tool::Brush => "Brush (B)",
            Tool::Eraser => "Eraser (E)",
            Tool::Bucket => "Fill (G)",
            Tool::Smudge => "Smudge (S); drag to pull the paint already on the layer",
            Tool::Gradient => "Gradient (D); drag from the first colour towards the second",
            Tool::Dropper => "Colour picker (I)",
            Tool::Marquee => "Marquee (M); Shift, Alt or Ctrl add, subtract or intersect",
            Tool::Lasso => "Lasso (L); Shift, Alt or Ctrl add, subtract or intersect",
            Tool::Wand => "Magic wand (W); Shift, Alt or Ctrl add, subtract or intersect",
            Tool::Hand => "Pan canvas (H)",
        }
    }
}

const BLEND_MENU: [BlendMode; 14] = [
    BlendMode::Normal,
    BlendMode::Multiply,
    BlendMode::Screen,
    BlendMode::Overlay,
    BlendMode::SoftLight,
    BlendMode::HardLight,
    BlendMode::LinearDodge,
    BlendMode::ColorDodge,
    BlendMode::ColorBurn,
    BlendMode::Darken,
    BlendMode::Lighten,
    BlendMode::Difference,
    BlendMode::Exclusion,
    BlendMode::Luminosity,
];

fn blend_label(mode: BlendMode) -> &'static str {
    match mode {
        BlendMode::Normal => "Normal",
        BlendMode::Dissolve => "Dissolve",
        BlendMode::Darken => "Darken",
        BlendMode::Multiply => "Multiply",
        BlendMode::ColorBurn => "Colour burn",
        BlendMode::LinearBurn => "Linear burn",
        BlendMode::DarkerColor => "Darker colour",
        BlendMode::Lighten => "Lighten",
        BlendMode::Screen => "Screen",
        BlendMode::ColorDodge => "Colour dodge",
        BlendMode::LinearDodge => "Add (linear dodge)",
        BlendMode::LighterColor => "Lighter colour",
        BlendMode::Overlay => "Overlay",
        BlendMode::SoftLight => "Soft light",
        BlendMode::HardLight => "Hard light",
        BlendMode::VividLight => "Vivid light",
        BlendMode::LinearLight => "Linear light",
        BlendMode::PinLight => "Pin light",
        BlendMode::HardMix => "Hard mix",
        BlendMode::Difference => "Difference",
        BlendMode::Exclusion => "Exclusion",
        BlendMode::Subtract => "Subtract",
        BlendMode::Divide => "Divide",
        BlendMode::Hue => "Hue",
        BlendMode::Saturation => "Saturation",
        BlendMode::Color => "Colour",
        BlendMode::Luminosity => "Luminosity",
    }
}

fn small(text: impl Into<String>) -> RichText {
    RichText::new(text.into()).size(10.5).color(theme::TEXT_DIM)
}

fn tip_name(tip: BrushTipShape) -> &'static str {
    match tip {
        BrushTipShape::Round => "Round",
        BrushTipShape::Square => "Square",
        BrushTipShape::Chalk => "Chalk",
        BrushTipShape::Charcoal => "Charcoal",
        BrushTipShape::Spatter => "Spatter",
        BrushTipShape::WetEdge => "Wet edge",
        BrushTipShape::Bristle => "Bristle",
        BrushTipShape::Halftone => "Halftone",
    }
}

/// What the About window says about updates, and which buttons it offers.
#[derive(Clone, Default)]
enum UpdateState {
    #[default]
    Idle,
    Checking,
    Current,
    Available {
        version: updates::Version,
        tag: String,
    },
    Downloading(updates::Version),
    Installed(updates::Version),
    Failed(String),
}

/// What a worker thread sends back, so that drawing a frame never waits on the network.
enum UpdateEvent {
    Checked(Result<String, String>),
    Installed(Result<String, String>),
}

pub struct InkApp {
    doc: CanvasDoc,
    view: View,
    textures: CanvasTextures,

    tool: Tool,
    prev_tool: Tool,
    brush: BrushSettings,
    /// The last hair angle this panel showed, kept while "Fixed direction" is unticked so ticking
    /// it again returns to that angle instead of snapping the grain back to horizontal.
    ///
    /// It is deliberately sticky across preset loads: a preset that follows the stroke leaves it
    /// alone, so the box returns to the angle last in use rather than to zero. It is only a
    /// convenience for the checkbox and never reaches a saved preset, which writes the brush's own
    /// `hair_angle_deg`.
    fur_angle_deg: f32,
    pressure_size: bool,
    pressure_opacity: bool,
    picker: ColorPicker,
    swatches: Vec<Color32>,
    stroke: Option<StrokeSession>,
    smudge: Option<FilterBrushSession>,
    smudge_strength: f32,
    gradient_start: Option<Pos2>,
    gradient_kind: GradientType,
    gradient_reverse: bool,
    pick_radius: i32,
    pressure_curve: f32,
    fill_tolerance: u8,
    presets: Vec<Preset>,
    preset_name: String,
    preset_category: String,
    loaded_preset: Option<String>,

    cursor: Option<Pos2>,
    pressure: f32,
    last_sample: Option<(Pos2, f64)>,
    panning: bool,
    rotating: bool,
    temp_erasing: bool,
    drag: Option<Drag>,

    path: Option<PathBuf>,
    status: String,
    last_title: String,
    need_fit: bool,

    show_new: bool,
    new_w: u32,
    new_h: u32,
    new_name: String,

    show_about: bool,
    /// The digest of the executable this window is running, read once when the About window is
    /// first opened: it is what tells the host build and the container asset apart, and hashing
    /// 30 MB is not something to repeat on every frame.
    about_digest: Option<String>,

    settings: updates::Settings,
    updates: UpdateState,
    updates_rx: Option<Receiver<UpdateEvent>>,
}

/// The pointer and key state the canvas needs for one frame, read once.
struct CanvasInput {
    pointer: Option<Pos2>,
    delta: Vec2,
    primary_down: bool,
    primary_pressed: bool,
    secondary_down: bool,
    secondary_pressed: bool,
    middle_down: bool,
    space: bool,
    rotate_key: bool,
    alt: bool,
    shift: bool,
    ctrl: bool,
    scroll: f32,
    zoom_delta: f32,
    now: f64,
}

impl CanvasInput {
    fn read(ui: &Ui) -> Self {
        ui.input(|i| Self {
            pointer: i.pointer.latest_pos(),
            delta: i.pointer.delta(),
            primary_down: i.pointer.primary_down(),
            primary_pressed: i.pointer.primary_pressed(),
            secondary_down: i.pointer.secondary_down(),
            secondary_pressed: i.pointer.secondary_pressed(),
            middle_down: i.pointer.middle_down(),
            space: i.key_down(egui::Key::Space),
            rotate_key: i.key_down(egui::Key::R),
            alt: i.modifiers.alt,
            shift: i.modifiers.shift,
            ctrl: i.modifiers.command,
            scroll: i.smooth_scroll_delta.y,
            zoom_delta: i.zoom_delta(),
            now: i.time,
        })
    }
}

/// The sha256 of a file on disk, as lowercase hex: the running binary for the About window, and a
/// downloaded update for the digest check before it is installed.
pub fn sha256_file(path: &Path) -> std::io::Result<String> {
    let bytes = std::fs::read(path)?;
    Ok(format!("{:x}", Sha256::digest(&bytes)))
}

/// The sha256 of the executable that is running, which is how a copy found on `PATH` is matched to
/// the build it came from: started from `release/inkbear-linux-x86_64` the digest is the one in
/// that file's `.sha256` sidecar. `--version` prints the same value.
pub fn binary_sha256() -> std::io::Result<String> {
    sha256_file(&std::env::current_exe()?)
}

impl InkApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::apply(&cc.egui_ctx);
        let mut app = Self::untitled();
        // The first run writes the starter presets; after that the folder is used as it stands.
        if let Some(seeded) = presets::seed() {
            app.presets = seeded;
        }
        // The one automatic request: only when the painter turned it on, and only once a day, so
        // starting the app repeatedly is not the same as asking repeatedly.
        if app.settings.check_updates && updates::is_due(app.settings.last_check, updates::now()) {
            app.start_check(&cc.egui_ctx);
        }
        app
    }

    /// The blank app on a fresh document; `new` only adds the theme and the eframe context.
    fn untitled() -> Self {
        let mut doc = new_document("Untitled", 1800, 1200);
        doc.history.mark_saved();
        Self {
            doc,
            view: View::default(),
            textures: CanvasTextures::new(),
            tool: Tool::Brush,
            prev_tool: Tool::Brush,
            brush: BUILTIN_BRUSH_PRESETS[1].settings,
            fur_angle_deg: BUILTIN_BRUSH_PRESETS[1]
                .settings
                .hair_angle_deg
                .unwrap_or(0.0),
            pressure_size: true,
            pressure_opacity: false,
            picker: ColorPicker::default(),
            swatches: default_swatches(),
            stroke: None,
            smudge: None,
            smudge_strength: 0.6,
            gradient_start: None,
            gradient_kind: GradientType::Linear,
            gradient_reverse: false,
            pick_radius: 0,
            pressure_curve: 1.0,
            fill_tolerance: 32,
            presets: presets::load(),
            preset_name: "My brush".to_string(),
            preset_category: "Custom".to_string(),
            loaded_preset: None,
            cursor: None,
            pressure: 0.75,
            last_sample: None,
            panning: false,
            rotating: false,
            temp_erasing: false,
            drag: None,
            path: None,
            status: "Ready — paint with the left mouse button".to_string(),
            last_title: String::new(),
            need_fit: true,
            show_new: false,
            new_w: 1800,
            new_h: 1200,
            new_name: "Untitled".to_string(),
            show_about: false,
            about_digest: None,
            settings: updates::load_settings(),
            updates: UpdateState::default(),
            updates_rx: None,
        }
    }

    fn pressure_settings(&self) -> PressureSettings {
        PressureSettings {
            size: self.pressure_size,
            opacity: self.pressure_opacity,
        }
    }

    fn pen_color(&self) -> ColorRgba8 {
        let [r, g, b] = self.picker.rgb();
        ColorRgba8::from_rgba(r, g, b, 255)
    }

    fn sample_pressure(&mut self, pos: Pos2, now: f64) -> f32 {
        let dt = (now - self.last_sample.map(|s| s.1).unwrap_or(now)).max(0.001) as f32;
        let speed = match self.last_sample {
            Some((p, _)) => (pos - p).length() / dt,
            None => 0.0,
        };
        self.last_sample = Some((pos, now));
        let v = (speed / 2600.0).clamp(0.0, 1.0);
        let target = 1.0 - v * 0.8;
        self.pressure = (self.pressure * 0.55 + target * 0.45).clamp(0.08, 1.0);
        self.shaped_pressure()
    }

    /// The stored pressure after the response curve: what the engine is actually given.
    fn shaped_pressure(&self) -> f32 {
        self.pressure.clamp(0.01, 1.0).powf(self.pressure_curve)
    }

    // ------------------------------------------------------------------ tools

    fn begin_stroke(&mut self, pos: Pos2) {
        let color = self.pen_color();
        self.doc.foreground = color;
        let mode = if self.doc.quick_mask_active {
            // Quick mask paints the selection itself, so the brush and eraser edit the mask.
            StrokeMode::QuickMask {
                erase: self.tool == Tool::Eraser,
            }
        } else if self.tool == Tool::Eraser {
            StrokeMode::Eraser(EraserMode::Brush)
        } else {
            StrokeMode::Brush(color)
        };
        self.pressure = 0.75;
        self.last_sample = None;
        let pressure_settings = self.pressure_settings();
        let pressure = self.shaped_pressure();
        self.stroke = StrokeSession::begin_with_pressure(
            &mut self.doc,
            (pos.x, pos.y),
            mode,
            self.brush,
            pressure,
            pressure_settings,
        );
        if self.stroke.is_none() {
            self.status = "Paint needs an unlocked raster layer".to_string();
        }
    }

    fn begin_smudge(&mut self, pos: Pos2) {
        // The smudge borrows the brush's shape and takes its own strength, as SAI's blending
        // tool does: one tip, one size, smeared paint.
        let settings = FilterBrushSettings {
            mode: FilterBrushMode::Smudge,
            diameter: self.brush.diameter,
            hardness: self.brush.hardness,
            strength: self.smudge_strength,
            spacing: self.brush.spacing,
        };
        self.smudge = FilterBrushSession::begin(&mut self.doc, (pos.x, pos.y), settings);
        if self.smudge.is_none() {
            self.status = "Smudge needs an unlocked raster layer".to_string();
        }
    }

    /// Feeds one pointer sample to the live smudge; false when there is nothing to pull.
    fn advance_smudge(&mut self, pos: Pos2) -> bool {
        let Some(session) = self.smudge.as_mut() else {
            return false;
        };
        session.continue_to(&mut self.doc, (pos.x, pos.y));
        true
    }

    /// Settles the smudge into one history step when the button comes up.
    fn finish_smudge(&mut self) {
        if let Some(session) = self.smudge.take() {
            session.finish(&mut self.doc);
        }
    }

    fn save_preset(&mut self) {
        match presets::dir() {
            Some(root) => self.save_preset_into(&root),
            None => self.status = "No configuration directory for presets".to_string(),
        }
    }

    /// Writes the current brush under the name field. A rename replaces the preset it was
    /// loaded from, so saving over a preset never leaves the old file lying beside it.
    fn save_preset_into(&mut self, root: &Path) {
        let name = self.preset_name.trim().to_string();
        let name = if name.is_empty() {
            "Untitled brush".to_string()
        } else {
            name
        };
        match presets::save_to(root, &name, &self.preset_category, self.brush) {
            Ok(()) => {
                let stale = self.loaded_preset.clone().filter(|old| *old != name);
                let cleanup = stale
                    .as_ref()
                    .map(|old| presets::remove_from(root, old))
                    .transpose();
                self.presets = presets::load_from(root);
                self.preset_name = name.clone();
                self.loaded_preset = Some(name.clone());
                self.status = match cleanup {
                    Ok(_) => format!("Saved brush preset {name}"),
                    Err(e) => format!("Saved {name}, but the old file stayed: {e}"),
                };
            }
            Err(e) => self.status = format!("Preset not saved: {e}"),
        }
    }

    /// A stroke that erases while the second mouse button, or a pen's barrel button, is held.
    fn begin_temporary_erase(&mut self, pos: Pos2) {
        if let Some(session) = self.stroke.take() {
            session.finish(&mut self.doc);
        }
        self.pressure = 0.75;
        self.last_sample = None;
        let pressure_settings = self.pressure_settings();
        let pressure = self.shaped_pressure();
        self.stroke = StrokeSession::begin_with_pressure(
            &mut self.doc,
            (pos.x, pos.y),
            StrokeMode::Eraser(EraserMode::Brush),
            self.brush,
            pressure,
            pressure_settings,
        );
        self.temp_erasing = self.stroke.is_some();
        if !self.temp_erasing {
            self.status = "Erase needs an unlocked raster layer".to_string();
        }
    }

    fn magic_wand(&mut self, pos: Pos2, op: SelectionOp) {
        self.doc.apply_magic_wand(
            pos.x.floor() as i32,
            pos.y.floor() as i32,
            self.fill_tolerance,
            true,
            op,
        );
        self.status = "Magic wand".to_string();
    }

    fn finish_selection(&mut self, drag: Drag) {
        match drag {
            Drag::Marquee { start, current, op } => {
                let rect = select::marquee_rect(start, current);
                if rect.is_empty() {
                    if matches!(op, SelectionOp::Replace) {
                        self.doc.deselect();
                    }
                    return;
                }
                self.doc.apply_marquee(MarqueeMode::Rectangular, rect, op);
                self.status = "Marquee selection".to_string();
            }
            Drag::Lasso { points, op } => {
                if points.len() < 3 {
                    return;
                }
                self.doc.apply_lasso_polygon(&points, op);
                self.status = "Lasso selection".to_string();
            }
        }
    }

    fn invert_selection(&mut self) {
        if self.doc.selection.is_empty() {
            self.doc.select_all();
            return;
        }
        let before = self.doc.selection.clone();
        self.doc.selection.invert(self.doc.width, self.doc.height);
        self.doc.history.push(HistoryEntry {
            label: "Invert Selection".to_string(),
            action: HistoryAction::SelectionChange {
                before,
                after: self.doc.selection.clone(),
            },
            dirty_rect: PixelRect::EMPTY,
        });
        self.status = "Inverted selection".to_string();
    }

    fn toggle_quick_mask(&mut self) {
        if !self.doc.quick_mask_active && self.doc.selection.is_empty() {
            // Starting from nothing, everything is selected, so the brush adds the mask.
            self.doc.select_all();
        }
        let active = self.doc.toggle_quick_mask();
        self.status = if active {
            "Quick mask: brush paints the mask, eraser takes it away".to_string()
        } else {
            "Quick mask off".to_string()
        };
    }

    fn bucket_fill(&mut self, pos: Pos2) {
        let color = self.pen_color();
        self.doc.foreground = color;
        let settings = GradientSettings {
            mode: FillToolMode::PaintBucket,
            bucket_tolerance: self.fill_tolerance,
            bucket_contiguous: true,
            opacity: 1.0,
            ..Default::default()
        };
        if apply_paint_bucket(
            &mut self.doc,
            pos.x.floor() as i32,
            pos.y.floor() as i32,
            settings,
        ) {
            self.status = "Filled".to_string();
        }
    }

    /// Paints a gradient from `start` to `end` with the current picker and background colours.
    fn apply_gradient_drag(&mut self, start: Pos2, end: Pos2) {
        let settings = GradientSettings {
            mode: FillToolMode::Gradient,
            gradient_type: self.gradient_kind,
            reverse: self.gradient_reverse,
            ..Default::default()
        };
        self.doc.foreground = self.pen_color();
        if apply_gradient(&mut self.doc, (start.x, start.y), (end.x, end.y), settings) {
            self.status = format!("{} gradient", self.gradient_kind.label());
        } else {
            self.status = "Gradient needs an unlocked raster layer and a longer drag".to_string();
        }
    }

    /// Foreground and background trade places, as X does in SAI.
    fn swap_colours(&mut self) {
        let fg = self.picker.color();
        let bg = self.doc.background;
        self.picker.set_color(Color32::from_rgb(bg.r, bg.g, bg.b));
        self.doc.background = ColorRgba8::from_rgba(fg.r(), fg.g(), fg.b(), 255);
    }

    /// Samples the merged image under `pos`. Returns whether the picker changed.
    fn sample_colour(&mut self, pos: Pos2) -> bool {
        let Some(sample) = self.doc.sample_composite_color(
            pos.x.floor() as i32,
            pos.y.floor() as i32,
            self.pick_radius,
        ) else {
            return false;
        };
        if sample.a == 0 {
            return false;
        }
        self.picker
            .set_color(Color32::from_rgb(sample.r, sample.g, sample.b));
        true
    }

    fn pick_color(&mut self, pos: Pos2) {
        if self.sample_colour(pos) {
            self.tool = self.prev_tool;
        }
    }

    fn undo(&mut self) {
        if let Some(session) = self.stroke.take() {
            session.finish(&mut self.doc);
        }
        if self.doc.undo() {
            self.doc.dirty.mark_full();
            self.status = "Undo".to_string();
        } else {
            self.status = "Nothing to undo".to_string();
        }
    }

    fn redo(&mut self) {
        if self.doc.redo() {
            self.doc.dirty.mark_full();
            self.status = "Redo".to_string();
        } else {
            self.status = "Nothing to redo".to_string();
        }
    }

    // ------------------------------------------------------------------ canvas

    fn canvas(&mut self, ui: &mut Ui) {
        let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let canvas_size = vec2(self.doc.width as f32, self.doc.height as f32);
        if self.need_fit {
            self.view.fit(rect, canvas_size);
            self.need_fit = false;
        }

        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, theme::CANVAS_BG);

        let input = CanvasInput::read(ui);
        let hovered = response.hovered();
        let canvas_pos = input
            .pointer
            .map(|p| self.view.screen_to_canvas(rect, canvas_size, p));
        self.cursor = match input.pointer {
            Some(p) if rect.contains(p) => canvas_pos,
            _ if self.stroke.is_some() => self.cursor,
            _ => None,
        };

        if hovered && input.pointer.is_some() {
            let factor = if (input.zoom_delta - 1.0).abs() > 0.001 {
                input.zoom_delta
            } else if input.scroll.abs() > 0.1 {
                (input.scroll * 0.0022).exp()
            } else {
                1.0
            };
            if (factor - 1.0).abs() > 1e-4
                && let Some(p) = input.pointer
            {
                self.view.zoom_at(rect, canvas_size, p, factor);
            }
        }

        // Space or the middle button pans; R held down turns the paper under the pointer.
        if (input.middle_down || (input.space && input.primary_down)) && (hovered || self.panning) {
            self.panning = true;
        }
        if !input.primary_down && !input.middle_down {
            self.panning = false;
            self.rotating = false;
        }
        if input.primary_pressed && hovered && input.rotate_key && !self.panning {
            self.rotating = true;
        }
        if self.panning {
            self.view.pan += input.delta;
        }
        if self.rotating
            && let Some(p) = input.pointer
        {
            self.view.turn(rect, p - input.delta, p);
        }

        let press_on_canvas = input.primary_pressed
            && hovered
            && !input.space
            && !input.rotate_key
            && !self.panning
            && !self.rotating;
        let op = select::op_for(input.shift, input.alt, input.ctrl);
        if press_on_canvas && let Some(cp) = canvas_pos {
            if input.alt && self.tool.paints() {
                // Alt is a one-click eyedropper that leaves the current tool alone.
                self.sample_colour(cp);
            } else {
                match self.tool {
                    Tool::Brush | Tool::Eraser => self.begin_stroke(cp),
                    Tool::Bucket => self.bucket_fill(cp),
                    Tool::Smudge => self.begin_smudge(cp),
                    Tool::Gradient => self.gradient_start = Some(cp),
                    Tool::Dropper => self.pick_color(cp),
                    Tool::Marquee => self.drag = Some(Drag::marquee(cp, op)),
                    Tool::Lasso => self.drag = Some(Drag::lasso(cp, op)),
                    Tool::Wand => self.magic_wand(cp, op),
                    Tool::Hand => self.panning = true,
                }
            }
        }

        // A selection gesture follows the pointer and settles on release.
        if input.primary_down
            && let (Some(drag), Some(cp)) = (self.drag.as_mut(), canvas_pos)
        {
            drag.extend(cp);
        }
        if !input.primary_down
            && let Some(drag) = self.drag.take()
        {
            self.finish_selection(drag);
        }

        // A gradient settles when the drag ends, like the selection gestures.
        if !input.primary_down
            && let Some(start) = self.gradient_start.take()
        {
            match canvas_pos {
                Some(cp) => self.apply_gradient_drag(start, cp),
                None => self.status = "Gradient cancelled".to_string(),
            }
        }

        // The second button, or a pen's barrel button, erases for as long as it is held.
        if input.secondary_pressed
            && hovered
            && !input.space
            && !self.panning
            && !self.rotating
            && let Some(cp) = canvas_pos
        {
            self.begin_temporary_erase(cp);
        }

        let mut repaint = false;
        let pressure = canvas_pos.map(|cp| self.sample_pressure(cp, input.now));
        let painting = if self.temp_erasing {
            input.secondary_down
        } else {
            input.primary_down
        };
        if painting
            && !self.panning
            && let (Some(session), Some(cp), Some(p)) = (self.stroke.as_mut(), canvas_pos, pressure)
        {
            session.set_pressure(p);
            session.continue_to(&mut self.doc, (cp.x, cp.y));
            repaint = true;
        }
        if !painting && let Some(session) = self.stroke.take() {
            session.finish(&mut self.doc);
            self.temp_erasing = false;
        }

        if painting
            && !self.panning
            && let Some(cp) = canvas_pos
            && self.advance_smudge(cp)
        {
            repaint = true;
        }
        if !painting {
            self.finish_smudge();
        }

        // Composite and upload only the tiles in view.
        let visible = visible_tiles(&self.view, rect, self.doc.width, self.doc.height);
        self.textures.sync(ui.ctx(), &mut self.doc, &visible);

        let corners = select::canvas_corners(&self.view, rect, canvas_size);
        if let Some(texture) = self.textures.handle() {
            select::draw_textured_quad(&painter, texture.id(), corners);
            painter.add(Shape::closed_line(
                corners.to_vec(),
                Stroke::new(1.0, Color32::from_rgb(0x3A, 0x3E, 0x47)),
            ));
        }

        // Quick mask shows a rubylith over the unselected pixels instead of the marching ants.
        if self.doc.quick_mask_active {
            self.textures.sync_quick_mask(ui.ctx(), &self.doc);
            if let Some(veil) = self.textures.veil() {
                select::draw_textured_quad(&painter, veil.id(), corners);
            }
        } else if !self.doc.selection.is_empty() {
            let phase = (input.now * 24.0).rem_euclid(10.0) as f32;
            select::draw_ants(&painter, &self.view, rect, canvas_size, &self.doc, phase);
            ui.ctx().request_repaint_after(Duration::from_millis(50));
        }

        if let Some(drag) = &self.drag {
            select::draw_drag(&painter, &self.view, rect, canvas_size, drag);
        }

        // The gradient drag shows where it starts and which way it runs.
        if let (Some(start), Some(cp)) = (self.gradient_start, self.cursor) {
            let a = self.view.canvas_to_screen(rect, canvas_size, start);
            let b = self.view.canvas_to_screen(rect, canvas_size, cp);
            painter.line_segment([a, b], Stroke::new(1.0, Color32::from_white_alpha(210)));
            painter.circle_filled(a, 3.0, Color32::WHITE);
            painter.circle_stroke(b, 4.0, Stroke::new(1.0, Color32::WHITE));
        }

        // The ring is the real nib: roundness and angle included, so a chisel can be aimed.
        if let Some(cp) = self.cursor
            && matches!(self.tool, Tool::Brush | Tool::Eraser | Tool::Smudge)
        {
            let radius = (self.brush.diameter * 0.5).max(0.5);
            let (sin_a, cos_a) = self.brush.angle_deg.to_radians().sin_cos();
            let pad = 2.0 / self.view.zoom.max(0.01);
            let mut outer = Vec::with_capacity(49);
            let mut inner = Vec::with_capacity(49);
            for i in 0..=48 {
                let t = std::f32::consts::TAU * i as f32 / 48.0;
                let (ux, uy) = (t.cos(), t.sin() * self.brush.roundness);
                let (dx, dy) = (ux * cos_a - uy * sin_a, ux * sin_a + uy * cos_a);
                let ring = |r: f32| {
                    self.view.canvas_to_screen(
                        rect,
                        canvas_size,
                        Pos2::new(cp.x + dx * r, cp.y + dy * r),
                    )
                };
                outer.push(ring(radius));
                inner.push(ring(radius + pad));
            }
            painter.add(Shape::closed_line(
                outer,
                Stroke::new(1.0, Color32::from_black_alpha(150)),
            ));
            painter.add(Shape::closed_line(
                inner,
                Stroke::new(1.0, Color32::from_white_alpha(150)),
            ));
            let c = self.view.canvas_to_screen(rect, canvas_size, cp);
            painter.circle_filled(c, 1.4, Color32::from_white_alpha(190));
        }

        if repaint {
            ui.ctx().request_repaint();
        }
    }

    // ------------------------------------------------------------------ panels

    fn top_bar(&mut self, ui: &mut Ui) {
        egui::Panel::top("inkbear_top")
            .exact_size(36.0)
            .frame(
                Frame::new()
                    .fill(theme::PANEL)
                    .inner_margin(Margin::symmetric(10, 6)),
            )
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(
                        RichText::new("InkBear")
                            .size(15.0)
                            .strong()
                            .color(theme::ACCENT),
                    );
                    ui.add_space(10.0);
                    egui::MenuBar::new().ui(ui, |ui| {
                        ui.menu_button("File", |ui| {
                            if menu_action(ui, "New canvas", "Ctrl+N") {
                                self.show_new = true;
                            }
                            if menu_action(ui, "Open…", "Ctrl+O") {
                                self.open_project();
                            }
                            ui.separator();
                            if menu_action(ui, "Save", "Ctrl+S") {
                                self.save_project(false);
                            }
                            if menu_action(ui, "Save as…", "Ctrl+Shift+S") {
                                self.save_project(true);
                            }
                            ui.separator();
                            if menu_action(ui, "Export PNG…", "Ctrl+E") {
                                self.export_png();
                            }
                            ui.separator();
                            if menu_action(ui, "Quit", "") {
                                ui.ctx().send_viewport_cmd(ViewportCommand::Close);
                            }
                        });
                        ui.menu_button("Edit", |ui| {
                            let can_undo = self.doc.history.can_undo();
                            let can_redo = self.doc.history.can_redo();
                            if menu_action_enabled(ui, can_undo, "Undo", "Ctrl+Z") {
                                self.undo();
                            }
                            if menu_action_enabled(ui, can_redo, "Redo", "Ctrl+Y") {
                                self.redo();
                            }
                        });
                        ui.menu_button("Select", |ui| {
                            if menu_action(ui, "All", "Ctrl+A") {
                                self.doc.select_all();
                            }
                            if menu_action(ui, "Deselect", "Ctrl+D") {
                                self.doc.deselect();
                            }
                            if menu_action(ui, "Invert", "Ctrl+Shift+I") {
                                self.invert_selection();
                            }
                            ui.separator();
                            if menu_action(ui, "Quick mask", "Q") {
                                self.toggle_quick_mask();
                            }
                        });
                        ui.menu_button("View", |ui| {
                            if menu_action(ui, "Fit to window", "F") {
                                self.need_fit = true;
                            }
                            if menu_action(ui, "Actual size", "1") {
                                self.view.zoom = 1.0;
                                self.view.pan = Vec2::ZERO;
                            }
                            if menu_action(ui, "Reset rotation", "") {
                                self.view.rotate = 0.0;
                            }
                            if menu_action(ui, "Flip view", "Shift+M") {
                                self.view.flip = !self.view.flip;
                            }
                        });
                        ui.menu_button("Layer", |ui| {
                            if menu_action(ui, "New layer", "") {
                                self.add_layer();
                            }
                            if menu_action(ui, "Duplicate layer", "") {
                                self.duplicate_layer();
                            }
                            if menu_action(ui, "Merge down", "") {
                                self.merge_down();
                            }
                            if menu_action(ui, "Delete layer", "") {
                                self.delete_layer();
                            }
                        });
                        ui.menu_button("Help", |ui| {
                            if menu_action(ui, "About InkBear", "") {
                                self.show_about = true;
                            }
                        });
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(small(format!(
                            "{} × {} px",
                            self.doc.width, self.doc.height
                        )));
                        ui.label(small("·"));
                        ui.label(small(if self.doc.history.is_modified() {
                            "unsaved"
                        } else {
                            "saved"
                        }));
                    });
                });
            });
    }

    fn status_bar(&mut self, ui: &mut Ui) {
        egui::Panel::bottom("inkbear_status")
            .exact_size(30.0)
            .frame(
                Frame::new()
                    .fill(theme::PANEL)
                    .inner_margin(Margin::symmetric(10, 5)),
            )
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    if IconButton::new(Icon::Fit, "Fit to window (F)")
                        .size(18.0)
                        .show(ui)
                        .clicked()
                    {
                        self.need_fit = true;
                    }
                    if IconButton::new(Icon::Rotate, "Reset rotation")
                        .size(18.0)
                        .show(ui)
                        .clicked()
                    {
                        self.view.rotate = 0.0;
                    }
                    if ui
                        .selectable_label(self.view.flip, small("Flip"))
                        .on_hover_text("Flip the view (Shift+M); the painting is untouched")
                        .clicked()
                    {
                        self.view.flip = !self.view.flip;
                    }
                    if ui.small_button("1:1").clicked() {
                        self.view.zoom = 1.0;
                        self.view.pan = Vec2::ZERO;
                    }
                    ui.label(small(format!("{:.0}%", self.view.zoom * 100.0)));
                    ui.separator();
                    let mut degrees = self.view.rotate.to_degrees();
                    if ui
                        .add(
                            egui::DragValue::new(&mut degrees)
                                .range(-180.0..=180.0)
                                .speed(0.5)
                                .suffix("°")
                                .fixed_decimals(0),
                        )
                        .changed()
                    {
                        self.view.rotate = degrees.to_radians();
                    }
                    ui.separator();
                    if let Some(c) = self.cursor {
                        ui.label(small(format!(
                            "{}, {}",
                            c.x.floor() as i32,
                            c.y.floor() as i32
                        )));
                    } else {
                        ui.label(small("—, —"));
                    }
                    ui.separator();
                    ui.label(small(self.tool.name()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(small(self.status.clone()));
                        ui.separator();
                        ui.label(small(
                            "B brush · E eraser · G fill · D gradient · S smudge · I pick · Space pan · wheel zoom",
                        ));
                    });
                });
            });
    }

    fn tool_rail(&mut self, ui: &mut Ui) {
        egui::Panel::left("inkbear_tools")
            .exact_size(52.0)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(theme::PANEL)
                    .inner_margin(Margin::symmetric(8, 8)),
            )
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    for tool in Tool::ALL {
                        let resp = IconButton::new(tool.icon(), tool.hint())
                            .selected(self.tool == tool)
                            .size(34.0)
                            .show(ui);
                        if resp.clicked() {
                            self.select_tool(tool);
                        }
                        ui.add_space(3.0);
                    }
                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(6.0);
                    let can_undo = self.doc.history.can_undo();
                    if IconButton::new(Icon::Undo, "Undo (Ctrl+Z)")
                        .size(30.0)
                        .show(ui)
                        .clicked()
                        && can_undo
                    {
                        self.undo();
                    }
                    ui.add_space(3.0);
                    let can_redo = self.doc.history.can_redo();
                    if IconButton::new(Icon::Redo, "Redo (Ctrl+Y)")
                        .size(30.0)
                        .show(ui)
                        .clicked()
                        && can_redo
                    {
                        self.redo();
                    }
                });
            });
    }

    fn inspector(&mut self, ui: &mut Ui) {
        egui::Panel::right("inkbear_inspector")
            .default_size(302.0)
            .min_size(268.0)
            .max_size(440.0)
            .frame(
                Frame::new()
                    .fill(theme::PANEL)
                    .inner_margin(Margin::symmetric(10, 6)),
            )
            .show(ui, |ui| {
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        self.color_section(ui);
                        if self.tool == Tool::Gradient {
                            self.gradient_section(ui);
                        }
                        self.brush_section(ui);
                        self.layers_section(ui);
                        ui.add_space(12.0);
                    });
            });
    }

    fn color_section(&mut self, ui: &mut Ui) {
        theme::section(ui, "Colour");
        self.picker.ui(ui);
        ui.add_space(4.0);

        // Foreground and background, with X to trade places; the gradient reads both.
        ui.horizontal(|ui| {
            ui.label(small("FG"));
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
            ui.painter().rect_filled(rect, 4.0, self.picker.color());
            ui.painter()
                .rect_stroke(rect, 4.0, Stroke::new(1.0, theme::LINE), StrokeKind::Inside);
            if ui
                .small_button("Swap")
                .on_hover_text("Trade the foreground and background colours (X)")
                .clicked()
            {
                self.swap_colours();
            }
            ui.label(small("BG"));
            let bg = self.doc.background;
            let (rect, resp) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
            ui.painter()
                .rect_filled(rect, 4.0, Color32::from_rgb(bg.r, bg.g, bg.b));
            ui.painter()
                .rect_stroke(rect, 4.0, Stroke::new(1.0, theme::LINE), StrokeKind::Inside);
            if resp
                .on_hover_text("Background colour, the far stop of a gradient; click to swap (X)")
                .clicked()
            {
                self.swap_colours();
            }
        });

        let swatches = self.swatches.clone();
        let current = self.picker.color();
        let mut chosen: Option<Color32> = None;
        let mut add = false;
        let mut remove: Option<usize> = None;
        ui.horizontal_wrapped(|ui| {
            // 18px chips on a 3px grid keep the palette and its add button on one row at the
            // default panel width instead of leaving the add button on a line of its own.
            ui.spacing_mut().item_spacing = vec2(3.0, 4.0);
            for (i, c) in swatches.iter().enumerate() {
                let (rect, resp) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
                ui.painter().rect_filled(rect, 4.0, *c);
                let selected = *c == current;
                ui.painter().rect_stroke(
                    rect,
                    4.0,
                    Stroke::new(
                        if selected { 2.0 } else { 1.0 },
                        if selected {
                            Color32::WHITE
                        } else {
                            theme::LINE
                        },
                    ),
                    StrokeKind::Inside,
                );
                if resp.clicked() {
                    chosen = Some(*c);
                }
                if resp.secondary_clicked() {
                    remove = Some(i);
                }
            }
            let (rect, resp) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
            ui.painter()
                .rect_stroke(rect, 4.0, Stroke::new(1.0, theme::LINE), StrokeKind::Inside);
            icons::paint(
                ui.painter(),
                rect.shrink(4.0),
                Icon::Plus,
                theme::TEXT_DIM,
                1.3,
            );
            if resp.clicked() {
                add = true;
            }
            resp.on_hover_text("Store the current colour (right-click a swatch to remove)");
        });
        if let Some(c) = chosen {
            self.picker.set_color(c);
        }
        if add && !self.swatches.contains(&current) {
            self.swatches.push(current);
        }
        if let Some(i) = remove
            && self.swatches.len() > 1
        {
            self.swatches.remove(i);
        }
    }

    fn brush_section(&mut self, ui: &mut Ui) {
        ui.add_space(8.0);
        theme::section(ui, "Brush");
        ui.spacing_mut().slider_width = 128.0;
        self.brush_presets_row(ui);
        self.brush_preview(ui);
        if self.tool == Tool::Smudge {
            self.smudge_controls(ui);
        } else {
            self.paint_controls(ui);
        }
        self.saved_presets(ui);
    }

    /// The engine's house brushes, grouped under the categories it files them in.
    fn brush_presets_row(&mut self, ui: &mut Ui) {
        let mut start = 0;
        while start < BUILTIN_BRUSH_PRESETS.len() {
            let category = BUILTIN_BRUSH_PRESETS[start].category;
            let end = start
                + BUILTIN_BRUSH_PRESETS[start..]
                    .iter()
                    .take_while(|preset| preset.category == category)
                    .count();
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                ui.label(small(category));
                for preset in &BUILTIN_BRUSH_PRESETS[start..end] {
                    let button = egui::Button::new(RichText::new(preset.name).size(11.0))
                        .min_size(vec2(0.0, 20.0))
                        .selected(preset.settings == self.brush);
                    if ui.add(button).clicked() {
                        self.brush = preset.settings;
                        if let Some(angle) = self.brush.hair_angle_deg {
                            self.fur_angle_deg = angle;
                        }
                        self.preset_name = preset.name.to_string();
                        self.preset_category = preset.category.to_string();
                        self.loaded_preset = None;
                        if matches!(self.tool, Tool::Hand | Tool::Bucket | Tool::Dropper) {
                            self.tool = Tool::Brush;
                        }
                    }
                }
            });
            start = end;
        }
    }

    /// A dab drawn with the current size, hardness and flow, beside its numbers.
    fn brush_preview(&mut self, ui: &mut Ui) {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::hover());
            ui.painter().rect_filled(rect, 4.0, theme::BG);
            let color = self.picker.color();
            let radius = (self.brush.diameter * 0.5 * 0.55).clamp(1.5, 15.0);
            let steps = 5;
            for i in 0..steps {
                let t = i as f32 / (steps - 1) as f32;
                let a = (1.0 - t * 0.85) * self.brush.flow;
                let rr = radius * (1.0 - t * (1.0 - self.brush.hardness) * 0.85);
                ui.painter()
                    .circle_filled(rect.center(), rr, color.gamma_multiply(a));
            }
            ui.vertical(|ui| {
                ui.label(small(format!("{:.1} px", self.brush.diameter)));
                ui.label(small(format!(
                    "{:.0}% opacity · {:.0}% flow",
                    self.brush.opacity * 100.0,
                    self.brush.flow * 100.0
                )));
            });
        });
    }

    fn size_slider(&mut self, ui: &mut Ui) {
        ui.add(
            egui::Slider::new(&mut self.brush.diameter, 1.0..=400.0)
                .logarithmic(true)
                .text("Size"),
        );
    }

    /// Everything the stroke engine reads while painting, the most reached for first.
    fn paint_controls(&mut self, ui: &mut Ui) {
        self.size_slider(ui);
        ui.add(egui::Slider::new(&mut self.brush.opacity, 0.02..=1.0).text("Opacity"));
        ui.add(egui::Slider::new(&mut self.brush.flow, 0.01..=1.0).text("Flow"));
        ui.add(egui::Slider::new(&mut self.brush.hardness, 0.0..=1.0).text("Hardness"));
        ui.add(egui::Slider::new(&mut self.brush.wet_mix, 0.0..=1.0).text("Wet blend"))
            .on_hover_text(
                "How much colour the brush picks up from the canvas and carries into the paint; 0 paints the foreground colour alone",
            );
        ui.add(egui::Slider::new(&mut self.brush.spacing, 0.02..=0.6).text("Spacing"));

        // Which brush this is, before the shape and grain that refine it.
        ui.horizontal(|ui| {
            ui.label(small("Tip"));
            egui::ComboBox::from_id_salt("tip_shape")
                .selected_text(tip_name(self.brush.tip_shape))
                .width(120.0)
                .show_ui(ui, |ui| {
                    for tip in BrushTipShape::ALL {
                        ui.selectable_value(&mut self.brush.tip_shape, tip, tip_name(tip));
                    }
                });
        });
        ui.horizontal(|ui| {
            ui.label(small("Blend"));
            egui::ComboBox::from_id_salt("brush_blend")
                .selected_text(blend_label(self.brush.blend_mode))
                .width(150.0)
                .show_ui(ui, |ui| {
                    for mode in BlendMode::ALL {
                        ui.selectable_value(&mut self.brush.blend_mode, mode, blend_label(mode));
                    }
                })
                .response
                .on_hover_text("How the brush's paint meets what is already on the layer");
        });

        ui.add(egui::Slider::new(&mut self.brush.roundness, 0.05..=1.0).text("Roundness"))
            .on_hover_text("Minor axis of the tip; 1 is a circle, low values a flat nib");
        ui.add(
            egui::Slider::new(&mut self.brush.angle_deg, -180.0..=180.0)
                .text("Angle")
                .suffix("°"),
        );
        ui.add(egui::Slider::new(&mut self.brush.scatter, 0.0..=1.0).text("Scatter"))
            .on_hover_text("Spreads dabs around the stroke path");
        // Grain only reaches the dry tips, so the slider appears with them.
        if matches!(
            self.brush.tip_shape,
            BrushTipShape::Chalk | BrushTipShape::Charcoal | BrushTipShape::Spatter
        ) {
            ui.add(egui::Slider::new(&mut self.brush.texture_strength, 0.0..=1.0).text("Texture"))
                .on_hover_text("Grain for the chalk, charcoal and spatter tips");
        }
        // Fur controls, shown with the tip that uses them.
        if self.brush.tip_shape == BrushTipShape::Bristle {
            ui.add(egui::Slider::new(&mut self.brush.curl, 0.0..=1.0).text("Curl"))
                .on_hover_text("How much the hairs bow along the stroke; 0 runs them straight");
            ui.add(egui::Slider::new(&mut self.brush.hair_count, 1..=24).text("Hairs"))
                .on_hover_text("How many hairs the tip splits into across its width");
            ui.add(
                egui::Slider::new(&mut self.brush.strand_length, 0.2..=3.0).text("Strand length"),
            )
            .on_hover_text("How far a hair runs before it breaks");
            ui.add(egui::Slider::new(&mut self.brush.taper, 0.0..=2.0).text("Taper"))
                .on_hover_text("How long the stroke takes to reach full width and to fade out; 0 starts and stops square");
            ui.add(egui::Slider::new(&mut self.brush.hair_coverage, 0.2..=1.4).text("Coverage"))
                .on_hover_text("How much of the gap between hairs each hair fills; past 1 they overlap into a solid band");
            let mut fixed = self.brush.hair_angle_deg.is_some();
            if ui
                .checkbox(&mut fixed, "Fixed direction")
                .on_hover_text(
                    "Hold the hairs at one angle instead of running them along the stroke",
                )
                .changed()
            {
                self.brush.hair_angle_deg = fixed.then_some(self.fur_angle_deg);
            }
            if let Some(angle) = self.brush.hair_angle_deg.as_mut() {
                let response = ui
                    .add(egui::Slider::new(angle, 0.0..=180.0).text("Hair angle"))
                    .on_hover_text("Degrees the fur grain runs at, whatever way the stroke goes");
                if response.changed() {
                    self.fur_angle_deg = *angle;
                }
            }
        }
        ui.add(egui::Slider::new(&mut self.brush.smoothing, 0.0..=0.9).text("Smoothing"))
            .on_hover_text("Stabiliser: damps the pointer path before it becomes paint");
        ui.add(egui::Slider::new(&mut self.pressure_curve, 0.3..=2.5).text("Pressure curve"))
            .on_hover_text("Response below or above linear; the pressure itself comes from stroke speed until a pen reports its own");
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.pressure_size, "Pressure size");
            ui.checkbox(&mut self.pressure_opacity, "Pressure opacity");
        });
        // Shared by the bucket and the magic wand, as in SAI and Clip Studio Paint.
        if matches!(self.tool, Tool::Bucket | Tool::Wand) {
            ui.add(egui::Slider::new(&mut self.fill_tolerance, 0..=120).text("Tolerance"));
        }
        if self.tool == Tool::Dropper {
            ui.add(egui::Slider::new(&mut self.pick_radius, 0..=8).text("Pick radius"))
                .on_hover_text(
                    "Average a square of pixels; 0 samples the single pixel under the cursor",
                );
        }
    }

    /// The smudge borrows the tip's size, hardness and spacing and adds its own pull. The rest of
    /// the brush never reaches the engine in this mode, so it stays off the panel.
    fn smudge_controls(&mut self, ui: &mut Ui) {
        self.size_slider(ui);
        ui.add(egui::Slider::new(&mut self.brush.hardness, 0.0..=1.0).text("Hardness"));
        ui.add(egui::Slider::new(&mut self.brush.spacing, 0.02..=0.6).text("Spacing"));
        ui.add(egui::Slider::new(&mut self.smudge_strength, 0.02..=1.0).text("Smudge strength"))
            .on_hover_text("How much colour each dab drags along");
    }

    fn saved_presets(&mut self, ui: &mut Ui) {
        ui.add_space(8.0);
        theme::section(ui, "Saved presets");
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.preset_name)
                    .hint_text("Preset name")
                    .desired_width(150.0),
            );
            if ui
                .add(egui::Button::new(small("Save")).min_size(vec2(0.0, 20.0)))
                .on_hover_text("Write this brush to disk with a thumbnail painted by it")
                .clicked()
            {
                self.save_preset();
            }
        });
        if self.presets.is_empty() {
            ui.label(small(
                "Saved brushes appear here; right-click one to remove it.",
            ));
        } else {
            let mut apply: Option<usize> = None;
            let mut drop: Option<usize> = None;
            // Chips sit under the category their preset was saved with, so a variant stays
            // beside the family it came from.
            let mut start = 0;
            while start < self.presets.len() {
                let category = self.presets[start].category.clone();
                let end = start
                    + self.presets[start..]
                        .iter()
                        .take_while(|preset| preset.category == category)
                        .count();
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                    ui.label(small(&category));
                    for i in start..end {
                        let Some(preset) = self.presets.get_mut(i) else {
                            continue;
                        };
                        let texture = preset.texture(ui.ctx()).map(|t| t.id());
                        let (rect, resp) = ui.allocate_exact_size(vec2(46.0, 26.0), Sense::click());
                        ui.painter().rect_filled(rect, 3.0, theme::BG);
                        if let Some(id) = texture {
                            ui.painter().image(
                                id,
                                rect,
                                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                                Color32::WHITE,
                            );
                        }
                        ui.painter().rect_stroke(
                            rect,
                            3.0,
                            Stroke::new(1.0, theme::LINE),
                            StrokeKind::Inside,
                        );
                        let resp =
                            resp.on_hover_text(format!("{} (right-click to remove)", preset.name));
                        if resp.clicked() {
                            apply = Some(i);
                        }
                        if resp.secondary_clicked() {
                            drop = Some(i);
                        }
                    }
                });
                start = end;
            }
            if let Some(i) = apply {
                self.brush = self.presets[i].settings;
                if let Some(angle) = self.brush.hair_angle_deg {
                    self.fur_angle_deg = angle;
                }
                self.preset_name = self.presets[i].name.clone();
                self.preset_category = self.presets[i].category.clone();
                self.loaded_preset = Some(self.presets[i].name.clone());
                if !matches!(self.tool, Tool::Brush | Tool::Eraser | Tool::Smudge) {
                    self.tool = Tool::Brush;
                }
                self.status = format!("Brush preset {}", self.presets[i].name);
            }
            if let Some(i) = drop {
                let name = self.presets[i].name.clone();
                match presets::remove(&name) {
                    Ok(()) => {
                        self.presets.remove(i);
                        if self.loaded_preset.as_deref() == Some(name.as_str()) {
                            self.loaded_preset = None;
                        }
                        self.status = format!("Removed preset {name}");
                    }
                    Err(e) => self.status = format!("Preset not removed: {e}"),
                }
            }
        }
    }

    fn gradient_section(&mut self, ui: &mut Ui) {
        ui.add_space(8.0);
        theme::section(ui, "Gradient");
        ui.horizontal(|ui| {
            ui.label(small("Type"));
            egui::ComboBox::from_id_salt("gradient_type")
                .selected_text(self.gradient_kind.label())
                .width(150.0)
                .show_ui(ui, |ui| {
                    for kind in [
                        GradientType::Linear,
                        GradientType::Radial,
                        GradientType::Angle,
                        GradientType::Reflected,
                        GradientType::Diamond,
                    ] {
                        ui.selectable_value(&mut self.gradient_kind, kind, kind.label());
                    }
                });
        });
        ui.checkbox(&mut self.gradient_reverse, "Reverse");
        ui.label(small(
            "Drag across the canvas: the picker colour runs to the background colour.",
        ));
    }

    fn layers_section(&mut self, ui: &mut Ui) {
        ui.add_space(8.0);
        theme::section(ui, "Layers");

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if IconButton::new(Icon::Plus, "New layer").show(ui).clicked() {
                self.add_layer();
            }
            if IconButton::new(Icon::Copy, "Duplicate layer")
                .show(ui)
                .clicked()
            {
                self.duplicate_layer();
            }
            if IconButton::new(Icon::Merge, "Merge down")
                .show(ui)
                .clicked()
            {
                self.merge_down();
            }
            if IconButton::new(Icon::Up, "Move up").show(ui).clicked() {
                let id = self.doc.active_layer_id;
                if self.doc.move_layer_up(id) {
                    self.doc.dirty.mark_full();
                }
            }
            if IconButton::new(Icon::Down, "Move down").show(ui).clicked() {
                let id = self.doc.active_layer_id;
                if self.doc.move_layer_down(id) {
                    self.doc.dirty.mark_full();
                }
            }
            if IconButton::new(Icon::Trash, "Delete layer")
                .show(ui)
                .clicked()
            {
                self.delete_layer();
            }
        });

        ui.add_space(4.0);
        Frame::new()
            .fill(theme::BG)
            .inner_margin(Margin::same(4))
            .corner_radius(4.0)
            .show(ui, |ui| {
                ScrollArea::vertical()
                    .max_height(196.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for index in (0..self.doc.layers.len()).rev() {
                            self.layer_row(ui, index);
                        }
                    });
            });

        ui.add_space(6.0);
        let id = self.doc.active_layer_id;
        let Some(layer) = self.doc.layer(id) else {
            return;
        };
        let mut name = layer.name.clone();
        let mut opacity = layer.opacity;
        let mut blend = layer.blend_mode;
        let (lock_alpha, clipping) = (layer.lock_alpha, layer.clipping_mask);

        ui.horizontal(|ui| {
            ui.label(small("Name"));
            if ui
                .add(egui::TextEdit::singleline(&mut name).desired_width(180.0))
                .changed()
                && let Some(layer) = self.doc.layer_mut(id)
            {
                layer.name = name;
            }
        });
        if ui
            .add(egui::Slider::new(&mut opacity, 0.0..=1.0).text("Opacity"))
            .changed()
        {
            if let Some(layer) = self.doc.layer_mut(id) {
                layer.opacity = opacity;
            }
            self.doc.dirty.mark_full();
        }
        let previous_blend = blend;
        ui.horizontal(|ui| {
            ui.label(small("Blend"));
            egui::ComboBox::from_id_salt("blend_mode")
                .selected_text(blend_label(blend))
                .width(150.0)
                .show_ui(ui, |ui| {
                    for mode in BLEND_MENU {
                        ui.selectable_value(&mut blend, mode, blend_label(mode));
                    }
                });
        });
        if blend != previous_blend {
            if let Some(layer) = self.doc.layer_mut(id) {
                layer.blend_mode = blend;
            }
            self.doc.dirty.mark_full();
        }
        ui.horizontal(|ui| {
            if ui
                .selectable_label(lock_alpha, small("Lock alpha"))
                .on_hover_text("Paint only where the layer already has pixels")
                .clicked()
            {
                self.doc.toggle_layer_lock_alpha(id);
                self.doc.dirty.mark_full();
                self.status = "Lock alpha toggled".to_string();
            }
            if ui
                .selectable_label(clipping, small("Clip below"))
                .on_hover_text("Paint through the shape of the layer underneath")
                .clicked()
            {
                self.doc.toggle_clipping_mask(id);
                self.doc.dirty.mark_full();
                self.status = "Clipping mask toggled".to_string();
            }
        });
    }

    fn layer_row(&mut self, ui: &mut Ui, index: usize) {
        let Some(layer) = self.doc.layers.get(index) else {
            return;
        };
        let id = layer.id;
        let name = layer.name.clone();
        let visible = layer.visible;
        let opacity = layer.opacity;
        let blend = layer.blend_mode;
        let selected = id == self.doc.active_layer_id;

        let (row, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::click());
        let bg = if selected {
            theme::ACCENT_SOFT
        } else if response.hovered() {
            theme::RAISED
        } else {
            Color32::TRANSPARENT
        };
        if bg != Color32::TRANSPARENT {
            ui.painter().rect_filled(row, 4.0, bg);
        }

        let eye = Rect::from_min_size(row.min + vec2(5.0, 5.0), Vec2::splat(16.0));
        let eye_resp = ui.interact(
            eye,
            ui.scope_id().with(("layer_eye", index)),
            Sense::click(),
        );
        icons::paint(
            ui.painter(),
            eye,
            if visible { Icon::Eye } else { Icon::EyeOff },
            if visible {
                theme::TEXT
            } else {
                theme::TEXT_DIM
            },
            1.2,
        );

        let fg = if visible {
            theme::TEXT
        } else {
            theme::TEXT_DIM
        };
        ui.painter().text(
            pos2(row.left() + 30.0, row.center().y),
            egui::Align2::LEFT_CENTER,
            &name,
            FontId::proportional(12.0),
            fg,
        );
        ui.painter().text(
            pos2(row.right() - 6.0, row.center().y),
            egui::Align2::RIGHT_CENTER,
            format!("{}%", (opacity * 100.0).round() as i32),
            FontId::proportional(10.0),
            theme::TEXT_DIM,
        );
        if blend != BlendMode::Normal {
            ui.painter().text(
                pos2(row.right() - 44.0, row.center().y),
                egui::Align2::RIGHT_CENTER,
                blend_label(blend),
                FontId::proportional(9.5),
                theme::ACCENT,
            );
        }

        if eye_resp.clicked() {
            if let Some(layer) = self.doc.layer_mut(id) {
                layer.visible = !visible;
            }
            self.doc.dirty.mark_full();
        }
        if response.clicked() {
            self.doc.active_layer_id = id;
        }
    }

    // ------------------------------------------------------------------ actions

    fn select_tool(&mut self, tool: Tool) {
        if self.tool != Tool::Dropper {
            self.prev_tool = self.tool;
        }
        self.tool = tool;
    }

    fn add_layer(&mut self) {
        let id: LayerId = self.doc.add_raster_layer("Layer");
        self.doc.active_layer_id = id;
        self.doc.dirty.mark_full();
        self.status = "New layer".to_string();
    }

    fn duplicate_layer(&mut self) {
        let id = self.doc.active_layer_id;
        if let Some(new_id) = self.doc.duplicate_layer(id) {
            self.doc.active_layer_id = new_id;
            self.doc.dirty.mark_full();
            self.status = "Duplicated layer".to_string();
        }
    }

    fn merge_down(&mut self) {
        let id = self.doc.active_layer_id;
        if self.doc.merge_down(id) {
            self.doc.dirty.mark_full();
            self.status = "Merged down".to_string();
        }
    }

    fn delete_layer(&mut self) {
        let id = self.doc.active_layer_id;
        if self.doc.delete_layer(id) {
            self.doc.dirty.mark_full();
            self.status = "Deleted layer".to_string();
        } else {
            self.status = "Cannot delete this layer".to_string();
        }
    }

    fn new_document(&mut self, name: String, w: u32, h: u32) {
        self.doc = new_document(&name, w, h);
        self.doc.history.mark_saved();
        self.stroke = None;
        self.path = None;
        self.textures.reset();
        self.need_fit = true;
        self.show_new = false;
        self.status = format!("New {w} × {h} canvas");
    }

    fn open_project(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("InkBear painting", &["rpsd", "psd"])
            .pick_file()
        else {
            return;
        };
        match load_rpsd_file(&path) {
            Ok(doc) => {
                self.doc = doc;
                self.stroke = None;
                self.textures.reset();
                self.path = Some(path.clone());
                self.need_fit = true;
                self.status = format!("Opened {}", path.display());
            }
            Err(err) => self.status = format!("Open failed: {err}"),
        }
    }

    fn save_project(&mut self, save_as: bool) {
        let path = if save_as { None } else { self.path.clone() };
        let path = path.or_else(|| {
            rfd::FileDialog::new()
                .add_filter("InkBear painting", &["rpsd"])
                .set_file_name(format!("{}.rpsd", self.doc.name))
                .save_file()
        });
        let Some(path) = path else { return };
        let path = path.with_extension("rpsd");
        match save_rpsd_file(&self.doc, &path) {
            Ok(()) => {
                self.doc.history.mark_saved();
                self.path = Some(path.clone());
                self.status = format!("Saved {}", path.display());
            }
            Err(err) => self.status = format!("Save failed: {err}"),
        }
    }

    fn export_png(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("PNG image", &["png"])
            .set_file_name(format!("{}.png", self.doc.name))
            .save_file()
        else {
            return;
        };
        let path = path.with_extension("png");
        match save_png_file(&self.doc, &path) {
            Ok(()) => self.status = format!("Exported {}", path.display()),
            Err(err) => self.status = format!("Export failed: {err}"),
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        let mut actions: Vec<Action> = Vec::new();
        ctx.input_mut(|i| {
            if i.consume_key(Modifiers::COMMAND, egui::Key::Z) {
                actions.push(Action::Undo);
            }
            if i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, egui::Key::Z)
                || i.consume_key(Modifiers::COMMAND, egui::Key::Y)
            {
                actions.push(Action::Redo);
            }
            if i.consume_key(Modifiers::COMMAND, egui::Key::S) {
                actions.push(Action::Save);
            }
            if i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, egui::Key::S) {
                actions.push(Action::SaveAs);
            }
            if i.consume_key(Modifiers::COMMAND, egui::Key::O) {
                actions.push(Action::Open);
            }
            if i.consume_key(Modifiers::COMMAND, egui::Key::N) {
                actions.push(Action::New);
            }
            if i.consume_key(Modifiers::COMMAND, egui::Key::E) {
                actions.push(Action::Export);
            }
            if i.consume_key(Modifiers::NONE, egui::Key::F) {
                actions.push(Action::Fit);
            }
            if i.consume_key(Modifiers::SHIFT, egui::Key::M) {
                actions.push(Action::FlipView);
            }
            if i.consume_key(Modifiers::COMMAND, egui::Key::A) {
                actions.push(Action::SelectAll);
            }
            if i.consume_key(Modifiers::COMMAND, egui::Key::D) {
                actions.push(Action::Deselect);
            }
            if i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, egui::Key::I) {
                actions.push(Action::InvertSelection);
            }
            if i.consume_key(Modifiers::NONE, egui::Key::Q) {
                actions.push(Action::QuickMask);
            }
            if i.consume_key(Modifiers::NONE, egui::Key::Escape) {
                actions.push(Action::Deselect);
            }
            for tool in Tool::ALL {
                if i.consume_key(Modifiers::NONE, tool.key()) {
                    actions.push(Action::Tool(tool));
                }
            }
            if i.consume_key(Modifiers::NONE, egui::Key::OpenBracket) {
                actions.push(Action::BrushSize(0.85));
            }
            if i.consume_key(Modifiers::NONE, egui::Key::CloseBracket) {
                actions.push(Action::BrushSize(1.18));
            }
        });
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, egui::Key::X)) {
            self.swap_colours();
        }
        for action in actions {
            match action {
                Action::Undo => self.undo(),
                Action::Redo => self.redo(),
                Action::Save => self.save_project(false),
                Action::SaveAs => self.save_project(true),
                Action::Open => self.open_project(),
                Action::New => self.show_new = true,
                Action::Export => self.export_png(),
                Action::Fit => self.need_fit = true,
                Action::FlipView => self.view.flip = !self.view.flip,
                Action::SelectAll => {
                    self.doc.select_all();
                    self.status = "Selected all".to_string();
                }
                Action::Deselect => {
                    if self.doc.deselect() {
                        self.status = "Deselected".to_string();
                    }
                }
                Action::InvertSelection => self.invert_selection(),
                Action::QuickMask => self.toggle_quick_mask(),
                Action::Tool(tool) => self.select_tool(tool),
                Action::BrushSize(factor) => {
                    self.brush.diameter = (self.brush.diameter * factor).clamp(1.0, 400.0);
                }
            }
        }
    }

    /// Starts the check on a thread; the answer arrives through `updates_rx` and `poll_updates`
    /// picks it up on a later frame, so no frame waits on the network.
    fn start_check(&mut self, ctx: &egui::Context) {
        if matches!(
            self.updates,
            UpdateState::Checking | UpdateState::Downloading(_)
        ) {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        self.updates_rx = Some(rx);
        self.updates = UpdateState::Checking;
        ctx.request_repaint();
        std::thread::spawn(move || {
            let _ = tx.send(UpdateEvent::Checked(updates::latest_tag()));
        });
    }

    /// Downloads, verifies and installs `tag` on a thread, with the same contract as a check.
    fn start_install(&mut self, tag: String, version: updates::Version, ctx: &egui::Context) {
        let (tx, rx) = std::sync::mpsc::channel();
        self.updates_rx = Some(rx);
        self.updates = UpdateState::Downloading(version);
        ctx.request_repaint();
        std::thread::spawn(move || {
            let result = updates::install(&tag).map(|()| tag);
            let _ = tx.send(UpdateEvent::Installed(result));
        });
    }

    fn poll_updates(&mut self) {
        let Some(rx) = self.updates_rx.as_ref() else {
            return;
        };
        match rx.try_recv() {
            Ok(UpdateEvent::Checked(Ok(tag))) => {
                self.updates_rx = None;
                self.updates = match updates::Version::parse(&tag) {
                    Some(version) if version > updates::current() => {
                        UpdateState::Available { version, tag }
                    }
                    _ => UpdateState::Current,
                };
                self.record_check();
            }
            Ok(UpdateEvent::Checked(Err(err))) => {
                self.updates_rx = None;
                self.updates = UpdateState::Failed(err);
                // A failed attempt counts too: otherwise an unreachable network would mean a
                // request on every single start.
                self.record_check();
            }
            Ok(UpdateEvent::Installed(Ok(tag))) => {
                self.updates_rx = None;
                let version = updates::Version::parse(&tag).unwrap_or_else(updates::current);
                self.updates = UpdateState::Installed(version);
            }
            Ok(UpdateEvent::Installed(Err(err))) => {
                self.updates_rx = None;
                self.updates = UpdateState::Failed(err);
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => self.updates_rx = None,
        }
    }

    /// Notes that a check finished and writes the time beside the switch, so the automatic check
    /// waits a day even after an attempt that failed.
    fn record_check(&mut self) {
        self.settings.last_check = Some(updates::now());
        if let Err(err) = updates::save_settings(&self.settings) {
            self.updates = UpdateState::Failed(format!("settings: {err}"));
        }
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        if self.show_new {
            let mut open = true;
            egui::Window::new("New canvas")
                .collapsible(false)
                .resizable(false)
                .open(&mut open)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Width");
                        ui.add(egui::DragValue::new(&mut self.new_w).range(16..=8192));
                        ui.label("Height");
                        ui.add(egui::DragValue::new(&mut self.new_h).range(16..=8192));
                    });
                    ui.horizontal(|ui| {
                        ui.label("Name");
                        ui.add(egui::TextEdit::singleline(&mut self.new_name).desired_width(180.0));
                    });
                    ui.add_space(4.0);
                    ui.label(small("Presets"));
                    ui.horizontal_wrapped(|ui| {
                        for (label, w, h) in [
                            ("1600 × 1200", 1600u32, 1200u32),
                            ("1920 × 1080", 1920, 1080),
                            ("A4 300dpi", 2480, 3508),
                            ("Square 2000", 2000, 2000),
                        ] {
                            if ui.small_button(label).clicked() {
                                self.new_w = w;
                                self.new_h = h;
                            }
                        }
                    });
                    ui.add_space(6.0);
                    if ui.button("Create canvas").clicked() {
                        let name = self.new_name.clone();
                        let (w, h) = (self.new_w, self.new_h);
                        self.new_document(name, w, h);
                    }
                });
            if !open {
                self.show_new = false;
            }
        }

        if self.show_about {
            let mut open = true;
            let digest = self
                .about_digest
                .get_or_insert_with(|| match binary_sha256() {
                    Ok(digest) => digest,
                    Err(err) => format!("unavailable: {err}"),
                })
                .clone();
            egui::Window::new("About InkBear")
                .collapsible(false)
                .resizable(false)
                .open(&mut open)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new("InkBear")
                            .size(18.0)
                            .strong()
                            .color(theme::ACCENT),
                    );
                    ui.label(format!("Version {}", env!("CARGO_PKG_VERSION")));
                    ui.add_space(6.0);
                    ui.label(
                        "Completely local painting and illustration. No account, no network, no AI.",
                    );
                    ui.label(small(
                        "A painting shell over ImageBear's editor-core: tiles, strokes, layers, PSD and RPSD.",
                    ));
                    ui.add_space(8.0);
                    ui.label(small("Build"));
                    ui.add(egui::Label::new(small(digest)).selectable(true));
                    ui.add_space(6.0);
                    ui.label(small("Apache-2.0"));
                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(4.0);
                    let mut check = self.settings.check_updates;
                    if ui
                        .checkbox(&mut check, "Check for updates once a day")
                        .changed()
                    {
                        self.settings.check_updates = check;
                        if let Err(err) = updates::save_settings(&self.settings) {
                            self.updates = UpdateState::Failed(format!("settings: {err}"));
                        } else if check && matches!(self.updates, UpdateState::Idle) {
                            self.start_check(ctx);
                        }
                    }
                    ui.add_space(4.0);
                    match self.updates.clone() {
                        UpdateState::Idle => {
                            if self.settings.check_updates {
                                ui.label(small(
                                    "Checked in the last day; the next check is a day away.",
                                ));
                            } else {
                                ui.label(small("Off: nothing is sent anywhere."));
                            }
                            if ui.button("Check for updates").clicked() {
                                self.start_check(ctx);
                            }
                        }
                        UpdateState::Checking => {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(small("Asking github.com for the newest release…"));
                            });
                        }
                        UpdateState::Current => {
                            ui.label(small(format!(
                                "{} is the newest release.",
                                updates::current()
                            )));
                            if ui.button("Check again").clicked() {
                                self.start_check(ctx);
                            }
                        }
                        UpdateState::Available { version, tag } => {
                            ui.label(small(format!("{version} is available.")));
                            if ui.button(format!("Update to {version}")).clicked() {
                                self.start_install(tag, version, ctx);
                            }
                        }
                        UpdateState::Downloading(version) => {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(small(format!("Downloading {version}…")));
                            });
                        }
                        UpdateState::Installed(version) => {
                            ui.label(small(format!(
                                "Updated to {version}. Restart InkBear to run it."
                            )));
                        }
                        UpdateState::Failed(err) => {
                            ui.label(small(format!("Update failed: {err}")));
                            if ui.button("Try again").clicked() {
                                self.start_check(ctx);
                            }
                        }
                    }
                });
            if !open {
                self.show_about = false;
            }
        }
    }

    fn sync_title(&mut self, ctx: &egui::Context) {
        let title = format!(
            "{}{} — InkBear",
            if self.doc.history.is_modified() {
                "• "
            } else {
                ""
            },
            self.doc.name
        );
        if title != self.last_title {
            ctx.send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.last_title = title;
        }
    }
}

enum Action {
    Undo,
    Redo,
    Save,
    SaveAs,
    Open,
    New,
    Export,
    Fit,
    FlipView,
    SelectAll,
    Deselect,
    InvertSelection,
    QuickMask,
    Tool(Tool),
    BrushSize(f32),
}

fn new_document(name: &str, w: u32, h: u32) -> CanvasDoc {
    let mut doc = CanvasDoc::new_blank(name, w.max(16), h.max(16), Some(ColorRgba8::WHITE));
    let id = doc.add_raster_layer("Layer 1");
    doc.active_layer_id = id;
    doc.selected_layer_ids = vec![id];
    doc
}

/// A menu row that closes the menu when clicked, with its shortcut shown on the right.
fn menu_action(ui: &mut Ui, label: &str, key: &str) -> bool {
    menu_action_enabled(ui, true, label, key)
}

fn menu_action_enabled(ui: &mut Ui, enabled: bool, label: &str, key: &str) -> bool {
    let text = if key.is_empty() {
        label.to_string()
    } else {
        format!("{label}    {key}")
    };
    let button = egui::Button::new(RichText::new(text).size(12.0)).min_size(vec2(196.0, 22.0));
    let clicked = ui.add_enabled(enabled, button).clicked();
    if clicked {
        ui.close();
    }
    clicked
}

fn default_swatches() -> Vec<Color32> {
    vec![
        Color32::from_rgb(0x14, 0x14, 0x17),
        Color32::from_rgb(0x3A, 0x3F, 0x4A),
        Color32::from_rgb(0x77, 0x7E, 0x8B),
        Color32::from_rgb(0xC9, 0xCE, 0xD7),
        Color32::from_rgb(0xF7, 0xF5, 0xF0),
        Color32::from_rgb(0x8C, 0x4A, 0x2F),
        Color32::from_rgb(0xD9, 0x8B, 0x5C),
        Color32::from_rgb(0xF0, 0xC6, 0x9B),
        Color32::from_rgb(0x5C, 0x7A, 0x4F),
        Color32::from_rgb(0x3E, 0x6B, 0x8C),
        Color32::from_rgb(0x6B, 0x4E, 0x8C),
        Color32::from_rgb(0xB4, 0x3F, 0x4A),
    ]
}

impl eframe::App for InkApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.handle_shortcuts(ui.ctx());

        self.top_bar(ui);
        self.status_bar(ui);
        self.tool_rail(ui);
        self.inspector(ui);

        egui::CentralPanel::default()
            .frame(Frame::new().fill(theme::CANVAS_BG))
            .show(ui, |ui| self.canvas(ui));

        if self.updates_rx.is_some() {
            // A check or download is running on a thread; look again shortly instead of blocking.
            ui.ctx().request_repaint_after(Duration::from_millis(200));
        }
        self.poll_updates();

        self.dialogs(ui.ctx());
        self.sync_title(ui.ctx());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tiny helper so the selection test reads without a `ColorRgba8` import at the top.
    fn color_rgba(r: u8, g: u8, b: u8, a: u8) -> ColorRgba8 {
        ColorRgba8::from_rgba(r, g, b, a)
    }

    #[test]
    fn brush_stroke_paints_and_undo_restores_the_document() {
        let mut doc = new_document("t", 64, 64);
        let before = doc.export_flattened_rgba8();

        let mut session = StrokeSession::begin(
            &mut doc,
            (32.0, 32.0),
            StrokeMode::Brush(ColorRgba8::BLACK),
            BUILTIN_BRUSH_PRESETS[1].settings,
        )
        .expect("stroke should begin on the active raster layer");
        session.continue_to(&mut doc, (48.0, 32.0));
        session.finish(&mut doc);

        let painted = doc.export_flattened_rgba8();
        assert_ne!(painted, before, "the stroke should change the canvas");
        assert!(doc.history.can_undo(), "the stroke should be undoable");

        assert!(doc.undo());
        assert_eq!(
            doc.export_flattened_rgba8(),
            before,
            "undo should restore the original pixels"
        );
    }

    #[test]
    fn a_smudge_session_pulls_colour_and_commits_history() {
        let mut doc = new_document("smudge", 64, 64);
        let layer_id = doc.active_layer_id;
        let red = color_rgba(220, 30, 30, 255);
        StrokeSession::begin(
            &mut doc,
            (16.0, 32.0),
            StrokeMode::Brush(red),
            BrushSettings {
                diameter: 16.0,
                hardness: 1.0,
                ..BrushSettings::DEFAULT_INIT
            },
        )
        .expect("block should paint")
        .finish(&mut doc);

        let mut session = FilterBrushSession::begin(
            &mut doc,
            (22.0, 32.0),
            FilterBrushSettings {
                mode: FilterBrushMode::Smudge,
                diameter: 20.0,
                hardness: 0.8,
                strength: 1.0,
                spacing: 0.2,
            },
        )
        .expect("smudge should begin on the active raster layer");
        session.continue_to(&mut doc, (46.0, 32.0));
        session.finish(&mut doc);

        let tiles = &doc.layer(layer_id).unwrap().as_raster().unwrap().tiles;
        let pulled = tiles.get_pixel(42, 32);
        assert!(
            pulled.r > 100 && pulled.a > 0,
            "red should smear to the right, got {pulled:?}"
        );
        assert!(doc.history.can_undo(), "a smudge is one undo step");
        assert!(doc.undo(), "the smudge should undo");
        let restored = doc
            .layer(layer_id)
            .unwrap()
            .as_raster()
            .unwrap()
            .tiles
            .get_pixel(42, 32);
        assert_eq!(restored.a, 0, "undo takes the smear away");
    }

    /// The S key, the session and the layer's pixels have to meet inside the app; the engine's
    /// own smudge test does not cover `begin_smudge`, `advance_smudge` or `finish_smudge`.
    #[test]
    fn the_smudge_tool_drives_the_session_through_the_app() {
        let mut app = InkApp::untitled();
        app.doc = new_document("smudge", 64, 64);

        // S picks the tool, as it does from the keyboard.
        let ctx = egui::Context::default();
        let mut raw = egui::RawInput::default();
        raw.events.push(egui::Event::Key {
            key: egui::Key::S,
            physical_key: Some(egui::Key::S),
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        });
        ctx.begin_pass(raw);
        app.handle_shortcuts(&ctx);
        // Nothing renders here, so the pass' texture uploads have to be cleared by hand.
        let mut output = ctx.end_pass();
        output.textures_delta.clear();
        assert_eq!(app.tool, Tool::Smudge, "S should select the smudge tool");

        let layer_id = app.doc.active_layer_id;
        StrokeSession::begin(
            &mut app.doc,
            (16.0, 32.0),
            StrokeMode::Brush(color_rgba(220, 30, 30, 255)),
            BrushSettings {
                diameter: 16.0,
                hardness: 1.0,
                ..BrushSettings::DEFAULT_INIT
            },
        )
        .expect("the block should paint")
        .finish(&mut app.doc);

        // The smudge borrows the brush's shape and takes its own strength.
        app.brush.diameter = 20.0;
        app.brush.hardness = 0.8;
        app.brush.spacing = 0.2;
        app.smudge_strength = 1.0;

        app.begin_smudge(pos2(22.0, 32.0));
        assert!(
            app.smudge.is_some(),
            "the tool should start a smudge session"
        );
        assert!(
            app.advance_smudge(pos2(46.0, 32.0)),
            "a drag should pull paint"
        );
        app.finish_smudge();
        assert!(app.smudge.is_none(), "finishing should close the session");
        assert!(
            !app.advance_smudge(pos2(50.0, 32.0)),
            "a finished session takes no more samples"
        );

        let pulled = app
            .doc
            .layer(layer_id)
            .unwrap()
            .as_raster()
            .unwrap()
            .tiles
            .get_pixel(42, 32);
        assert!(
            pulled.r > 100 && pulled.a > 0,
            "the tool should smear red to the right, got {pulled:?}"
        );
        assert!(app.doc.history.can_undo(), "the drag is one undo step");
        assert!(app.doc.undo(), "the smudge should undo");
        let restored = app
            .doc
            .layer(layer_id)
            .unwrap()
            .as_raster()
            .unwrap()
            .tiles
            .get_pixel(42, 32);
        assert_eq!(restored.a, 0, "undo takes the smear away");
    }

    #[test]
    fn saving_over_a_loaded_preset_replaces_it() {
        let root = std::env::temp_dir().join(format!("inkbear-save-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);

        let mut app = InkApp::untitled();
        app.preset_name = "Rough ink".to_string();
        app.preset_category = "Calligraphy".to_string();
        app.save_preset_into(&root);
        assert_eq!(app.presets.len(), 1);
        assert_eq!(app.presets[0].category, "Calligraphy");

        // Renaming the loaded preset must move it, not leave the old file beside it.
        app.preset_name = "Rough ink v2".to_string();
        app.brush.diameter = 33.0;
        app.save_preset_into(&root);
        assert_eq!(
            app.presets.len(),
            1,
            "the old preset should not survive a rename"
        );
        assert_eq!(app.presets[0].name, "Rough ink v2");
        assert!((app.presets[0].settings.diameter - 33.0).abs() < 0.01);
        assert!(!root.join("rough-ink.brush").exists());

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_gradient_drag_runs_from_the_picker_to_the_background() {
        let mut app = InkApp::untitled();
        app.doc = new_document("gradient", 64, 64);
        let layer_id = app.doc.active_layer_id;
        app.picker.set_color(Color32::from_rgb(255, 0, 0));
        app.doc.background = color_rgba(0, 0, 255, 255);

        app.apply_gradient_drag(pos2(0.0, 32.0), pos2(64.0, 32.0));

        let tiles = &app.doc.layer(layer_id).unwrap().as_raster().unwrap().tiles;
        let left = tiles.get_pixel(1, 32);
        let right = tiles.get_pixel(62, 32);
        assert!(
            left.a > 200 && left.r > right.r,
            "the drag starts in the picker colour, got {left:?} and {right:?}"
        );
        assert!(
            right.b > left.b,
            "and ends in the background colour, got {right:?}"
        );
        assert!(app.doc.history.can_undo(), "a gradient is one undo step");
    }

    #[test]
    fn a_locked_layer_takes_no_paint() {
        let mut app = InkApp::untitled();
        app.doc = new_document("locked", 64, 64);
        let layer_id = app.doc.active_layer_id;
        assert!(app.doc.toggle_layer_lock_alpha(layer_id));
        assert!(app.doc.layer(layer_id).unwrap().lock_alpha);

        app.begin_stroke(pos2(16.0, 32.0));
        if let Some(mut session) = app.stroke.take() {
            session.continue_to(&mut app.doc, (48.0, 32.0));
            session.finish(&mut app.doc);
        }
        let tiles = &app.doc.layer(layer_id).unwrap().as_raster().unwrap().tiles;
        assert_eq!(
            tiles.get_pixel(32, 32).a,
            0,
            "lock alpha keeps an empty layer empty"
        );
    }

    #[test]
    fn the_pressure_curve_shapes_the_stored_pressure() {
        let mut app = InkApp::untitled();
        app.pressure = 0.5;
        app.pressure_curve = 2.0;
        assert!(
            (app.shaped_pressure() - 0.25).abs() < 1e-4,
            "a curve above one firms up the low end"
        );
        app.pressure_curve = 0.5;
        assert!(app.shaped_pressure() > 0.5, "and below one lifts it");
    }

    #[test]
    fn the_same_scattered_stroke_paints_identical_pixels() {
        let paint = || {
            let mut doc = new_document("repeat", 64, 64);
            let settings = BrushSettings {
                tip_shape: BrushTipShape::Chalk,
                scatter: 0.35,
                texture_strength: 0.7,
                ..BUILTIN_BRUSH_PRESETS[3].settings
            };
            let mut session = StrokeSession::begin(
                &mut doc,
                (14.0, 46.0),
                StrokeMode::Brush(color_rgba(200, 180, 140, 255)),
                settings,
            )
            .expect("the stroke should begin");
            session.continue_to(&mut doc, (50.0, 18.0));
            session.finish(&mut doc);
            doc.export_flattened_rgba8()
        };
        assert_eq!(paint(), paint(), "scatter and grain are seeded, not random");
    }

    #[test]
    fn a_marquee_clips_the_next_stroke() {
        let mut doc = new_document("t", 64, 64);
        let rect = select::marquee_rect(pos2(16.0, 16.0), pos2(48.0, 48.0));
        doc.apply_marquee(MarqueeMode::Rectangular, rect, SelectionOp::Replace);
        assert!(!doc.selection.is_empty(), "the marquee should select");

        let layer_id = doc.active_layer_id;
        let before = doc
            .layer(layer_id)
            .unwrap()
            .as_raster()
            .unwrap()
            .tiles
            .get_pixel(10, 32);

        let mut session = StrokeSession::begin(
            &mut doc,
            (8.0, 32.0),
            StrokeMode::Brush(color_rgba(0, 0, 0, 255)),
            BUILTIN_BRUSH_PRESETS[1].settings,
        )
        .expect("stroke should begin on the active raster layer");
        session.continue_to(&mut doc, (56.0, 32.0));
        session.finish(&mut doc);

        let tiles = &doc.layer(layer_id).unwrap().as_raster().unwrap().tiles;
        assert!(
            tiles.get_pixel(20, 32).a > 200,
            "inside the selection paints"
        );
        assert_eq!(
            tiles.get_pixel(10, 32),
            before,
            "outside the selection stays untouched"
        );
    }

    #[test]
    fn paint_bucket_fills_the_active_layer() {
        let mut doc = new_document("t", 64, 64);
        doc.foreground = ColorRgba8::from_rgba(255, 0, 0, 255);
        let settings = GradientSettings {
            mode: FillToolMode::PaintBucket,
            bucket_tolerance: 16,
            bucket_contiguous: true,
            opacity: 1.0,
            ..Default::default()
        };
        assert!(apply_paint_bucket(&mut doc, 10, 10, settings));
        let sample = doc.sample_composite_color(10, 10, 0).expect("sample");
        assert!(
            sample.r > 200 && sample.g < 60,
            "expected a red fill, got {sample:?}"
        );
    }

    #[test]
    fn layer_stack_operations_keep_a_raster_layer_active() {
        let mut doc = new_document("t", 32, 32);
        assert_eq!(doc.layers.len(), 2, "background plus one painting layer");
        let id = doc.add_raster_layer("Layer 2");
        doc.active_layer_id = id;
        assert!(doc.duplicate_layer(id).is_some());
        assert_eq!(doc.layers.len(), 4);
        assert!(doc.delete_layer(id));
        assert_eq!(doc.layers.len(), 3);
    }

    #[test]
    fn the_running_binary_digests_to_sixty_four_lowercase_hex() {
        let digest = binary_sha256().expect("read the test executable");
        assert_eq!(digest.len(), 64);
        assert!(
            digest
                .chars()
                .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
        );
    }

    /// The About window has no window manager to see it here, so run one frame of it headless: the
    /// body executes, the digest is read once, and nothing asks to close what the menu just opened.
    #[test]
    fn the_about_window_draws_a_frame_and_stays_open() {
        let ctx = egui::Context::default();
        let mut app = InkApp::untitled();
        app.show_about = true;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ctx| {
            app.dialogs(ctx);
        });
        // Nothing renders these headless, and epaint panics when deltas are dropped unapplied.
        output.textures_delta.clear();
        assert!(app.show_about, "the window closed itself");
        assert_eq!(
            app.about_digest.as_deref().map(str::len),
            Some(64),
            "the digest line was filled in"
        );
    }
}
