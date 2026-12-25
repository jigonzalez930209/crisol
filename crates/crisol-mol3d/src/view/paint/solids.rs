//! Atoms and bonds, painted back to front so that nearer ones cover farther ones.

use std::collections::{BTreeMap, BTreeSet};

use crisol_chem_core::AtomId;
use egui::{Align2, Color32, FontId, Mesh, Painter, Pos2, Rect, Shape, Stroke, vec2};

use crate::math::Vec3;
use crate::scene::{Atom3D, Bond3D};
use crate::sticks::Sticks;
use crate::view::{Mol3dView, OverlayColors};

/// Something to paint, once everything is sorted by depth.
enum Item {
    Shapes(Vec<Shape>),
    /// A triangle; runs of them share one mesh, whose inner edges leave no seams.
    Triangle([(Pos2, Color32); 3]),
}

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
        let mut items = Vec::<(f64, Item)>::new();
        let sticks = Sticks::new(&self.scene);
        // The GPU pass draws the bonds with the atoms; painting them again would cover its
        // shaded impostors with flat strokes.
        for bond in self.scene.bonds.iter().filter(|_| atoms) {
            self.bond_shapes(
                bond,
                &sticks,
                &spheres,
                viewport,
                visuals,
                &cue,
                painter.pixels_per_point(),
                &mut items,
            );
        }
        self.overlay_items(viewport, visuals, &mut items);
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
                items.push((sphere.depth, Item::Shapes(vec![dot])));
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
            items.push((sphere.depth, Item::Shapes(ball(sphere, color, stroke))));
            if selected || hovered == Some(atom.id) {
                labels.push((sphere.center, sphere.radius, atom.element.symbol()));
            }
        }
        items.sort_by(|a, b| b.0.total_cmp(&a.0));
        paint_items(items, painter);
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
        } else {
            // A ball as wide as the sticks that meet there, which is all there is of an
            // atom with no bonds.
            self.camera.project_radius(
                atom.position,
                representation.bond_radius() * self.bond_scale(),
                viewport,
            )
        };
        Some(Sphere { center, depth, radius })
    }

    /// Bond thickness relative to the default style.
    fn bond_scale(&self) -> f64 {
        f64::from(self.style.bond_width) * 0.5
    }

    /// The two halves of a bond, each colored and ordered by its own atom.
    #[allow(clippy::too_many_arguments)]
    fn bond_shapes(
        &self,
        bond: &Bond3D,
        sticks: &Sticks<'_>,
        spheres: &BTreeMap<AtomId, Sphere>,
        viewport: Rect,
        visuals: &egui::Visuals,
        cue: &impl Fn(f64) -> f32,
        pixels_per_point: f32,
        items: &mut Vec<(f64, Item)>,
    ) {
        let Some((a, b)) = sticks.ends(bond) else {
            return;
        };
        let (Some(start), Some(end)) = (spheres.get(&bond.a), spheres.get(&bond.b)) else {
            return;
        };
        let selected = self.selection.bonds().contains(&bond.id);
        let feather = 1.0 / pixels_per_point;
        let axis = b.position - a.position;
        let length = axis.length();
        let mut halves = [Vec::new(), Vec::new()];
        for stick in sticks.drawn(bond, &self.representations, self.bond_scale(), self.camera.forward()) {
            let (atom, sphere) = if stick.first { (a, start) } else { (b, end) };
            // Start at the surface of the ball, so the bond never crosses its own atom.
            let representation = self.representations.for_atom(atom.id);
            let inset = if representation.shows_atoms() {
                representation.atom_radius(atom) * self.style.atom_scale * 0.8
            } else {
                0.0
            };
            let along = |point: Vec3| (point - a.position).dot(axis) / length;
            let (from, to) = if stick.first {
                (along(stick.a).max(inset), along(stick.b))
            } else {
                (along(stick.a), along(stick.b).min(length - inset))
            };
            if from >= to {
                continue;
            }
            let at = |t: f64| stick.a + axis * ((t - along(stick.a)) / length);
            let (Some((from, _)), Some((to, _))) = (
                self.camera.project(at(from), viewport),
                self.camera.project(at(to), viewport),
            ) else {
                continue;
            };
            let width = (2.0 * self.camera.project_radius(atom.position, stick.radius, viewport)).clamp(0.5, 64.0);
            let [red, green, blue] = self.color_scheme.color(atom);
            let color = if selected {
                visuals.selection.stroke.color
            } else {
                darken(Color32::from_rgb(red, green, blue), cue(sphere.depth))
            };
            halves[usize::from(!stick.first)].push(if width >= 3.0 {
                cylinder(from, to, width, color, feather)
            } else {
                Shape::line_segment([from, to], Stroke::new(width, color))
            });
        }
        for (half, sphere) in halves.into_iter().zip([start, end]) {
            if !half.is_empty() {
                let depth = (sphere.depth * 3.0 + start.depth + end.depth) / 5.0;
                items.push((depth, Item::Shapes(half)));
            }
        }
    }

    /// Ribbons, surfaces, polyhedra, planes, and lines, each at its own depth.
    fn overlay_items(&self, viewport: Rect, visuals: &egui::Visuals, items: &mut Vec<(f64, Item)>) {
        for triangle in self.triangles() {
            let [Some(a), Some(b), Some(c)] = triangle.points.map(|point| self.camera.project(point, viewport)) else {
                continue;
            };
            let corners = [
                (a.0, triangle.colors[0]),
                (b.0, triangle.colors[1]),
                (c.0, triangle.colors[2]),
            ];
            items.push(((a.1 + b.1 + c.1) / 3.0, Item::Triangle(corners)));
        }
        let colors = OverlayColors {
            cell: visuals.weak_text_color(),
            accent: visuals.warn_fg_color,
        };
        for line in self.lines(colors) {
            let [Some(a), Some(b)] = line.ends.map(|point| self.camera.project(point, viewport)) else {
                continue;
            };
            let shape = Shape::line_segment([a.0, b.0], Stroke::new(line.width, line.color));
            items.push(((a.1 + b.1) * 0.5, Item::Shapes(vec![shape])));
        }
    }
}

fn paint_items(items: Vec<(f64, Item)>, painter: &Painter) {
    let mut mesh = Mesh::default();
    for (_, item) in items {
        match item {
            Item::Triangle(corners) => {
                let first = mesh.vertices.len() as u32;
                for (position, color) in corners {
                    mesh.colored_vertex(position, color);
                }
                mesh.add_triangle(first, first + 1, first + 2);
            }
            Item::Shapes(shapes) => {
                if !mesh.is_empty() {
                    painter.add(Shape::mesh(std::mem::take(&mut mesh)));
                }
                painter.extend(shapes);
            }
        }
    }
    if !mesh.is_empty() {
        painter.add(Shape::mesh(mesh));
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
