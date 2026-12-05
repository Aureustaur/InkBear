//! Marquee, lasso and magic wand gestures, the marching-ants outline and the quick-mask veil.
//!
//! The mask itself lives in `editor_core::SelectionMask`; this module only turns pointer gestures
//! into document rectangles and polygons, and draws what the engine reports back.

use editor_core::{CanvasDoc, PixelRect, SelectionOp};
use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, TextureId, Vec2, pos2};

use crate::canvas::View;

const DASH: f32 = 5.0;

/// One in-progress selection gesture, in document space.
pub enum Drag {
    Marquee {
        start: Pos2,
        current: Pos2,
        op: SelectionOp,
    },
    Lasso {
        points: Vec<(f32, f32)>,
        op: SelectionOp,
    },
}

impl Drag {
    pub fn marquee(start: Pos2, op: SelectionOp) -> Self {
        Self::Marquee {
            start,
            current: start,
            op,
        }
    }

    pub fn lasso(start: Pos2, op: SelectionOp) -> Self {
        Self::Lasso {
            points: vec![(start.x, start.y)],
            op,
        }
    }

    /// Extends the gesture to `pos`, dropping lasso samples too close to the previous one.
    pub fn extend(&mut self, pos: Pos2) {
        match self {
            Self::Marquee { current, .. } => *current = pos,
            Self::Lasso { points, .. } => {
                let (lx, ly) = points.last().copied().unwrap_or((pos.x, pos.y));
                if (pos.x - lx).abs() + (pos.y - ly).abs() >= 2.0 {
                    points.push((pos.x, pos.y));
                }
            }
        }
    }
}

/// Shift adds, Alt subtracts, Ctrl intersects; otherwise the gesture replaces the selection.
pub fn op_for(shift: bool, alt: bool, ctrl: bool) -> SelectionOp {
    if shift {
        SelectionOp::Add
    } else if alt {
        SelectionOp::Subtract
    } else if ctrl {
        SelectionOp::Intersect
    } else {
        SelectionOp::Replace
    }
}

/// The document rectangle a marquee drag covers, whichever way it was dragged.
pub fn marquee_rect(a: Pos2, b: Pos2) -> PixelRect {
    let x0 = a.x.min(b.x).floor() as i32;
    let y0 = a.y.min(b.y).floor() as i32;
    let x1 = a.x.max(b.x).ceil() as i32;
    let y1 = a.y.max(b.y).ceil() as i32;
    PixelRect::new(x0, y0, (x1 - x0).max(0) as u32, (y1 - y0).max(0) as u32)
}

/// Screen-space corners of the paper, in the order the texture mesh expects them.
pub fn canvas_corners(view: &View, viewport: Rect, canvas: Vec2) -> [Pos2; 4] {
    [
        view.canvas_to_screen(viewport, canvas, pos2(0.0, 0.0)),
        view.canvas_to_screen(viewport, canvas, pos2(canvas.x, 0.0)),
        view.canvas_to_screen(viewport, canvas, pos2(canvas.x, canvas.y)),
        view.canvas_to_screen(viewport, canvas, pos2(0.0, canvas.y)),
    ]
}

/// Draws a document-sized texture (the paper, or the quick-mask veil) through the view transform.
pub fn draw_textured_quad(painter: &Painter, texture: TextureId, corners: [Pos2; 4]) {
    let mut mesh = egui::Mesh {
        texture_id: texture,
        ..Default::default()
    };
    let uvs = [
        pos2(0.0, 0.0),
        pos2(1.0, 0.0),
        pos2(1.0, 1.0),
        pos2(0.0, 1.0),
    ];
    for (i, corner) in corners.iter().enumerate() {
        mesh.vertices.push(egui::epaint::Vertex {
            pos: *corner,
            uv: uvs[i],
            color: Color32::WHITE,
        });
    }
    mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
    painter.add(Shape::mesh(mesh));
}

/// A black line under a marching white dash, so the outline reads on any painting.
fn dashed(painter: &Painter, from: Pos2, to: Pos2, phase: f32) {
    let delta = to - from;
    let len = delta.length();
    if len < 0.5 {
        return;
    }
    painter.line_segment([from, to], Stroke::new(1.0, Color32::from_black_alpha(170)));
    let unit = delta / len;
    let period = DASH * 2.0;
    let mut offset = -phase.rem_euclid(period);
    while offset < len {
        let a = offset.max(0.0);
        let b = (offset + DASH).min(len);
        if b > a {
            painter.line_segment(
                [from + unit * a, from + unit * b],
                Stroke::new(1.0, Color32::WHITE),
            );
        }
        offset += period;
    }
}

/// The animated outline of the active selection.
pub fn draw_ants(
    painter: &Painter,
    view: &View,
    viewport: Rect,
    canvas: Vec2,
    doc: &CanvasDoc,
    phase: f32,
) {
    for &(p0, p1) in doc.selection.contour_runs() {
        let a = view.canvas_to_screen(viewport, canvas, pos2(p0[0] as f32, p0[1] as f32));
        let b = view.canvas_to_screen(viewport, canvas, pos2(p1[0] as f32, p1[1] as f32));
        dashed(painter, a, b, phase);
    }
}

/// The rubber band of a gesture in progress.
pub fn draw_drag(painter: &Painter, view: &View, viewport: Rect, canvas: Vec2, drag: &Drag) {
    match drag {
        Drag::Marquee { start, current, .. } => {
            let a = view.canvas_to_screen(viewport, canvas, *start);
            let b = view.canvas_to_screen(viewport, canvas, *current);
            let rect = Rect::from_two_pos(a, b);
            let corners = [
                rect.left_top(),
                rect.right_top(),
                rect.right_bottom(),
                rect.left_bottom(),
            ];
            for i in 0..4 {
                dashed(painter, corners[i], corners[(i + 1) % 4], 0.0);
            }
        }
        Drag::Lasso { points, .. } => {
            if points.len() < 2 {
                return;
            }
            let path: Vec<Pos2> = points
                .iter()
                .map(|&(x, y)| view.canvas_to_screen(viewport, canvas, pos2(x, y)))
                .collect();
            painter.add(Shape::line(path, Stroke::new(1.0, Color32::WHITE)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modifiers_choose_the_selection_op() {
        assert_eq!(op_for(false, false, false), SelectionOp::Replace);
        assert_eq!(op_for(true, false, false), SelectionOp::Add);
        assert_eq!(op_for(true, true, false), SelectionOp::Add);
        assert_eq!(op_for(false, true, false), SelectionOp::Subtract);
        assert_eq!(op_for(false, false, true), SelectionOp::Intersect);
    }

    #[test]
    fn marquee_rect_normalises_the_drag_direction() {
        let forward = marquee_rect(pos2(10.4, 20.6), pos2(40.2, 60.9));
        let backward = marquee_rect(pos2(40.2, 60.9), pos2(10.4, 20.6));
        assert_eq!(
            (forward.x, forward.y, forward.w, forward.h),
            (backward.x, backward.y, backward.w, backward.h)
        );
        assert_eq!(
            (forward.x, forward.y, forward.w, forward.h),
            (10, 20, 31, 41)
        );
    }
}
