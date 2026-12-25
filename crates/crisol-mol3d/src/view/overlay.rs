//! What a view shows besides atoms and bonds, as shaded triangles and short lines.
//!
//! Every renderer sorts or depth-tests these against the atoms, so a surface in front of
//! an atom covers it and one behind does not.

use egui::Color32;

use super::Mol3dView;
use crate::biomol::{InteractionKind, SecondaryStructure};
use crate::crystal::miller_polygon;
use crate::math::Vec3;

/// A triangle with a lit color at each corner.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Triangle {
    /// Corners in world space.
    pub points: [Vec3; 3],
    /// Straight-alpha colors.
    pub colors: [Color32; 3],
}

/// A short straight line.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Line {
    /// Ends in world space.
    pub ends: [Vec3; 2],
    /// Color.
    pub color: Color32,
    /// Width in points.
    pub width: f32,
}

/// Pieces of a cell edge or plane outline, so that each is sorted on its own.
const PIECES: usize = 24;

/// The colors taken from the theme.
#[derive(Clone, Copy, Debug)]
pub(crate) struct OverlayColors {
    /// Cell edges.
    pub cell: Color32,
    /// Miller planes and short contacts.
    pub accent: Color32,
}

/// The light of the GPU renderer: behind the viewer's left shoulder.
pub(crate) fn light(camera: crate::camera::Camera3D) -> Vec3 {
    (camera.up() * 0.6 - camera.right() * 0.35 - camera.forward() * 0.9).normalized()
}

impl Mol3dView {
    /// Every triangle of the ribbons, surfaces, polyhedra, and lattice planes.
    pub(crate) fn triangles(&self) -> Vec<Triangle> {
        let light = light(self.camera);
        // Both sides are lit: a ribbon and an open surface show their backs.
        let lit = |color: Color32, normal: Vec3| {
            let shade = (0.4 + 0.6 * normal.dot(light).abs()) as f32;
            let [r, g, b, a] = color.to_srgba_unmultiplied();
            let scale = |channel: u8| (f32::from(channel) * shade).round() as u8;
            Color32::from_rgba_unmultiplied(scale(r), scale(g), scale(b), a)
        };
        let mut triangles = Vec::new();
        for ribbon in &self.ribbons {
            let normals = vertex_normals(&ribbon.vertices, &ribbon.triangles);
            for triangle in &ribbon.triangles {
                triangles.push(Triangle {
                    points: triangle.map(|index| ribbon.vertices[index]),
                    colors: triangle.map(|index| lit(ribbon_color(ribbon.secondary[index]), normals[index])),
                });
            }
        }
        for layer in &self.surfaces {
            let [r, g, b, a] = layer.color;
            let fill = Color32::from_rgba_unmultiplied(r, g, b, a);
            let mesh = &layer.mesh;
            for triangle in &mesh.triangles {
                let corner = |index: u32| {
                    let index = index as usize;
                    Some((*mesh.vertices.get(index)?, mesh.normals.get(index).copied()?))
                };
                let [Some(a), Some(b), Some(c)] = triangle.map(corner) else {
                    continue;
                };
                triangles.push(Triangle {
                    points: [a.0, b.0, c.0],
                    colors: [a, b, c].map(|(_, normal)| lit(fill, normal)),
                });
            }
        }
        let opacity = (self.style.polyhedron_opacity.clamp(0.0, 1.0) * 255.0) as u8;
        for polyhedron in &self.polyhedra {
            let fill = Color32::from_rgba_unmultiplied(110, 190, 255, opacity);
            for face in &polyhedron.faces {
                let points = face.map(|index| polyhedron.vertex_positions[index]);
                let normal = (points[1] - points[0]).cross(points[2] - points[0]).normalized();
                triangles.push(Triangle {
                    points,
                    colors: [lit(fill, normal); 3],
                });
            }
        }
        for corners in self.miller_polygons() {
            for index in 1..corners.len() - 1 {
                // Small enough that a plane cuts through the atoms on it.
                split(
                    Triangle {
                        points: [corners[0], corners[index], corners[index + 1]],
                        colors: [Color32::from_rgba_unmultiplied(255, 200, 60, 60); 3],
                    },
                    4,
                    &mut triangles,
                );
            }
        }
        triangles
    }

    /// Cell edges, polyhedron edges, plane outlines, and interactions.
    pub(crate) fn lines(&self, colors: OverlayColors) -> Vec<Line> {
        let mut lines = Vec::new();
        let mut add = |ends: [Vec3; 2], color: Color32, width: f32, pieces: usize, fill: f64| {
            let [a, b] = ends;
            for piece in 0..pieces {
                let at = |t: f64| a.lerp(b, (piece as f64 + t) / pieces as f64);
                lines.push(Line {
                    ends: [at(0.0), at(fill)],
                    color,
                    width,
                });
            }
        };
        if self.style.show_cell {
            for edge in self.scene.cell_edges() {
                add(edge, colors.cell, 1.0, PIECES, 1.0);
            }
        }
        for polyhedron in &self.polyhedra {
            for (a, b) in &polyhedron.edges {
                let ends = [a, b].map(|index| polyhedron.vertex_positions[*index]);
                add(ends, Color32::from_rgb(80, 150, 230), 1.5, 6, 1.0);
            }
        }
        for corners in self.miller_polygons() {
            for (index, corner) in corners.iter().enumerate() {
                let next = corners[(index + 1) % corners.len()];
                add([*corner, next], colors.accent, 1.5, PIECES, 1.0);
            }
        }
        if !self.interactions.is_empty() {
            let positions = self
                .scene
                .atoms
                .iter()
                .map(|atom| (atom.id, atom.position))
                .collect::<std::collections::HashMap<_, _>>();
            for interaction in &self.interactions {
                let (Some(a), Some(b)) = (positions.get(&interaction.a), positions.get(&interaction.b)) else {
                    continue;
                };
                let color = match interaction.kind {
                    InteractionKind::HydrogenBond => Color32::from_rgb(80, 170, 255),
                    InteractionKind::PiStacking => Color32::from_rgb(200, 120, 255),
                    InteractionKind::SaltBridge => Color32::from_rgb(255, 140, 60),
                    InteractionKind::ShortContact => colors.accent,
                };
                let dashes = ((*b - *a).length() / 0.3).clamp(2.0, 64.0) as usize;
                add([*a, *b], color, 1.5, dashes, 0.55);
            }
        }
        lines
    }

    fn miller_polygons(&self) -> impl Iterator<Item = Vec<Vec3>> {
        self.scene
            .cell
            .into_iter()
            .flat_map(|cell| {
                self.miller_planes
                    .iter()
                    .map(move |(h, k, l)| miller_polygon(cell, *h, *k, *l))
            })
            .filter(|corners| corners.len() >= 3)
    }
}

fn ribbon_color(kind: SecondaryStructure) -> Color32 {
    match kind {
        SecondaryStructure::Helix => Color32::from_rgb(230, 90, 90),
        SecondaryStructure::Sheet => Color32::from_rgb(230, 190, 70),
        SecondaryStructure::Loop => Color32::from_rgb(160, 170, 180),
    }
}

/// The mean normal of the triangles around each vertex.
fn vertex_normals(vertices: &[Vec3], triangles: &[[usize; 3]]) -> Vec<Vec3> {
    let mut normals = vec![Vec3::ZERO; vertices.len()];
    for triangle in triangles {
        let [a, b, c] = triangle.map(|index| vertices[index]);
        let normal = (b - a).cross(c - a);
        for index in triangle {
            normals[*index] = normals[*index] + normal;
        }
    }
    normals.into_iter().map(Vec3::normalized).collect()
}

/// Cut a triangle into four, `depth` times.
fn split(triangle: Triangle, depth: u32, into: &mut Vec<Triangle>) {
    if depth == 0 {
        into.push(triangle);
        return;
    }
    let [a, b, c] = triangle.points;
    let [ab, bc, ca] = [(a, b), (b, c), (c, a)].map(|(from, to)| from.lerp(to, 0.5));
    for points in [[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]] {
        split(Triangle { points, ..triangle }, depth - 1, into);
    }
}
