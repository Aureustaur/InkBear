//! Canvas view transform (pan / zoom / rotate) and the dirty-tile texture uploader.

use editor_core::{
    CanvasDoc, FilterLayerCache, TILE_SIZE, TileCoord, composite_tiles_parallel_with_cache,
};
use egui::{Color32, ColorImage, Pos2, Rect, TextureHandle, TextureOptions, Vec2};

const MIN_ZOOM: f32 = 0.03;
const MAX_ZOOM: f32 = 32.0;

/// Zoom, pan and paper rotation around the canvas centre.
#[derive(Clone, Debug)]
pub struct View {
    pub zoom: f32,
    pub pan: Vec2,
    /// Paper rotation in radians, like rotating the canvas in SAI / Clip Studio Paint.
    pub rotate: f32,
    /// Mirrors the view horizontally for proportion checks. No pixel is touched.
    pub flip: bool,
}

impl Default for View {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            pan: Vec2::ZERO,
            rotate: 0.0,
            flip: false,
        }
    }
}

/// Folds an angle into (-PI, PI], the range the status bar's degree field shows.
fn wrap_angle(angle: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (angle + PI).rem_euclid(TAU) - PI
}

fn rot(v: Vec2, angle: f32) -> Vec2 {
    let (s, c) = angle.sin_cos();
    Vec2::new(v.x * c - v.y * s, v.x * s + v.y * c)
}

impl View {
    fn center(&self, viewport: Rect) -> Pos2 {
        viewport.center() + self.pan
    }

    pub fn canvas_to_screen(&self, viewport: Rect, canvas: Vec2, p: Pos2) -> Pos2 {
        let c = canvas * 0.5;
        self.center(viewport) + self.mirror(rot((p.to_vec2() - c) * self.zoom, self.rotate))
    }

    pub fn screen_to_canvas(&self, viewport: Rect, canvas: Vec2, p: Pos2) -> Pos2 {
        let c = canvas * 0.5;
        let offset = rot(self.mirror(p - self.center(viewport)), -self.rotate) / self.zoom;
        (offset + c).to_pos2()
    }

    /// Mirrors a screen-space offset around the view centre. The mirror is its own inverse.
    fn mirror(&self, v: Vec2) -> Vec2 {
        if self.flip { Vec2::new(-v.x, v.y) } else { v }
    }

    /// Zooms by `factor` while keeping the canvas point under `anchor` fixed on screen.
    pub fn zoom_at(&mut self, viewport: Rect, canvas: Vec2, anchor: Pos2, factor: f32) {
        let before = self.screen_to_canvas(viewport, canvas, anchor);
        self.zoom = (self.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        let c = canvas * 0.5;
        let offset = self.mirror(rot((before.to_vec2() - c) * self.zoom, self.rotate));
        self.pan = anchor - viewport.center() - offset;
    }

    /// Turns the paper by the angle the pointer swept around the view centre.
    pub fn turn(&mut self, viewport: Rect, from: Pos2, to: Pos2) {
        let centre = self.center(viewport);
        let (a, b) = (from - centre, to - centre);
        if a.length() < 6.0 || b.length() < 6.0 {
            return;
        }
        let sweep = b.angle() - a.angle();
        // A mirrored view turns the other way on screen, so the paper still follows the pointer.
        let sweep = if self.flip { -sweep } else { sweep };
        self.rotate = wrap_angle(self.rotate + sweep);
    }

    pub fn fit(&mut self, viewport: Rect, canvas: Vec2) {
        if viewport.width() < 8.0 || viewport.height() < 8.0 || canvas.x <= 0.0 || canvas.y <= 0.0 {
            return;
        }
        let margin = 0.9;
        let z = (viewport.width() / canvas.x).min(viewport.height() / canvas.y) * margin;
        self.zoom = z.clamp(MIN_ZOOM, MAX_ZOOM);
        self.pan = Vec2::ZERO;
        self.rotate = 0.0;
    }

    /// Canvas-space AABB of the viewport.
    fn visible_canvas_rect(&self, viewport: Rect, canvas: Vec2) -> Rect {
        let corners = [
            viewport.left_top(),
            viewport.right_top(),
            viewport.right_bottom(),
            viewport.left_bottom(),
        ];
        let mut min = Vec2::splat(f32::INFINITY);
        let mut max = Vec2::splat(f32::NEG_INFINITY);
        for corner in corners {
            let p = self.screen_to_canvas(viewport, canvas, corner);
            min.x = min.x.min(p.x);
            min.y = min.y.min(p.y);
            max.x = max.x.max(p.x);
            max.y = max.y.max(p.y);
        }
        Rect::from_min_max(min.to_pos2(), max.to_pos2())
    }
}

/// Tiles that need to be on the GPU for this viewport.
pub fn visible_tiles(view: &View, viewport: Rect, doc_w: u32, doc_h: u32) -> Vec<TileCoord> {
    let canvas = Vec2::new(doc_w as f32, doc_h as f32);
    let area = view.visible_canvas_rect(viewport, canvas);
    let tile = TILE_SIZE as f32;
    let max_tx = doc_w.saturating_sub(1) as i32 / TILE_SIZE as i32;
    let max_ty = doc_h.saturating_sub(1) as i32 / TILE_SIZE as i32;
    let tx0 = (area.min.x / tile).floor() as i32;
    let ty0 = (area.min.y / tile).floor() as i32;
    let tx1 = (area.max.x / tile).floor() as i32;
    let ty1 = (area.max.y / tile).floor() as i32;

    let mut out = Vec::new();
    for ty in ty0.max(0)..=ty1.min(max_ty) {
        for tx in tx0.max(0)..=tx1.min(max_tx) {
            out.push(TileCoord::new(tx, ty));
            if out.len() >= 4096 {
                return out;
            }
        }
    }
    out
}

fn checker(x: u32, y: u32) -> [u8; 3] {
    let light = ((x / 12) + (y / 12)).is_multiple_of(2);
    if light {
        [0x2C, 0x2F, 0x35]
    } else {
        [0x23, 0x25, 0x2A]
    }
}

/// Composites one unpremultiplied source pixel over an opaque destination pixel.
fn blend_over(dst: [u8; 4], src: [u8; 4]) -> [u8; 4] {
    match src[3] {
        255 => src,
        0 => dst,
        a => {
            let a = a as u32;
            let mix = |s: u8, d: u8| ((s as u32 * a + d as u32 * (255 - a)) / 255) as u8;
            [
                mix(src[0], dst[0]),
                mix(src[1], dst[1]),
                mix(src[2], dst[2]),
                255,
            ]
        }
    }
}

/// One document-sized RGBA texture with the checkerboard baked in. The engine tracks which tiles
/// still hold stale pixels, so a stroke uploads only the rectangles it touched.
pub struct CanvasTextures {
    handle: Option<TextureHandle>,
    buffer: Vec<u8>,
    dims: (u32, u32),
    cache: FilterLayerCache,
    veil: Option<TextureHandle>,
    veil_revision: u64,
}

impl Default for CanvasTextures {
    fn default() -> Self {
        Self::new()
    }
}

impl CanvasTextures {
    pub fn new() -> Self {
        Self {
            handle: None,
            buffer: Vec::new(),
            dims: (0, 0),
            cache: FilterLayerCache::new(),
            veil: None,
            veil_revision: 0,
        }
    }

    /// Drops all cached pixel and GPU state, e.g. after opening another document.
    pub fn reset(&mut self) {
        self.handle = None;
        self.buffer.clear();
        self.dims = (0, 0);
        self.cache = FilterLayerCache::new();
        self.veil = None;
        self.veil_revision = 0;
    }

    pub fn handle(&self) -> Option<&TextureHandle> {
        self.handle.as_ref()
    }

    /// The quick-mask rubylith: red where the mask does not select, rebuilt at quarter
    /// resolution whenever the mask changes.
    pub fn sync_quick_mask(&mut self, ctx: &egui::Context, doc: &CanvasDoc) {
        if !doc.quick_mask_active || doc.selection.is_empty() {
            self.veil = None;
            return;
        }
        if self.veil.is_some() && self.veil_revision == doc.selection.revision() {
            return;
        }
        const STEP: u32 = 4;
        let w = (doc.width / STEP).max(1);
        let h = (doc.height / STEP).max(1);
        let mut pixels = Vec::with_capacity((w * h) as usize);
        for y in 0..h {
            for x in 0..w {
                let selected = doc.selection.sample((x * STEP) as i32, (y * STEP) as i32);
                pixels.push(Color32::from_rgba_unmultiplied(
                    0xE0,
                    0x36,
                    0x3C,
                    255 - selected,
                ));
            }
        }
        let image = ColorImage::new([w as usize, h as usize], pixels);
        match &mut self.veil {
            Some(handle) => handle.set(image, TextureOptions::LINEAR),
            None => {
                self.veil =
                    Some(ctx.load_texture("inkbear_quick_mask", image, TextureOptions::LINEAR));
            }
        }
        self.veil_revision = doc.selection.revision();
    }

    pub fn veil(&self) -> Option<&TextureHandle> {
        self.veil.as_ref()
    }

    fn reset_buffer(&mut self, width: u32, height: u32) {
        self.dims = (width, height);
        let mut buffer = vec![0u8; width as usize * height as usize * 4];
        let (pixels, _) = buffer.as_chunks_mut::<4>();
        for (i, pixel) in pixels.iter_mut().enumerate() {
            let x = (i % width as usize) as u32;
            let y = (i / width as usize) as u32;
            let [r, g, b] = checker(x, y);
            pixel.copy_from_slice(&[r, g, b, 255]);
        }
        self.buffer = buffer;
        self.handle = None;
    }

    /// Composites the tiles the engine reports as dirty and uploads them.
    pub fn sync(&mut self, ctx: &egui::Context, doc: &mut CanvasDoc, visible: &[TileCoord]) {
        if self.dims != (doc.width, doc.height) {
            self.reset_buffer(doc.width, doc.height);
            // A rebuilt buffer holds only the checkerboard, so every visible tile is stale.
            doc.dirty.mark_full();
        }

        let dirty = doc.dirty.take_for_tiles(visible, doc.width, doc.height);
        if dirty.is_empty() {
            return;
        }

        let results = composite_tiles_parallel_with_cache(doc, &dirty, &self.cache);
        let stride = doc.width as usize;
        let mut patches = Vec::with_capacity(results.len());
        for (coord, local, bytes) in results {
            let (ox, oy) = coord.pixel_origin();
            let (dst_x, dst_y) = ((ox + local.x) as usize, (oy + local.y) as usize);
            let (w, h) = (local.w as usize, local.h as usize);
            let mut patch = Vec::with_capacity(w * h * 4);
            for row in 0..h {
                for col in 0..w {
                    let s = (row * w + col) * 4;
                    let d = ((dst_y + row) * stride + dst_x + col) * 4;
                    let pixel = blend_over(
                        [self.buffer[d], self.buffer[d + 1], self.buffer[d + 2], 255],
                        [bytes[s], bytes[s + 1], bytes[s + 2], bytes[s + 3]],
                    );
                    self.buffer[d..d + 4].copy_from_slice(&pixel);
                    patch.extend_from_slice(&pixel);
                }
            }
            patches.push((dst_x, dst_y, w, h, patch));
        }

        match &mut self.handle {
            // First sync of a document: the buffer already holds every patch, so send it whole.
            None => {
                let image = ColorImage::from_rgba_unmultiplied(
                    [doc.width as usize, doc.height as usize],
                    &self.buffer,
                );
                self.handle =
                    Some(ctx.load_texture("inkbear_canvas", image, TextureOptions::LINEAR));
            }
            Some(handle) => {
                for (x, y, w, h, patch) in patches {
                    let image = ColorImage::from_rgba_unmultiplied([w, h], &patch);
                    handle.set_partial([x, y], image, TextureOptions::LINEAR);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use editor_core::ColorRgba8;
    use egui::{pos2, vec2};

    fn viewport() -> Rect {
        Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0))
    }

    #[test]
    fn screen_and_canvas_roundtrip_with_rotation() {
        let view = View {
            zoom: 2.5,
            pan: vec2(13.0, -7.0),
            rotate: 0.7,
            flip: false,
        };
        let canvas = vec2(1024.0, 768.0);
        let p = pos2(310.0, 220.0);
        let s = view.canvas_to_screen(viewport(), canvas, p);
        let back = view.screen_to_canvas(viewport(), canvas, s);
        assert!((back.x - p.x).abs() < 1e-3, "{back:?}");
        assert!((back.y - p.y).abs() < 1e-3, "{back:?}");
    }

    #[test]
    fn zoom_keeps_the_anchor_fixed() {
        let canvas = vec2(1000.0, 1000.0);
        let mut view = View::default();
        let anchor = pos2(500.0, 300.0);
        let before = view.screen_to_canvas(viewport(), canvas, anchor);
        view.zoom_at(viewport(), canvas, anchor, 1.8);
        let after = view.screen_to_canvas(viewport(), canvas, anchor);
        assert!((before.x - after.x).abs() < 0.01);
        assert!((before.y - after.y).abs() < 0.01);
    }

    #[test]
    fn fit_centres_and_clears_rotation() {
        let mut view = View {
            zoom: 9.0,
            pan: vec2(400.0, 400.0),
            rotate: 1.0,
            flip: false,
        };
        view.fit(viewport(), vec2(1600.0, 1200.0));
        assert!(view.zoom > 0.0 && view.zoom < 1.0);
        assert_eq!(view.pan, Vec2::ZERO);
        assert_eq!(view.rotate, 0.0);
    }

    #[test]
    fn visible_tiles_cover_the_viewport_and_stay_inside_the_document() {
        let view = View::default();
        let tiles = visible_tiles(&view, viewport(), 1000, 700);
        assert!(tiles.contains(&TileCoord::new(0, 0)));
        assert!(tiles.contains(&TileCoord::new(3, 2)));
        assert!(
            tiles
                .iter()
                .all(|t| t.tx >= 0 && t.ty >= 0 && t.tx <= 3 && t.ty <= 2)
        );
    }

    #[test]
    fn visible_tiles_clamp_when_the_canvas_is_smaller_than_a_tile() {
        let view = View::default();
        let tiles = visible_tiles(&view, viewport(), 40, 30);
        assert_eq!(tiles, vec![TileCoord::new(0, 0)]);
    }

    #[test]
    fn flipped_view_roundtrips_and_mirrors_the_horizontal_axis() {
        let mut view = View {
            zoom: 2.0,
            pan: vec2(5.0, -3.0),
            rotate: 0.4,
            flip: true,
        };
        let canvas = vec2(200.0, 100.0);
        let p = pos2(30.0, 20.0);
        let screen = view.canvas_to_screen(viewport(), canvas, p);
        let back = view.screen_to_canvas(viewport(), canvas, screen);
        assert!((back.x - p.x).abs() < 1e-3, "{back:?}");
        assert!((back.y - p.y).abs() < 1e-3, "{back:?}");

        // The right half of the paper is drawn on the left of the viewport.
        view.rotate = 0.0;
        view.pan = Vec2::ZERO;
        let right = view.canvas_to_screen(viewport(), canvas, pos2(180.0, 50.0));
        assert!(right.x < viewport().center().x, "{right:?}");
    }

    #[test]
    fn turning_follows_the_pointer_sweep() {
        let mut view = View::default();
        let centre = viewport().center();
        view.turn(
            viewport(),
            centre + vec2(100.0, 0.0),
            centre + vec2(0.0, 100.0),
        );
        assert!((view.rotate - std::f32::consts::FRAC_PI_2).abs() < 1e-4);
    }

    #[test]
    fn blend_over_keeps_the_destination_for_transparent_pixels() {
        let checkerboard = [0x2C, 0x2F, 0x35, 255];
        assert_eq!(blend_over(checkerboard, [0, 0, 0, 0]), checkerboard);
        assert_eq!(blend_over(checkerboard, [1, 2, 3, 255]), [1, 2, 3, 255]);
        assert_eq!(
            blend_over([0, 0, 0, 255], [255, 255, 255, 128]),
            [128, 128, 128, 255]
        );
    }

    #[test]
    fn sync_composites_the_paper_over_the_checkerboard() {
        let ctx = egui::Context::default();
        let mut doc = CanvasDoc::new_blank("t", 64, 64, Some(ColorRgba8::WHITE));
        let mut textures = CanvasTextures::new();
        textures.sync(&ctx, &mut doc, &[TileCoord::new(0, 0)]);
        assert_eq!(&textures.buffer[0..4], &[255, 255, 255, 255]);
        assert!(textures.handle().is_some());
    }
}
