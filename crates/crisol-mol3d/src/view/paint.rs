//! Painting for the 3D viewport.

use crisol_chem_core::AtomId;
use egui::{Align2, Color32, FontId, Rect, Stroke, Ui, vec2};

mod solids;

use super::Mol3dView;
#[cfg(feature = "gpu")]
use super::Renderer3D;
use crate::biomol::{InteractionKind, SecondaryStructure};
use crate::crystal::{CellAxes, miller_plane};
use crate::math::Vec3;

impl Mol3dView {
    pub(super) fn paint(&self, ui: &Ui, viewport: Rect, hovered: Option<AtomId>, visible: Option<&[usize]>) {
        let painter = ui.painter_at(viewport);
        let visuals = ui.visuals();
        painter.rect_filled(viewport, 0.0, self.style.background.unwrap_or(visuals.extreme_bg_color));
        #[cfg(feature = "gpu")]
        let mut gpu_atoms = false;
        #[cfg(not(feature = "gpu"))]
        let gpu_atoms = false;
        #[cfg(feature = "gpu")]
        if self.style.renderer == Renderer3D::Gpu {
            gpu_atoms = crate::gpu::paint_scene(
                ui,
                viewport,
                self.camera,
                &self.scene,
                self.style.atom_scale,
                &self.representations,
                self.color_scheme,
                &self.style,
                self.gpu_pick.request(),
            );
        }
        if self.style.show_cell {
            for [a, b] in self.scene.cell_edges() {
                if let (Some((a, _)), Some((b, _))) =
                    (self.camera.project(a, viewport), self.camera.project(b, viewport))
                {
                    painter.line_segment([a, b], Stroke::new(1.0, visuals.weak_text_color()));
                }
            }
        }
        if self.style.show_axes
            && let Some(cell) = self.scene.cell
        {
            let axes = CellAxes::new(cell);
            for (vector, label) in [(axes.a, "a"), (axes.b, "b"), (axes.c, "c")] {
                let Some((start, _)) = self.camera.project(Vec3::ZERO, viewport) else {
                    continue;
                };
                let Some((end, _)) = self.camera.project(vector, viewport) else {
                    continue;
                };
                let color = visuals.strong_text_color();
                painter.arrow(start, end - start, Stroke::new(1.5, color));
                painter.text(
                    end + vec2(4.0, -4.0),
                    Align2::LEFT_BOTTOM,
                    label,
                    FontId::proportional(12.0),
                    color,
                );
            }
        }
        self.paint_polyhedra(viewport, &painter);
        self.paint_ribbons(viewport, &painter);
        self.paint_interactions(viewport, &painter, visuals);
        self.paint_surfaces(viewport, &painter);
        self.paint_miller_planes(viewport, &painter, visuals);
        for point in &self.pore_points {
            if let Some((screen, _)) = self.camera.project(*point, viewport) {
                painter.circle_filled(screen, 1.6, Color32::from_rgba_unmultiplied(80, 200, 255, 120));
            }
        }

        self.paint_solids(viewport, hovered, visuals, &painter, visible, !gpu_atoms);
        self.paint_measurements(viewport, &painter, visuals);
    }

    fn paint_measurements(&self, viewport: Rect, painter: &egui::Painter, visuals: &egui::Visuals) {
        let color = visuals.warn_fg_color;
        for measurement in &self.measurements {
            let Some(value) = measurement.evaluate(&self.scene) else {
                continue;
            };
            let points = value
                .points
                .iter()
                .filter_map(|point| self.camera.project(*point, viewport).map(|(screen, _)| screen))
                .collect::<Vec<_>>();
            if points.len() >= 2 {
                painter.add(egui::Shape::line(points.clone(), Stroke::new(1.5, color)));
            }
            for point in &points {
                painter.circle_filled(*point, 3.0, color);
            }
            if let Some(anchor) = value.anchor
                && let Some((screen, _)) = self.camera.project(anchor, viewport)
            {
                painter.text(
                    screen - vec2(0.0, 10.0),
                    Align2::CENTER_BOTTOM,
                    &value.label,
                    FontId::proportional(12.0),
                    color,
                );
            }
            if let Some(normal) = value.normal
                && let Some(anchor) = value.anchor
            {
                let tip = anchor + normal * 1.2;
                if let (Some((start, _)), Some((end, _))) = (
                    self.camera.project(anchor, viewport),
                    self.camera.project(tip, viewport),
                ) {
                    painter.arrow(start, end - start, Stroke::new(1.0, color));
                }
            }
        }
    }

    fn paint_ribbons(&self, viewport: Rect, painter: &egui::Painter) {
        for ribbon in &self.ribbons {
            for triangle in &ribbon.triangles {
                let points = triangle
                    .iter()
                    .filter_map(|index| {
                        self.camera
                            .project(ribbon.vertices[*index], viewport)
                            .map(|(screen, _)| screen)
                    })
                    .collect::<Vec<_>>();
                if points.len() != 3 {
                    continue;
                }
                let kind = ribbon.secondary[triangle[0]];
                let color = match kind {
                    SecondaryStructure::Helix => Color32::from_rgb(230, 90, 90),
                    SecondaryStructure::Sheet => Color32::from_rgb(230, 190, 70),
                    SecondaryStructure::Loop => Color32::from_rgb(160, 170, 180),
                };
                painter.add(egui::Shape::convex_polygon(
                    points,
                    color.gamma_multiply(0.85),
                    Stroke::NONE,
                ));
            }
        }
    }

    fn paint_interactions(&self, viewport: Rect, painter: &egui::Painter, visuals: &egui::Visuals) {
        for interaction in &self.interactions {
            let (Some(a), Some(b)) = (self.scene.atom(interaction.a), self.scene.atom(interaction.b)) else {
                continue;
            };
            let (Some((start, _)), Some((end, _))) = (
                self.camera.project(a.position, viewport),
                self.camera.project(b.position, viewport),
            ) else {
                continue;
            };
            let color = match interaction.kind {
                InteractionKind::HydrogenBond => Color32::from_rgb(80, 170, 255),
                InteractionKind::PiStacking => Color32::from_rgb(200, 120, 255),
                InteractionKind::SaltBridge => Color32::from_rgb(255, 140, 60),
                InteractionKind::ShortContact => visuals.warn_fg_color,
            };
            let direction = end - start;
            let length = direction.length().max(0.001);
            let segments = (length / 6.0).max(2.0) as usize;
            for segment in (0..segments).step_by(2) {
                let t0 = segment as f32 / segments as f32;
                let t1 = (segment + 1) as f32 / segments as f32;
                painter.line_segment(
                    [start + direction * t0, start + direction * t1],
                    Stroke::new(1.5, color),
                );
            }
        }
    }

    fn paint_surfaces(&self, viewport: Rect, painter: &egui::Painter) {
        for layer in &self.surfaces {
            let fill = Color32::from_rgba_unmultiplied(layer.color[0], layer.color[1], layer.color[2], layer.color[3]);
            for triangle in &layer.mesh.triangles {
                let points = triangle
                    .iter()
                    .filter_map(|index| {
                        let vertex = *layer.mesh.vertices.get(*index as usize)?;
                        self.camera.project(vertex, viewport).map(|(screen, _)| screen)
                    })
                    .collect::<Vec<_>>();
                if points.len() == 3 {
                    painter.add(egui::Shape::convex_polygon(points, fill, Stroke::NONE));
                }
            }
        }
    }

    fn paint_polyhedra(&self, viewport: Rect, painter: &egui::Painter) {
        for polyhedron in &self.polyhedra {
            let color = Color32::from_rgba_unmultiplied(
                110,
                190,
                255,
                (self.style.polyhedron_opacity.clamp(0.0, 1.0) * 255.0) as u8,
            );
            for face in &polyhedron.faces {
                let points = face
                    .iter()
                    .filter_map(|index| {
                        self.camera
                            .project(polyhedron.vertex_positions[*index], viewport)
                            .map(|(screen, _)| screen)
                    })
                    .collect::<Vec<_>>();
                if points.len() == 3 {
                    painter.add(egui::Shape::convex_polygon(points, color, Stroke::NONE));
                }
            }
            for (a, b) in &polyhedron.edges {
                let (Some((start, _)), Some((end, _))) = (
                    self.camera.project(polyhedron.vertex_positions[*a], viewport),
                    self.camera.project(polyhedron.vertex_positions[*b], viewport),
                ) else {
                    continue;
                };
                painter.line_segment([start, end], Stroke::new(1.5, Color32::from_rgb(80, 150, 230)));
            }
        }
    }

    fn paint_miller_planes(&self, viewport: Rect, painter: &egui::Painter, visuals: &egui::Visuals) {
        let Some(cell) = self.scene.cell else {
            return;
        };
        for (h, k, l) in &self.miller_planes {
            let Some(corners) = miller_plane(cell, *h, *k, *l) else {
                continue;
            };
            let points = corners
                .iter()
                .filter_map(|corner| self.camera.project(*corner, viewport).map(|(p, _)| p))
                .collect::<Vec<_>>();
            if points.len() == 4 {
                painter.add(egui::Shape::convex_polygon(
                    points,
                    Color32::from_rgba_unmultiplied(255, 200, 60, 35),
                    Stroke::new(1.5, visuals.warn_fg_color),
                ));
                if let Some(center) = crate::measure::centroid(corners.as_ref())
                    && let Some((screen, _)) = self.camera.project(center, viewport)
                {
                    painter.text(
                        screen,
                        Align2::CENTER_CENTER,
                        format!("({h}{k}{l})"),
                        FontId::proportional(11.0),
                        visuals.warn_fg_color,
                    );
                }
            }
        }
    }
}
