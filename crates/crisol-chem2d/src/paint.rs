//! The `egui::Painter` renderer for a 2D document.

use crisol_chem_core::{AtomId, BondId, ChemSelection, Element};
use egui::{Color32, FontId, Pos2, Rect, Stroke, Ui, Vec2, pos2};

use crate::camera::Camera2D;
use crate::document::ChemDocument;
use crate::drawing::{Drawing, Owner, Shape, Sizes};
use crate::interact::Hit;

/// Draw the grid, bonds, atoms, labels, and annotations.
pub fn paint(
    ui: &Ui,
    viewport: Rect,
    document: &ChemDocument,
    camera: Camera2D,
    selection: &ChemSelection,
    grid: bool,
    hovered: Option<Hit>,
) {
    let painter = ui.painter_at(viewport);
    let visuals = ui.visuals();
    if grid {
        paint_grid(&painter, viewport, camera, visuals.weak_text_color());
    }
    let scale = (camera.zoom / 40.0).clamp(0.75, 2.2) as f32;
    let sizes = Sizes {
        unit: camera.zoom as f32,
        font: (camera.zoom * 0.38).clamp(9.0, 30.0) as f32,
        line: 1.5 * scale,
        gap: 5.5 * scale,
        margin: 2.0 * scale,
    };
    let layout = |text: &str, size: f32| {
        painter.layout_no_wrap(text.to_owned(), FontId::proportional(size), Color32::PLACEHOLDER)
    };
    let drawing = Drawing::new(
        document,
        sizes,
        &|point| camera.world_to_screen(point, viewport),
        &|text, size| layout(text, size).size().x,
    );
    let accent = visuals.selection.stroke.color;
    // Opaque: a line and its round ends lie on each other.
    let bond_color = visuals.text_color();
    let atom_on = |id: AtomId| selection.atoms().contains(&id) || hovered == Some(Hit::Atom(id));
    let bond_on = |id: BondId| selection.bonds().contains(&id) || hovered == Some(Hit::Bond(id));

    for atom in &document.molecule.atoms {
        let center = camera.world_to_screen([atom.position[0], atom.position[1]], viewport);
        if !atom_on(atom.id) || !center.is_finite() {
            continue;
        }
        if let Some(label) = drawing.labels.get(&atom.id) {
            painter.rect_stroke(
                label.expand(3.0 * scale),
                2.0 * scale,
                Stroke::new(1.5 * scale, accent),
                egui::StrokeKind::Outside,
            );
        } else {
            painter.circle_stroke(center, 5.0 * scale, Stroke::new(2.0 * scale, accent));
        }
    }
    let visible = viewport.expand(4.0 * sizes.font);
    for mark in &drawing.marks {
        let (color, highlighted) = match mark.owner {
            Owner::Atom(id) => {
                let element = document.molecule.atom(id).map_or(Element::UNKNOWN, |atom| atom.element);
                (element_label_color(element.cpk_color(), visuals.dark_mode), false)
            }
            Owner::Bond(id) if bond_on(id) => (accent, true),
            Owner::Ring(index) => {
                let (atoms, bonds) = &drawing.rings[index];
                let selected = |id: &AtomId| selection.atoms().contains(id);
                let on = atoms.iter().all(selected) || bonds.iter().any(|id| bond_on(*id));
                (if on { accent } else { bond_color }, on)
            }
            Owner::Bond(_) => (bond_color, false),
            Owner::Annotation => (visuals.text_color(), false),
        };
        let stroke = |width: f32| Stroke::new(if highlighted { 2.0 * width } else { width }, color);
        match &mark.shape {
            Shape::Line { points, width } => {
                if Rect::from_points(points).intersects(visible) {
                    painter.add(egui::Shape::line(points.clone(), stroke(*width)));
                    // egui ends lines square; round them so that corners close.
                    if let [a, .., b] = points.as_slice() {
                        for end in [a, b] {
                            painter.circle_filled(*end, 0.5 * stroke(*width).width, color);
                        }
                    }
                }
            }
            Shape::Fill(points) => {
                painter.add(egui::Shape::convex_polygon(points.clone(), color, Stroke::NONE));
            }
            Shape::Circle { center, radius, width } => {
                if *radius > 2.0 {
                    painter.circle_stroke(*center, *radius, stroke(*width));
                }
            }
            Shape::Dot { center, radius } => {
                painter.circle_filled(*center, *radius, color);
            }
            Shape::Text { at, text, size } => {
                if !visible.contains(*at) {
                    continue;
                }
                let galley = layout(text, *size);
                let baseline = galley
                    .rows
                    .first()
                    .and_then(|row| Some(row.pos.y + row.row.glyphs.first()?.pos.y))
                    .unwrap_or(0.8 * size);
                painter.galley_with_override_text_color(pos2(at.x, at.y - baseline), galley, color);
            }
            Shape::Frame(rect) => {
                painter.rect(
                    *rect,
                    3.0,
                    visuals.window_fill.gamma_multiply(0.9),
                    Stroke::new(1.0, color.gamma_multiply(0.5)),
                    egui::StrokeKind::Inside,
                );
            }
        }
    }
}

fn paint_grid(painter: &egui::Painter, viewport: Rect, camera: Camera2D, color: Color32) {
    let step = camera.grid_step();
    if !step.is_finite() || step <= 0.0 {
        return;
    }
    let top_left = camera.screen_to_world(viewport.left_top(), viewport);
    let bottom_right = camera.screen_to_world(viewport.right_bottom(), viewport);
    let (min_x, max_x) = (top_left[0].min(bottom_right[0]), top_left[0].max(bottom_right[0]));
    let (min_y, max_y) = (top_left[1].min(bottom_right[1]), top_left[1].max(bottom_right[1]));
    let minor = Stroke::new(1.0, color.gamma_multiply(0.18));
    let major = Stroke::new(1.0, color.gamma_multiply(0.34));
    let axis = Stroke::new(1.0, color.gamma_multiply(0.55));
    let major_step = step * 5.0;
    // Counted, so that a far away view draws the same lines as one around the origin.
    let steps = |low: f64, high: f64| ((high - low) / step).ceil().clamp(0.0, 1_000.0) as u32 + 1;
    let first = (min_x / step).floor();
    for index in 0..=steps(min_x, max_x) {
        let x = (first + f64::from(index)) * step;
        let screen_x = camera.world_to_screen([x, 0.0], viewport).x;
        let distance = (x - (x / major_step).round() * major_step).abs();
        let stroke = if x.abs() < step * 0.01 {
            axis
        } else if distance < step * 0.01 {
            major
        } else {
            minor
        };
        painter.line_segment(
            [pos2(screen_x, viewport.top()), pos2(screen_x, viewport.bottom())],
            stroke,
        );
    }
    let first = (min_y / step).floor();
    for index in 0..=steps(min_y, max_y) {
        let y = (first + f64::from(index)) * step;
        let screen_y = camera.world_to_screen([0.0, y], viewport).y;
        let distance = (y - (y / major_step).round() * major_step).abs();
        let stroke = if y.abs() < step * 0.01 {
            axis
        } else if distance < step * 0.01 {
            major
        } else {
            minor
        };
        painter.line_segment(
            [pos2(viewport.left(), screen_y), pos2(viewport.right(), screen_y)],
            stroke,
        );
    }
}

/// The CPK colour, lifted toward white on a dark canvas so a blue N or a brown Fe stays
/// readable, and darkened on a light one until a white H or a yellow S does.
fn element_label_color(cpk: [u8; 3], dark: bool) -> Color32 {
    /// The most light a label on a light canvas gives back: a contrast of 3 with white.
    const LIGHTEST: f32 = 0.3;
    if dark {
        let lift = |channel: u8| {
            let channel = u16::from(channel);
            u8::try_from(channel + (255 - channel) * 45 / 100).unwrap_or(255)
        };
        return Color32::from_rgb(lift(cpk[0]), lift(cpk[1]), lift(cpk[2]));
    }
    let [r, g, b, _] = egui::Rgba::from(Color32::from_rgb(cpk[0], cpk[1], cpk[2])).to_array();
    let light = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let keep = (LIGHTEST / light.max(LIGHTEST)).min(1.0);
    Color32::from(egui::Rgba::from_rgb(r * keep, g * keep, b * keep))
}

/// The bond midpoint in screen points, for labels and tests.
pub fn bond_midpoint(start: Pos2, end: Pos2) -> Pos2 {
    pos2((start.x + end.x) * 0.5, (start.y + end.y) * 0.5)
}

/// The screen extent of a bond, used to place wedges.
pub fn bond_extent(start: Pos2, end: Pos2) -> Vec2 {
    end - start
}

/// The CPK color for an element.
pub fn element_color(element: Element) -> Color32 {
    let [r, g, b] = element.cpk_color();
    Color32::from_rgb(r, g, b)
}

/// Keep the `Pos2` import used by downstream helpers.
pub type ScreenPoint = Pos2;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_label_stands_out_from_its_canvas() {
        let light = |color: Color32| {
            let [r, g, b, _] = egui::Rgba::from(color).to_array();
            0.2126 * r + 0.7152 * g + 0.0722 * b
        };
        for element in (0..=118).filter_map(Element::new) {
            for dark in [false, true] {
                let color = light(element_label_color(element.cpk_color(), dark));
                let canvas = if dark { 0.011 } else { 0.94 };
                let contrast = (color.max(canvas) + 0.05) / (color.min(canvas) + 0.05);
                assert!(contrast > 2.7, "{} {dark}: {contrast}", element.symbol());
            }
        }
    }
}
