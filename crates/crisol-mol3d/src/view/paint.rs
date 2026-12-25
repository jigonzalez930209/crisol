//! Painting for the 3D viewport.

use crisol_chem_core::AtomId;
use egui::{Align2, Color32, FontId, Rect, Stroke, Ui, vec2};

mod solids;

use super::Mol3dView;
#[cfg(feature = "gpu")]
use super::Renderer3D;
use crate::crystal::{CellAxes, miller_polygon};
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
        for point in &self.pore_points {
            if let Some((screen, _)) = self.camera.project(*point, viewport) {
                painter.circle_filled(screen, 1.6, Color32::from_rgba_unmultiplied(80, 200, 255, 120));
            }
        }

        self.paint_solids(viewport, hovered, visuals, &painter, visible, !gpu_atoms);
        self.paint_miller_labels(viewport, &painter, visuals);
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

    fn paint_miller_labels(&self, viewport: Rect, painter: &egui::Painter, visuals: &egui::Visuals) {
        let Some(cell) = self.scene.cell else {
            return;
        };
        for (h, k, l) in &self.miller_planes {
            if let Some(center) = crate::measure::centroid(&miller_polygon(cell, *h, *k, *l))
                && let Some((screen, _)) = self.camera.project(center, viewport)
            {
                painter.text(
                    screen,
                    Align2::CENTER_CENTER,
                    plane_label([*h, *k, *l]),
                    FontId::proportional(11.0),
                    visuals.warn_fg_color,
                );
            }
        }
    }
}

/// `(110)`, with blanks where running the indices together would be ambiguous.
fn plane_label(indices: [i32; 3]) -> String {
    let plain = indices.iter().all(|index| (0..10).contains(index));
    let texts = indices.map(|index| index.to_string());
    format!("({})", texts.join(if plain { "" } else { " " }))
}

#[cfg(test)]
mod tests {
    #[test]
    fn negative_and_long_indices_are_kept_apart() {
        assert_eq!(super::plane_label([1, 1, 0]), "(110)");
        assert_eq!(super::plane_label([1, -1, 0]), "(1 -1 0)");
        assert_eq!(super::plane_label([12, 0, 0]), "(12 0 0)");
    }
}
