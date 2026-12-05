//! Hand-drawn vector icons — the app ships no image assets.

use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2, pos2};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Brush,
    Eraser,
    Bucket,
    Dropper,
    Marquee,
    Lasso,
    Wand,
    Smudge,
    Gradient,
    Hand,
    Plus,
    Copy,
    Trash,
    Merge,
    Eye,
    EyeOff,
    Up,
    Down,
    Undo,
    Redo,
    Fit,
    Rotate,
}

pub fn paint(painter: &Painter, rect: Rect, icon: Icon, color: Color32, width: f32) {
    let p = |x: f32, y: f32| -> Pos2 { rect.min + Vec2::new(rect.width() * x, rect.height() * y) };
    let s = Stroke::new(width, color);
    let thin = Stroke::new((width * 0.85).max(0.8), color);
    let line = |pts: Vec<Pos2>, stroke: Stroke| {
        painter.add(Shape::line(pts, stroke));
    };
    let closed = |pts: Vec<Pos2>| {
        painter.add(Shape::closed_line(pts, s));
    };
    let fill = |pts: Vec<Pos2>| {
        painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
    };
    let r = rect.width();

    match icon {
        Icon::Brush => {
            line(
                vec![p(0.18, 0.84), p(0.6, 0.42)],
                Stroke::new((width * 1.7).max(1.4), color),
            );
            fill(vec![
                p(0.56, 0.36),
                p(0.76, 0.12),
                p(0.94, 0.3),
                p(0.7, 0.5),
            ]);
            line(vec![p(0.7, 0.5), p(0.6, 0.66)], thin);
        }
        Icon::Eraser => {
            closed(vec![
                p(0.24, 0.6),
                p(0.54, 0.24),
                p(0.86, 0.48),
                p(0.56, 0.84),
            ]);
            line(vec![p(0.39, 0.42), p(0.7, 0.66)], thin);
        }
        Icon::Bucket => {
            closed(vec![
                p(0.24, 0.36),
                p(0.68, 0.36),
                p(0.62, 0.88),
                p(0.3, 0.88),
            ]);
            line(
                vec![p(0.3, 0.36), p(0.39, 0.18), p(0.55, 0.18), p(0.62, 0.36)],
                thin,
            );
            fill(vec![p(0.84, 0.4), p(0.92, 0.58), p(0.76, 0.58)]);
        }
        Icon::Dropper => {
            line(
                vec![p(0.16, 0.86), p(0.56, 0.46)],
                Stroke::new((width * 1.2).max(1.0), color),
            );
            painter.circle_stroke(p(0.68, 0.3), r * 0.16, s);
            line(vec![p(0.56, 0.46), p(0.64, 0.38)], thin);
            line(vec![p(0.12, 0.9), p(0.2, 0.82)], thin);
        }
        Icon::Marquee => {
            let r = Rect::from_min_max(p(0.1, 0.16), p(0.9, 0.84));
            let sides = [
                (r.left_top(), r.right_top()),
                (r.right_top(), r.right_bottom()),
                (r.right_bottom(), r.left_bottom()),
                (r.left_bottom(), r.left_top()),
            ];
            for (a, b) in sides {
                for i in 0..3 {
                    let t0 = i as f32 / 3.0 + 0.02;
                    let t1 = t0 + 0.24;
                    line(vec![a + (b - a) * t0, a + (b - a) * t1], thin);
                }
            }
        }
        Icon::Lasso => {
            let mut pts = Vec::new();
            for i in 0..=20 {
                let t = i as f32 / 20.0;
                let a = std::f32::consts::TAU * t;
                pts.push(pos2(
                    rect.center().x + r * 0.3 * a.cos(),
                    rect.center().y - r * 0.1 + r * 0.22 * a.sin(),
                ));
            }
            line(pts, s);
            line(vec![p(0.38, 0.66), p(0.16, 0.9)], thin);
        }
        Icon::Wand => {
            line(vec![p(0.18, 0.86), p(0.66, 0.38)], s);
            line(vec![p(0.72, 0.1), p(0.72, 0.3)], thin);
            line(vec![p(0.62, 0.2), p(0.82, 0.2)], thin);
            line(vec![p(0.86, 0.44), p(0.86, 0.6)], thin);
            line(vec![p(0.78, 0.52), p(0.94, 0.52)], thin);
        }
        Icon::Smudge => {
            line(vec![p(0.16, 0.72), p(0.58, 0.42)], s);
            line(vec![p(0.28, 0.88), p(0.78, 0.62)], thin);
            line(vec![p(0.44, 0.98), p(0.9, 0.82)], thin);
            painter.circle_stroke(p(0.7, 0.28), r * 0.14, thin);
        }
        Icon::Gradient => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.14, 0.2), p(0.86, 0.8)),
                2.0,
                thin,
                egui::StrokeKind::Inside,
            );
            fill(vec![p(0.14, 0.8), p(0.86, 0.8), p(0.86, 0.2)]);
            line(vec![p(0.2, 0.7), p(0.62, 0.28)], thin);
        }
        Icon::Hand => {
            closed(vec![
                p(0.28, 0.88),
                p(0.18, 0.58),
                p(0.28, 0.5),
                p(0.38, 0.64),
                p(0.34, 0.26),
                p(0.46, 0.24),
                p(0.5, 0.62),
                p(0.52, 0.2),
                p(0.64, 0.2),
                p(0.66, 0.62),
                p(0.7, 0.34),
                p(0.8, 0.38),
                p(0.82, 0.66),
                p(0.76, 0.88),
            ]);
        }
        Icon::Plus => {
            line(vec![p(0.5, 0.2), p(0.5, 0.8)], s);
            line(vec![p(0.2, 0.5), p(0.8, 0.5)], s);
        }
        Icon::Copy => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.14, 0.16), p(0.62, 0.64)),
                2.0,
                thin,
                egui::StrokeKind::Inside,
            );
            painter.rect_stroke(
                Rect::from_min_max(p(0.38, 0.38), p(0.86, 0.86)),
                2.0,
                s,
                egui::StrokeKind::Inside,
            );
        }
        Icon::Trash => {
            line(vec![p(0.16, 0.28), p(0.84, 0.28)], s);
            line(
                vec![p(0.4, 0.28), p(0.42, 0.16), p(0.58, 0.16), p(0.6, 0.28)],
                thin,
            );
            closed(vec![
                p(0.26, 0.28),
                p(0.32, 0.88),
                p(0.68, 0.88),
                p(0.74, 0.28),
            ]);
            line(vec![p(0.44, 0.42), p(0.46, 0.74)], thin);
            line(vec![p(0.58, 0.42), p(0.56, 0.74)], thin);
        }
        Icon::Merge => {
            line(vec![p(0.5, 0.14), p(0.5, 0.6)], s);
            line(vec![p(0.32, 0.44), p(0.5, 0.62), p(0.68, 0.44)], s);
            line(vec![p(0.2, 0.84), p(0.8, 0.84)], thin);
        }
        Icon::Eye => {
            closed(vec![
                p(0.1, 0.5),
                p(0.32, 0.24),
                p(0.68, 0.24),
                p(0.9, 0.5),
                p(0.68, 0.76),
                p(0.32, 0.76),
            ]);
            painter.circle_stroke(p(0.5, 0.5), r * 0.13, s);
        }
        Icon::EyeOff => {
            closed(vec![
                p(0.1, 0.5),
                p(0.32, 0.3),
                p(0.68, 0.3),
                p(0.9, 0.5),
                p(0.68, 0.7),
                p(0.32, 0.7),
            ]);
            line(vec![p(0.16, 0.84), p(0.84, 0.16)], s);
        }
        Icon::Up => {
            line(vec![p(0.24, 0.62), p(0.5, 0.36), p(0.76, 0.62)], s);
        }
        Icon::Down => {
            line(vec![p(0.24, 0.38), p(0.5, 0.64), p(0.76, 0.38)], s);
        }
        Icon::Undo => {
            let mut pts = Vec::new();
            for i in 0..=14 {
                let t = i as f32 / 14.0;
                let a = std::f32::consts::PI * (0.05 + 0.95 * t);
                pts.push(pos2(
                    rect.center().x + r * 0.38 * a.cos(),
                    rect.center().y + r * 0.3 * a.sin() - r * 0.06,
                ));
            }
            line(pts, s);
            line(vec![p(0.12, 0.48), p(0.12, 0.24), p(0.34, 0.28)], s);
        }
        Icon::Redo => {
            let mut pts = Vec::new();
            for i in 0..=14 {
                let t = i as f32 / 14.0;
                let a = std::f32::consts::PI * (0.05 + 0.95 * t);
                pts.push(pos2(
                    rect.center().x + r * 0.38 * a.cos(),
                    rect.center().y + r * 0.3 * a.sin() - r * 0.06,
                ));
            }
            line(pts.into_iter().rev().collect(), s);
            line(vec![p(0.88, 0.48), p(0.88, 0.24), p(0.66, 0.28)], s);
        }
        Icon::Fit => {
            line(vec![p(0.16, 0.36), p(0.16, 0.16), p(0.36, 0.16)], s);
            line(vec![p(0.64, 0.16), p(0.84, 0.16), p(0.84, 0.36)], s);
            line(vec![p(0.84, 0.64), p(0.84, 0.84), p(0.64, 0.84)], s);
            line(vec![p(0.36, 0.84), p(0.16, 0.84), p(0.16, 0.64)], s);
        }
        Icon::Rotate => {
            let mut pts = Vec::new();
            for i in 0..=16 {
                let t = i as f32 / 16.0;
                let a = std::f32::consts::TAU * t - 0.6;
                pts.push(pos2(
                    rect.center().x + r * 0.33 * a.cos(),
                    rect.center().y + r * 0.33 * a.sin(),
                ));
            }
            line(pts, s);
            line(vec![p(0.66, 0.2), p(0.86, 0.28), p(0.7, 0.44)], s);
        }
    }
}

/// Hover tooltip + hit area helper for icon-only buttons.
pub struct IconButton {
    pub icon: Icon,
    pub selected: bool,
    pub tooltip: &'static str,
    pub size: f32,
}

impl IconButton {
    pub fn new(icon: Icon, tooltip: &'static str) -> Self {
        Self {
            icon,
            selected: false,
            tooltip,
            size: 28.0,
        }
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    pub fn show(self, ui: &mut egui::Ui) -> egui::Response {
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(self.size), egui::Sense::click());
        let bg = if self.selected {
            Some(crate::theme::ACCENT_SOFT)
        } else if resp.hovered() {
            Some(crate::theme::HOVER)
        } else {
            None
        };
        if let Some(bg) = bg {
            ui.painter().rect_filled(rect, 5.0, bg);
        }
        let fg = if self.selected {
            crate::theme::ACCENT
        } else if resp.hovered() {
            crate::theme::TEXT
        } else {
            crate::theme::TEXT_DIM
        };
        paint(
            ui.painter(),
            rect.shrink(self.size * 0.24),
            self.icon,
            fg,
            1.5,
        );
        resp.on_hover_text(self.tooltip)
    }
}
