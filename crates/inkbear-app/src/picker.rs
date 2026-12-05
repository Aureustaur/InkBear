//! HSV colour picker: saturation/value field, hue strip, hex + RGB entry.

use egui::{
    Color32, Rect, Sense, Stroke, StrokeKind, TextureHandle, TextureOptions, Ui, pos2, vec2,
};

use crate::theme;

/// Hue (0..1) to the fully saturated, fully bright RGB triple.
fn hue_to_rgb(h: f32) -> [u8; 3] {
    let h = h.rem_euclid(1.0) * 6.0;
    let i = h.floor() as i32;
    let f = h - i as f32;
    let q = 1.0 - f;
    let (r, g, b) = match i % 6 {
        0 => (1.0, f, 0.0),
        1 => (q, 1.0, 0.0),
        2 => (0.0, 1.0, f),
        3 => (0.0, q, 1.0),
        4 => (f, 0.0, 1.0),
        _ => (1.0, 0.0, q),
    };
    [(r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8]
}

pub struct ColorPicker {
    /// Hue, saturation and value in sRGB terms: the same numbers the field is painted with.
    h: f32,
    s: f32,
    v: f32,
    sv_tex: Option<TextureHandle>,
    sv_hue: f32,
    hue_tex: Option<TextureHandle>,
    hex: String,
    hex_dirty: bool,
}

impl Default for ColorPicker {
    fn default() -> Self {
        Self {
            h: 0.0,
            s: 0.0,
            v: 0x12 as f32 / 255.0,
            sv_tex: None,
            sv_hue: -1.0,
            hue_tex: None,
            hex: "#121212".to_string(),
            hex_dirty: false,
        }
    }
}

const SV_SIZE: usize = 96;

/// sRGB HSV to sRGB bytes. The field, the swatch and the painted colour all use this, so a colour
/// picked off the field is the colour that ends up in the hex box and on the canvas.
fn hsv_to_rgb(h: f32, s: f32, v: f32) -> [u8; 3] {
    let [r, g, b] = hue_to_rgb(h);
    let mix = |c: u8| -> u8 {
        let pure = c as f32;
        let white = 255.0;
        (((1.0 - s) * white + s * pure) * v)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    [mix(r), mix(g), mix(b)]
}

fn hsv_pixel(h: f32, s: f32, v: f32) -> Color32 {
    let [r, g, b] = hsv_to_rgb(h, s, v);
    Color32::from_rgb(r, g, b)
}

impl ColorPicker {
    pub fn color(&self) -> Color32 {
        let [r, g, b] = self.rgb();
        Color32::from_rgb(r, g, b)
    }

    pub fn rgb(&self) -> [u8; 3] {
        hsv_to_rgb(self.h, self.s, self.v)
    }

    pub fn set_color(&mut self, color: Color32) {
        let r = color.r() as f32 / 255.0;
        let g = color.g() as f32 / 255.0;
        let b = color.b() as f32 / 255.0;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;
        self.v = max;
        self.s = if max > 0.0 { delta / max } else { 0.0 };
        if delta > 0.0 {
            let h = if max == r {
                (g - b) / delta
            } else if max == g {
                (b - r) / delta + 2.0
            } else {
                (r - g) / delta + 4.0
            };
            self.h = (h / 6.0).rem_euclid(1.0);
        }
        self.hex_dirty = true;
    }

    fn ensure_sv(&mut self, ctx: &egui::Context) {
        if self.sv_tex.is_some() && (self.sv_hue - self.h).abs() < 1e-4 {
            return;
        }
        let mut pixels = Vec::with_capacity(SV_SIZE * SV_SIZE);
        for y in 0..SV_SIZE {
            let v = 1.0 - (y as f32 / (SV_SIZE - 1) as f32);
            for x in 0..SV_SIZE {
                let s = x as f32 / (SV_SIZE - 1) as f32;
                pixels.push(hsv_pixel(self.h, s, v));
            }
        }
        let img = egui::ColorImage::new([SV_SIZE, SV_SIZE], pixels);
        match &mut self.sv_tex {
            Some(t) => t.set(img, TextureOptions::LINEAR),
            None => {
                self.sv_tex = Some(ctx.load_texture("sv_field", img, TextureOptions::LINEAR));
            }
        }
        self.sv_hue = self.h;
    }

    fn ensure_hue(&mut self, ctx: &egui::Context) {
        if self.hue_tex.is_some() {
            return;
        }
        let n = 96;
        let mut pixels = Vec::with_capacity(n);
        for i in 0..n {
            pixels.push(hsv_pixel(i as f32 / (n - 1) as f32, 1.0, 1.0));
        }
        let img = egui::ColorImage::new([n, 1], pixels);
        self.hue_tex = Some(ctx.load_texture("hue_strip", img, TextureOptions::LINEAR));
    }

    fn sync_hex(&mut self) {
        let [r, g, b] = self.rgb();
        self.hex = format!("#{r:02X}{g:02X}{b:02X}");
        self.hex_dirty = false;
    }

    pub fn ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.ensure_sv(&ctx);
        self.ensure_hue(&ctx);
        if self.hex_dirty {
            self.sync_hex();
        }

        let w = ui.available_width();
        let sv_h = (w * 0.6).clamp(80.0, 170.0);
        let (rect, resp) = ui.allocate_exact_size(vec2(w, sv_h), Sense::click_and_drag());
        if let Some(tex) = &self.sv_tex {
            ui.painter().image(
                tex.id(),
                rect,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        ui.painter()
            .rect_stroke(rect, 3.0, Stroke::new(1.0, theme::LINE), StrokeKind::Inside);
        if resp.is_pointer_button_down_on()
            && let Some(pos) = resp.interact_pointer_pos()
        {
            self.s = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
            self.v = 1.0 - ((pos.y - rect.top()) / rect.height()).clamp(0.0, 1.0);
            self.hex_dirty = true;
        }
        // Keep the ring inside the field, so a saturation of zero still shows a complete marker.
        let ring = 5.0;
        let marker = pos2(
            (rect.left() + self.s * rect.width())
                .clamp(rect.left() + ring + 1.0, rect.right() - ring - 1.0),
            (rect.top() + (1.0 - self.v) * rect.height())
                .clamp(rect.top() + ring + 1.0, rect.bottom() - ring - 1.0),
        );
        ui.painter()
            .circle_stroke(marker, ring, Stroke::new(1.6, Color32::WHITE));
        ui.painter().circle_stroke(
            marker,
            ring + 1.6,
            Stroke::new(1.0, Color32::from_black_alpha(140)),
        );

        ui.add_space(4.0);
        let (hrect, hresp) = ui.allocate_exact_size(vec2(w, 13.0), Sense::click_and_drag());
        if let Some(tex) = &self.hue_tex {
            ui.painter().image(
                tex.id(),
                hrect,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        ui.painter().rect_stroke(
            hrect,
            3.0,
            Stroke::new(1.0, theme::LINE),
            StrokeKind::Inside,
        );
        if hresp.is_pointer_button_down_on()
            && let Some(pos) = hresp.interact_pointer_pos()
        {
            self.h = ((pos.x - hrect.left()) / hrect.width()).clamp(0.0, 1.0);
            self.hex_dirty = true;
        }
        let hx = hrect.left() + self.h * hrect.width();
        ui.painter().line_segment(
            [pos2(hx, hrect.top() - 1.0), pos2(hx, hrect.bottom() + 1.0)],
            Stroke::new(2.0, Color32::WHITE),
        );

        ui.add_space(5.0);
        ui.horizontal(|ui| {
            let (swatch, _) = ui.allocate_exact_size(vec2(26.0, 20.0), Sense::hover());
            ui.painter().rect_filled(swatch, 4.0, self.color());
            ui.painter().rect_stroke(
                swatch,
                4.0,
                Stroke::new(1.0, theme::LINE),
                StrokeKind::Inside,
            );
            let resp = ui.add(
                egui::TextEdit::singleline(&mut self.hex)
                    .desired_width(64.0)
                    .char_limit(7),
            );
            if resp.changed() {
                let text = self.hex.trim().trim_start_matches('#');
                if text.len() == 6
                    && let Ok(v) = u32::from_str_radix(text, 16)
                {
                    let c = Color32::from_rgb(
                        ((v >> 16) & 0xFF) as u8,
                        ((v >> 8) & 0xFF) as u8,
                        (v & 0xFF) as u8,
                    );
                    self.set_color(c);
                }
            }
        });

        // R / G / B sliders kept compact.
        let [mut r, mut g, mut b] = self.rgb();
        let mut changed = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            changed |= ui
                .add(
                    egui::DragValue::new(&mut r)
                        .range(0..=255)
                        .speed(1.0)
                        .prefix("R "),
                )
                .changed();
            changed |= ui
                .add(
                    egui::DragValue::new(&mut g)
                        .range(0..=255)
                        .speed(1.0)
                        .prefix("G "),
                )
                .changed();
            changed |= ui
                .add(
                    egui::DragValue::new(&mut b)
                        .range(0..=255)
                        .speed(1.0)
                        .prefix("B "),
                )
                .changed();
        });
        if changed {
            self.set_color(Color32::from_rgb(r, g, b));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_colour_matches_its_hex_label() {
        let picker = ColorPicker::default();
        assert_eq!(picker.rgb(), [0x12, 0x12, 0x12]);
        assert_eq!(picker.hex, "#121212");
    }

    #[test]
    fn colours_survive_a_round_trip_through_the_picker() {
        for rgb in [
            [0x00, 0x00, 0x00],
            [0xFF, 0xFF, 0xFF],
            [0x40, 0x80, 0xC0],
            [0xB4, 0x3F, 0x4A],
        ] {
            let mut picker = ColorPicker::default();
            picker.set_color(Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
            assert_eq!(picker.rgb(), rgb, "round trip for {rgb:?}");
        }
    }
}
