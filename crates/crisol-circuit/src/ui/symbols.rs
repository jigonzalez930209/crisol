//! Vector element symbols painted with [`egui::Painter`].
//!
//! Each symbol lives in an `80×40` local box with terminals at `(0, 20)` and `(80, 20)`,
//! matching [`crate::render::symbols`].

use std::f32::consts::PI;

use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, Vec2, pos2};

use crate::domain::ElementKind;

/// Canonical local symbol box width.
pub const SYMBOL_BOX_WIDTH: f32 = 80.0;
/// Canonical local symbol box height.
pub const SYMBOL_BOX_HEIGHT: f32 = 40.0;

/// Maps `(x, y)` in the `80×40` local symbol box into screen coordinates.
#[derive(Clone, Copy, Debug)]
struct SymbolTransform {
    origin: Pos2,
    scale_x: f32,
    scale_y: f32,
    stroke_scale: f32,
}

impl SymbolTransform {
    fn from_rect(rect: Rect) -> Self {
        let scale_x = rect.width() / SYMBOL_BOX_WIDTH;
        let scale_y = rect.height() / SYMBOL_BOX_HEIGHT;
        Self {
            origin: rect.min,
            scale_x,
            scale_y,
            stroke_scale: scale_x.min(scale_y),
        }
    }

    fn pt(&self, x: f32, y: f32) -> Pos2 {
        pos2(self.origin.x + x * self.scale_x, self.origin.y + y * self.scale_y)
    }

    fn stroke(&self, base_width: f32, color: Color32) -> Stroke {
        Stroke::new((base_width * self.stroke_scale).max(0.75), color)
    }

    fn line(&self, painter: &Painter, x1: f32, y1: f32, x2: f32, y2: f32, stroke: Stroke) {
        painter.line_segment([self.pt(x1, y1), self.pt(x2, y2)], stroke);
    }

    fn polyline(&self, painter: &Painter, pts: &[(f32, f32)], stroke: Stroke) {
        let points: Vec<Pos2> = pts.iter().map(|&(x, y)| self.pt(x, y)).collect();
        painter.add(egui::Shape::line(points, stroke));
    }

    fn top_elliptical_arc(&self, painter: &Painter, x_start: f32, x_end: f32, y_base: f32, ry: f32, stroke: Stroke) {
        let cx = (x_start + x_end) * 0.5;
        let rx = (x_end - x_start).abs() * 0.5;
        let steps = 16usize;
        let mut points = Vec::with_capacity(steps + 1);
        for i in 0..=steps {
            let theta = PI - (i as f32 / steps as f32) * PI;
            let px = cx + rx * theta.cos();
            let py = y_base - ry * theta.sin();
            points.push(self.pt(px, py));
        }
        painter.add(egui::Shape::line(points, stroke));
    }

    fn annotation(&self, painter: &Painter, x: f32, y: f32, text: &str, font_size: f32, color: Color32) {
        let size = (font_size * 0.65 * self.stroke_scale).max(6.0);
        painter.text(
            self.pt(x, y),
            Align2::CENTER_BOTTOM,
            text,
            FontId::proportional(size),
            color,
        );
    }
}

/// Paint an element's vector symbol inside `rect` using the `80×40` local coordinate space.
pub fn paint_element_symbol(
    painter: &Painter,
    rect: Rect,
    kind: ElementKind,
    color: Color32,
    stroke_width: f32,
    font_size: f32,
) {
    let tf = SymbolTransform::from_rect(rect);
    let s = tf.stroke(stroke_width, color);
    let sp = tf.stroke(stroke_width * 1.25, color);

    match kind {
        ElementKind::Resistor => {
            tf.polyline(
                painter,
                &[
                    (0.0, 20.0),
                    (12.0, 20.0),
                    (17.0, 8.0),
                    (23.0, 32.0),
                    (29.0, 8.0),
                    (35.0, 32.0),
                    (41.0, 8.0),
                    (47.0, 32.0),
                    (53.0, 8.0),
                    (59.0, 32.0),
                    (68.0, 20.0),
                    (80.0, 20.0),
                ],
                s,
            );
        }
        ElementKind::Capacitor => {
            tf.line(painter, 0.0, 20.0, 36.0, 20.0, s);
            tf.line(painter, 36.0, 6.0, 36.0, 34.0, sp);
            tf.line(painter, 44.0, 6.0, 44.0, 34.0, sp);
            tf.line(painter, 44.0, 20.0, 80.0, 20.0, s);
        }
        ElementKind::Inductor => {
            tf.line(painter, 0.0, 20.0, 12.0, 20.0, s);
            tf.top_elliptical_arc(painter, 12.0, 28.0, 20.0, 8.0, s);
            tf.top_elliptical_arc(painter, 28.0, 40.0, 20.0, 6.0, s);
            tf.top_elliptical_arc(painter, 40.0, 52.0, 20.0, 6.0, s);
            tf.top_elliptical_arc(painter, 52.0, 68.0, 20.0, 8.0, s);
            tf.line(painter, 68.0, 20.0, 80.0, 20.0, s);
        }
        ElementKind::Cpe => {
            tf.line(painter, 0.0, 20.0, 36.0, 20.0, s);
            tf.line(painter, 36.0, 6.0, 36.0, 34.0, sp);
            tf.line(painter, 44.0, 10.0, 40.0, 30.0, sp);
            tf.line(painter, 44.0, 20.0, 80.0, 20.0, s);
            tf.annotation(painter, 40.0, 6.0, "n", font_size, color);
        }
        ElementKind::WarburgInfinite => {
            tf.polyline(
                painter,
                &[
                    (0.0, 20.0),
                    (20.0, 20.0),
                    (20.0, 32.0),
                    (54.0, 10.0),
                    (54.0, 20.0),
                    (80.0, 20.0),
                ],
                s,
            );
        }
        ElementKind::WarburgShort => {
            tf.polyline(
                painter,
                &[
                    (0.0, 20.0),
                    (20.0, 20.0),
                    (20.0, 32.0),
                    (54.0, 10.0),
                    (54.0, 32.0),
                    (54.0, 20.0),
                    (80.0, 20.0),
                ],
                s,
            );
            tf.annotation(painter, 39.0, 40.0, "s", font_size, color);
        }
        ElementKind::WarburgOpen => {
            tf.polyline(
                painter,
                &[(0.0, 20.0), (20.0, 20.0), (20.0, 32.0), (54.0, 10.0), (62.0, 10.0)],
                s,
            );
            tf.line(painter, 46.0, 32.0, 62.0, 32.0, s);
            tf.line(painter, 54.0, 20.0, 80.0, 20.0, s);
            tf.annotation(painter, 39.0, 40.0, "o", font_size, color);
        }
        ElementKind::Gerischer => {
            tf.polyline(
                painter,
                &[
                    (0.0, 20.0),
                    (20.0, 20.0),
                    (20.0, 32.0),
                    (48.0, 12.0),
                    (58.0, 12.0),
                    (58.0, 20.0),
                    (80.0, 20.0),
                ],
                s,
            );
        }
        ElementKind::ParallelDiffusionWarburg => {
            tf.polyline(
                painter,
                &[
                    (0.0, 20.0),
                    (20.0, 20.0),
                    (20.0, 12.0),
                    (28.0, 12.0),
                    (54.0, 8.0),
                    (68.0, 12.0),
                    (68.0, 20.0),
                    (80.0, 20.0),
                ],
                s,
            );
            tf.polyline(
                painter,
                &[
                    (20.0, 20.0),
                    (20.0, 28.0),
                    (28.0, 28.0),
                    (54.0, 32.0),
                    (68.0, 28.0),
                    (68.0, 20.0),
                ],
                s,
            );
        }
        ElementKind::ColeCole => {
            tf.line(painter, 0.0, 20.0, 20.0, 20.0, s);
            tf.top_elliptical_arc(painter, 20.0, 60.0, 20.0, 14.0, s);
            tf.line(painter, 60.0, 20.0, 80.0, 20.0, s);
            tf.annotation(painter, 40.0, 38.0, "α", font_size, color);
        }
        ElementKind::HavriliakNegami => {
            tf.line(painter, 0.0, 20.0, 20.0, 20.0, s);
            tf.top_elliptical_arc(painter, 20.0, 60.0, 20.0, 14.0, s);
            tf.line(painter, 60.0, 20.0, 80.0, 20.0, s);
            tf.top_elliptical_arc(painter, 26.0, 54.0, 23.0, 8.0, s);
            tf.annotation(painter, 40.0, 38.0, "α,β", font_size, color);
        }
    }
}

/// Paint a compact icon of `kind` fitted inside `rect` (for pickers, toolbars, and equation chips).
pub fn paint_element_icon(painter: &Painter, rect: Rect, kind: ElementKind, color: Color32) {
    let target_aspect = SYMBOL_BOX_WIDTH / SYMBOL_BOX_HEIGHT;
    let fitted = if rect.width() / rect.height().max(1.0) > target_aspect {
        let w = rect.height() * target_aspect;
        Rect::from_center_size(rect.center(), Vec2::new(w, rect.height()))
    } else {
        let h = rect.width() / target_aspect;
        Rect::from_center_size(rect.center(), Vec2::new(rect.width(), h))
    };
    paint_element_symbol(painter, fitted, kind, color, 2.0, 12.0);
}

/// Paint a filled junction dot at `center`.
pub fn paint_junction_dot(painter: &Painter, center: Pos2, zoom: f32, color: Color32) {
    painter.circle_filled(center, (3.0 * zoom).max(1.5), color);
}

/// Paint the generic parallel glyph inside `rect`.
pub fn paint_parallel_symbol(painter: &Painter, rect: Rect, color: Color32, text_color: Color32, stroke_width: f32) {
    let tf = SymbolTransform::from_rect(rect);
    let s = tf.stroke(stroke_width, color);
    tf.line(painter, 0.0, 20.0, 16.0, 20.0, s);
    tf.line(painter, 16.0, 6.0, 16.0, 34.0, s);
    tf.line(painter, 16.0, 12.0, 64.0, 12.0, s);
    tf.line(painter, 16.0, 28.0, 64.0, 28.0, s);
    tf.line(painter, 64.0, 6.0, 64.0, 34.0, s);
    tf.line(painter, 64.0, 20.0, 80.0, 20.0, s);
    painter.text(
        tf.pt(40.0, 20.0),
        Align2::CENTER_CENTER,
        "∥",
        FontId::monospace((10.0 * tf.stroke_scale).max(6.0)),
        text_color,
    );
}

/// Paint the generic series glyph inside `rect`.
pub fn paint_series_symbol(painter: &Painter, rect: Rect, color: Color32, text_color: Color32, stroke_width: f32) {
    let tf = SymbolTransform::from_rect(rect);
    let s = tf.stroke(stroke_width, color);
    tf.line(painter, 0.0, 20.0, 80.0, 20.0, s);
    painter.text(
        tf.pt(40.0, 20.0),
        Align2::CENTER_CENTER,
        "—",
        FontId::monospace((10.0 * tf.stroke_scale).max(6.0)),
        text_color,
    );
}

/// Paint a compact inline icon for a series connection (`—●—`) inside `rect`.
pub fn paint_series_icon(painter: &Painter, rect: Rect, color: Color32) {
    let cy = rect.center().y;
    let stroke = Stroke::new(1.5, color);
    painter.line_segment([pos2(rect.min.x + 1.0, cy), pos2(rect.max.x - 1.0, cy)], stroke);
    let r = (rect.height() * 0.14).clamp(1.5, 2.5);
    painter.circle_filled(pos2(rect.center().x - rect.width() * 0.18, cy), r, color);
    painter.circle_filled(pos2(rect.center().x + rect.width() * 0.18, cy), r, color);
}

/// Paint a compact inline icon for a parallel branch (`—∥—`) inside `rect`.
pub fn paint_parallel_icon(painter: &Painter, rect: Rect, color: Color32) {
    let cy = rect.center().y;
    let left_x = rect.min.x + 1.0;
    let right_x = rect.max.x - 1.0;
    let split_l = rect.min.x + rect.width() * 0.25;
    let split_r = rect.max.x - rect.width() * 0.25;
    let top_y = rect.min.y + rect.height() * 0.24;
    let bot_y = rect.max.y - rect.height() * 0.24;
    let stroke = Stroke::new(1.4, color);

    painter.line_segment([pos2(left_x, cy), pos2(split_l, cy)], stroke);
    painter.line_segment([pos2(split_l, top_y), pos2(split_l, bot_y)], stroke);
    painter.line_segment([pos2(split_l, top_y), pos2(split_r, top_y)], stroke);
    painter.line_segment([pos2(split_l, bot_y), pos2(split_r, bot_y)], stroke);
    painter.line_segment([pos2(split_r, top_y), pos2(split_r, bot_y)], stroke);
    painter.line_segment([pos2(split_r, cy), pos2(right_x, cy)], stroke);
}
