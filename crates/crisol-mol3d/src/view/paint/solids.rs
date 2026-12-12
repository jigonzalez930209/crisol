//! Atoms and bonds, painted back to front so that nearer ones cover farther ones.

use std::collections::{BTreeMap, BTreeSet};

use crisol_chem_core::{AtomId, BondOrder};
use egui::{Align2, Color32, FontId, Mesh, Painter, Pos2, Rect, Shape, Stroke, vec2};

use crate::representation::Representation;
use crate::scene::{Atom3D, Bond3D};
use crate::view::Mol3dView;

/// An atom as it lands on the screen.
struct Sphere {
    center: Pos2,
    depth: f64,
    /// Zero when the representation draws no atom.
    radius: f32,
}

impl Mol3dView {
    /// Paint the bonds, and the atoms too when no GPU pass has drawn them.
    pub(super) fn paint_solids(
        &self,
        viewport: Rect,
        hovered: Option<AtomId>,
        visuals: &egui::Visuals,
        painter: &Painter,
        visible: Option<&[usize]>,
        atoms: bool,
    ) {
        let allowed = visible.map(|indices| {
            indices
                .iter()
                .filter_map(|index| self.scene.atoms.get(*index).map(|atom| atom.id))
                .collect::<BTreeSet<_>>()
        });
        let spheres = self
            .scene
            .atoms
            .iter()
            .filter_map(|atom| Some((atom.id, self.sphere(atom, viewport)?)))
            .collect::<BTreeMap<_, _>>();
        let near = spheres.values().map(|s| s.depth).fold(f64::INFINITY, f64::min);
        let far = spheres.values().map(|s| s.depth).fold(f64::NEG_INFINITY, f64::max);
        let cue = |depth: f64| {
            if self.style.depth_cue {
                1.0 - 0.3 * ((depth - near) / (far - near).max(1.0e-6)) as f32
            } else {
                1.0
            }
        };

        // Each shape with its depth: the farthest is painted first.
        let mut shapes = Vec::<(f64, Vec<Shape>)>::new();
        // The GPU pass draws the bonds with the atoms; painting them again would cover its
        // shaded impostors with flat strokes.
        for bond in self.scene.bonds.iter().filter(|_| atoms) {
            self.bond_shapes(
                bond,
                &spheres,
                viewport,
                visuals,
                atoms,
                &cue,
                painter.pixels_per_point(),
                &mut shapes,
            );
        }
        let mut labels = Vec::new();
        for atom in &self.scene.atoms {
            if !atoms || allowed.as_ref().is_some_and(|allowed| !allowed.contains(&atom.id)) {
                continue;
            }
            let Some(sphere) = spheres.get(&atom.id).filter(|sphere| sphere.radius > 0.2) else {
                continue;
            };
            let [r, g, b] = self.color_scheme.color(atom);
            let color = darken(Color32::from_rgb(r, g, b), cue(sphere.depth));
            if allowed.is_some() && sphere.radius <= crate::spatial::LOD_POINT_RADIUS as f32 {
                let dot = Shape::circle_filled(sphere.center, sphere.radius.max(0.8), color);
                shapes.push((sphere.depth, vec![dot]));
                continue;
            }
            let selected = self.selection.atoms().contains(&atom.id);
            let stroke = if selected {
                Stroke::new(2.5, visuals.selection.stroke.color)
            } else if hovered == Some(atom.id) {
                Stroke::new(2.0, visuals.strong_text_color())
            } else {
                Stroke::new(1.0, darken(color, 0.45))
            };
            shapes.push((sphere.depth, ball(sphere, color, stroke)));
            if selected || hovered == Some(atom.id) {
                labels.push((sphere.center, sphere.radius, atom.element.symbol()));
            }
        }
        shapes.sort_by(|a, b| b.0.total_cmp(&a.0));
        painter.extend(shapes.into_iter().flat_map(|(_, shapes)| shapes));
        for (center, radius, symbol) in labels {
            let font = FontId::proportional((radius * 0.9).clamp(8.0, 16.0));
            // A dark copy underneath keeps the label readable on a white hydrogen.
            painter.text(
                center + vec2(1.0, 1.0),
                Align2::CENTER_CENTER,
                symbol,
                font.clone(),
                Color32::BLACK,
            );
            painter.text(center, Align2::CENTER_CENTER, symbol, font, Color32::WHITE);
        }
    }

    fn sphere(&self, atom: &Atom3D, viewport: Rect) -> Option<Sphere> {
        let (center, depth) = self.camera.project(atom.position, viewport)?;
        let representation = self.representations.for_atom(atom.id);
        let radius = if representation.shows_atoms() {
            let radius = representation.atom_radius(atom) * self.style.atom_scale;
            self.camera.project_radius(atom.position, radius, viewport)
        } else if representation == Representation::Licorice {
            // A licorice joint: a ball as wide as the sticks that meet there.
            self.camera
                .project_radius(atom.position, representation.bond_radius(), viewport)
        } else {
            0.0
        };
        Some(Sphere { center, depth, radius })
    }

    /// The two halves of a bond, each colored and ordered by its own atom.
    #[allow(clippy::too_many_arguments)]
    fn bond_shapes(
        &self,
        bond: &Bond3D,
        spheres: &BTreeMap<AtomId, Sphere>,
        viewport: Rect,
        visuals: &egui::Visuals,
        atoms: bool,
        cue: &impl Fn(f64) -> f32,
        painter_pixels_per_point: f32,
        shapes: &mut Vec<(f64, Vec<Shape>)>,
    ) {
        let (Some(a), Some(b)) = (self.scene.atom(bond.a), self.scene.atom(bond.b)) else {
            return;
        };
        let representation = self.representations.for_atom(a.id);
        if !representation.shows_bonds() {
            return;
        }
        let (Some(start), Some(end)) = (spheres.get(&bond.a), spheres.get(&bond.b)) else {
            return;
        };
        let direction = end.center - start.center;
        let length = direction.length().max(0.001);
        let unit = direction / length;
        let perpendicular = vec2(-unit.y, unit.x);
        let scale = self.camera.project_radius(a.position, 1.0, viewport).max(0.01);
        // The stick's full width on screen: twice its radius.
        let width = (2.0 * representation.bond_radius() as f32 * scale).clamp(0.5, 64.0);
        let feather = 1.0 / painter_pixels_per_point;
        let strokes = bond.order.strokes().max(1);
        let selected = self.selection.bonds().contains(&bond.id);
        let middle = start.center + direction * 0.5;
        for (atom, sphere, toward) in [(a, start, unit), (b, end, -unit)] {
            // Start at the surface of the ball, so the bond never crosses its own atom.
            let inset = if atoms && representation.shows_atoms() {
                sphere.radius * 0.8
            } else {
                0.0
            };
            if inset >= length * 0.5 {
                continue;
            }
            let from = sphere.center + toward * inset;
            let depth = (sphere.depth * 3.0 + start.depth + end.depth) / 5.0;
            let [r, g, b] = self.color_scheme.color(atom);
            let color = if selected {
                visuals.selection.stroke.color
            } else {
                darken(Color32::from_rgb(r, g, b), cue(sphere.depth))
            };
            let mut half = Vec::new();
            // Several sticks of one bond share the width of a single one.
            let stick = if strokes > 1 {
                width / (f32::from(strokes) * 1.1)
            } else {
                width
            };
            for index in 0..strokes {
                let offset = (f32::from(index) - f32::from(strokes - 1) * 0.5) * stick * 1.1;
                let shift = perpendicular * offset;
                let (from, to) = (from + shift, middle + shift);
                if bond.order == BondOrder::Dative {
                    for dash in [0.0, 0.5] {
                        let line = [from.lerp(to, dash), from.lerp(to, dash + 0.25)];
                        half.push(Shape::line_segment(line, Stroke::new(stick * 0.6, color)));
                    }
                } else if stick >= 3.0 {
                    half.push(cylinder(from, to, stick, color, feather));
                } else {
                    half.push(Shape::line_segment([from, to], Stroke::new(stick, color)));
                }
            }
            shapes.push((depth, half));
        }
    }
}

/// An opaque disc shaded from a highlight to a dark rim, which reads as a sphere.
fn ball(sphere: &Sphere, color: Color32, stroke: Stroke) -> Vec<Shape> {
    const SIDES: u32 = 40;
    let mut mesh = Mesh::default();
    let highlight = sphere.center + vec2(-0.3, -0.35) * sphere.radius;
    mesh.colored_vertex(highlight, color.lerp_to_gamma(Color32::WHITE, 0.55));
    // Two rings of vertices: the full color halfway out, the shade at the rim.
    for (reach, fill) in [(0.55, color), (1.0, darken(color, 0.55))] {
        let center = highlight + (sphere.center - highlight) * reach;
        for side in 0..SIDES {
            let angle = std::f32::consts::TAU * side as f32 / SIDES as f32;
            mesh.colored_vertex(center + vec2(angle.cos(), angle.sin()) * sphere.radius * reach, fill);
        }
    }
    for side in 0..SIDES {
        let next = (side + 1) % SIDES;
        let (inner, inner_next) = (1 + side, 1 + next);
        let (outer, outer_next) = (inner + SIDES, inner_next + SIDES);
        mesh.add_triangle(0, inner, inner_next);
        mesh.add_triangle(inner, outer, outer_next);
        mesh.add_triangle(inner, outer_next, inner_next);
    }
    // The outline smooths the edge of the mesh.
    vec![
        Shape::mesh(mesh),
        Shape::circle_stroke(sphere.center, sphere.radius, stroke),
    ]
}

/// A stick shaded across its width like a lit cylinder, with soft edges.
///
/// `width` is the full width in points and `feather` one physical pixel, the band over
/// which each long edge fades out.
fn cylinder(from: Pos2, to: Pos2, width: f32, color: Color32, feather: f32) -> Shape {
    const LANES: usize = 10;
    let length = (to - from).length();
    if !length.is_finite() || length < 0.01 {
        return Shape::Noop;
    }
    let along = (to - from) / length;
    let across = vec2(-along.y, along.x);
    // The light comes from the upper left of the screen, and somewhat from the viewer.
    let light = vec2(-0.45, -0.6);
    let side = across.dot(light);
    let half = width * 0.5;
    let mut mesh = Mesh::default();
    let mut pair = |offset: f32, fill: Color32| {
        mesh.colored_vertex(from + across * offset, fill);
        mesh.colored_vertex(to + across * offset, fill);
    };
    pair(-half - feather, Color32::TRANSPARENT);
    for lane in 0..=LANES {
        // `t` runs over the cross-section from one edge to the other; `normal` is the
        // surface normal there, in (across, toward the viewer) coordinates.
        let t = lane as f32 / LANES as f32 * 2.0 - 1.0;
        let normal = (t, (1.0 - t * t).max(0.0).sqrt());
        // A light mostly toward the viewer: the axis is brightest and both edges darken.
        let diffuse = (normal.0 * side * 0.5 + normal.1 * 0.85).max(0.0);
        let specular = (normal.0 * side * 0.35 + normal.1 * 0.94).max(0.0).powi(24);
        let lit = darken(color, 0.25 + 0.8 * diffuse.min(1.0));
        pair(t * half, lit.lerp_to_gamma(Color32::WHITE, 0.45 * specular));
    }
    pair(half + feather, Color32::TRANSPARENT);
    let rows = (mesh.vertices.len() / 2) as u32;
    for row in 0..rows - 1 {
        let (a, b) = (row * 2, row * 2 + 2);
        mesh.add_triangle(a, a + 1, b);
        mesh.add_triangle(a + 1, b + 1, b);
    }
    Shape::mesh(mesh)
}

/// `color` with its brightness scaled, and its opacity kept.
fn darken(color: Color32, factor: f32) -> Color32 {
    let scale = |channel: u8| (f32::from(channel) * factor).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(scale(color.r()), scale(color.g()), scale(color.b()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stick_is_lit_along_its_axis_and_fades_at_its_edges() {
        let gray = Color32::from_rgb(160, 160, 160);
        let Shape::Mesh(mesh) = cylinder(Pos2::ZERO, Pos2::new(100.0, 0.0), 20.0, gray, 1.0) else {
            panic!("a stick is a mesh");
        };
        let brightness = |vertex: &egui::epaint::Vertex| {
            u32::from(vertex.color.r()) + u32::from(vertex.color.g()) + u32::from(vertex.color.b())
        };
        // Vertices come in pairs across the width: a feather edge, 11 lanes, a feather edge.
        let first = &mesh.vertices[0];
        let last = &mesh.vertices[mesh.vertices.len() - 1];
        assert_eq!(first.color.a(), 0);
        assert_eq!(last.color.a(), 0);
        let lanes = mesh.vertices[2..mesh.vertices.len() - 2]
            .iter()
            .step_by(2)
            .map(brightness)
            .collect::<Vec<_>>();
        let middle = lanes.iter().copied().max().unwrap_or(0);
        assert!(middle > lanes[0] + 120, "{lanes:?}");
        assert!(middle > lanes[lanes.len() - 1] + 120, "{lanes:?}");
        assert!(mesh.vertices.iter().all(|vertex| vertex.pos.y.abs() <= 11.0));
    }

    #[test]
    fn a_stick_of_zero_length_paints_nothing() {
        let shape = cylinder(Pos2::ZERO, Pos2::ZERO, 10.0, Color32::WHITE, 1.0);
        assert!(matches!(shape, Shape::Noop));
    }

    #[test]
    fn darkening_never_makes_an_atom_transparent() {
        let color = darken(Color32::from_rgb(200, 100, 50), 0.7);
        assert_eq!(color, Color32::from_rgb(140, 70, 35));
        assert_eq!(color.a(), 255);
    }
}
