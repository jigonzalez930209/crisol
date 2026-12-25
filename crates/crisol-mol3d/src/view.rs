//! The interactive 3D viewport widget.

use crisol_chem_core::{AtomId, ChemSelection, SelectionMode};
use egui::{Color32, Key, PointerButton, Rect, Response, Sense, Ui, Vec2, vec2};

use crate::biomol::{Interaction, RibbonMesh};
use crate::camera::{Camera3D, Projection3D};
use crate::color::ColorScheme;
use crate::crystal::Polyhedron;
use crate::math::Vec3;
use crate::measure::Measurement;
use crate::representation::RepresentationSet;
use crate::scene::Mol3dScene;
use crate::spatial::{CULLING_THRESHOLD, SpatialGrid};
use crate::volume::SurfaceMesh;

mod overlay;
mod paint;

pub(crate) use overlay::{OverlayColors, Triangle, light};

/// Which renderer draws the atoms.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Renderer3D {
    /// The CPU painter: the reference and the fallback.
    #[default]
    Cpu,
    /// GPU sphere impostors through `egui_wgpu`; requires the `gpu` feature.
    Gpu,
}

/// Appearance options for the 3D viewport.
#[derive(Clone, Debug, PartialEq)]
pub struct Mol3dStyle {
    /// Background color; `None` uses the egui canvas color.
    pub background: Option<Color32>,
    /// Bond line width in points.
    pub bond_width: f32,
    /// Multiplier for atom display radius.
    pub atom_scale: f64,
    /// Dim distant atoms.
    pub depth_cue: bool,
    /// Draw the crystal cell edges.
    pub show_cell: bool,
    /// Draw the crystallographic `a`, `b`, and `c` axes.
    pub show_axes: bool,
    /// Polyhedron fill opacity in `[0, 1]`.
    pub polyhedron_opacity: f32,
    /// Atom renderer.
    pub renderer: Renderer3D,
}

impl Default for Mol3dStyle {
    fn default() -> Self {
        Self {
            background: None,
            bond_width: 2.0,
            atom_scale: 1.0,
            depth_cue: true,
            show_cell: true,
            show_axes: true,
            polyhedron_opacity: 0.22,
            renderer: Renderer3D::Cpu,
        }
    }
}

/// Which primary-button gestures an editor keeps from the viewport.
#[derive(Clone, Copy, Default)]
pub(crate) struct Claim {
    /// Do not orbit or pan with this drag.
    pub drag: bool,
    /// Do not select or refit on this click.
    pub click: bool,
}

/// What the 3D viewport did this frame.
pub struct Mol3dResponse {
    /// The viewport response.
    pub response: Response,
    /// The atom under the pointer, if any.
    pub hovered: Option<AtomId>,
    /// The selection changed.
    pub selection_changed: bool,
}

/// An interactive 3D molecular viewport.
pub struct Mol3dView {
    /// The scene.
    pub scene: Mol3dScene,
    /// The orbit camera.
    pub camera: Camera3D,
    /// The shared selection.
    pub selection: ChemSelection,
    /// Appearance.
    pub style: Mol3dStyle,
    /// Default representation and per-selection overrides.
    pub representations: RepresentationSet,
    /// Atom color scheme.
    pub color_scheme: ColorScheme,
    /// Measurements drawn over the scene.
    pub measurements: Vec<Measurement>,
    /// Coordination polyhedra drawn over the scene.
    pub polyhedra: Vec<Polyhedron>,
    /// Miller planes `(h, k, l)` drawn through the cell.
    pub miller_planes: Vec<(i32, i32, i32)>,
    /// Accessible probe points highlighting pores.
    pub pore_points: Vec<Vec3>,
    /// Cartoon ribbons for protein backbones.
    pub ribbons: Vec<RibbonMesh>,
    /// Non-covalent interactions drawn as dashed lines.
    pub interactions: Vec<Interaction>,
    /// Isosurfaces and other translucent triangle meshes.
    pub surfaces: Vec<SurfaceLayer>,
    /// Spatial index for frustum culling on large scenes.
    spatial: Option<SpatialGrid>,
    spatial_fingerprint: u64,
    #[cfg(feature = "gpu")]
    gpu_pick: crate::gpu::PickState,
}

/// A translucent triangle surface with its own color.
#[derive(Clone, Debug, PartialEq)]
pub struct SurfaceLayer {
    /// Geometry.
    pub mesh: SurfaceMesh,
    /// RGBA fill color.
    pub color: [u8; 4],
}

impl Mol3dView {
    /// A viewport fitted to `scene`.
    pub fn new(scene: Mol3dScene) -> Self {
        let mut view = Self {
            scene,
            camera: Camera3D::default(),
            selection: ChemSelection::new(),
            style: Mol3dStyle::default(),
            representations: RepresentationSet::default(),
            color_scheme: ColorScheme::default(),
            measurements: Vec::new(),
            polyhedra: Vec::new(),
            miller_planes: Vec::new(),
            pore_points: Vec::new(),
            ribbons: Vec::new(),
            interactions: Vec::new(),
            surfaces: Vec::new(),
            spatial: None,
            spatial_fingerprint: 0,
            #[cfg(feature = "gpu")]
            gpu_pick: crate::gpu::PickState::default(),
        };
        view.fit(Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(800.0, 600.0)));
        view
    }

    /// Frame the whole scene, with its cell when that is drawn.
    pub fn fit(&mut self, viewport: Rect) {
        if let Some(mut bounds) = self.scene.bounds() {
            let edges = if self.style.show_cell {
                self.scene.cell_edges()
            } else {
                Vec::new()
            };
            for corner in edges.into_iter().flatten().filter(|corner| corner.is_finite()) {
                for (axis, value) in [corner.x, corner.y, corner.z].into_iter().enumerate() {
                    bounds[axis] = bounds[axis].min(value);
                    bounds[axis + 3] = bounds[axis + 3].max(value);
                }
            }
            self.camera.fit(bounds, viewport);
        }
    }

    /// Switch the projection while preserving the target.
    pub fn set_projection(&mut self, projection: Projection3D) {
        self.camera.set_projection(projection);
    }

    /// Draw and interact with the viewport.
    pub fn show(&mut self, ui: &mut Ui) -> Mol3dResponse {
        self.show_claiming(ui, |_, _, _| Claim::default()).0
    }

    /// [`Self::show`], letting an editor keep the primary button for itself. Also returns
    /// the viewport rectangle.
    pub(crate) fn show_claiming(
        &mut self,
        ui: &mut Ui,
        claim: impl FnOnce(&Self, Rect, &Response) -> Claim,
    ) -> (Mol3dResponse, Rect) {
        let available = ui.available_size();
        let (viewport, response) = ui.allocate_exact_size(
            vec2(available.x.max(240.0), available.y.max(200.0)),
            Sense::click_and_drag(),
        );
        let pointer = response.hover_pos();
        let hovered = pointer.and_then(|pointer| self.pick_atom(viewport, pointer));

        let mut selection_changed = false;
        #[cfg(feature = "gpu")]
        if let Some((mode, target)) = self.gpu_pick.take_result() {
            let before = self.selection.clone();
            match target {
                Some(crate::gpu::PickTarget::Atom(atom)) => self.selection.select_atom(atom, mode),
                Some(crate::gpu::PickTarget::Bond(bond)) => self.selection.select_bond(bond, mode),
                None if mode == SelectionMode::Replace => self.selection.clear(),
                None => {}
            }
            selection_changed = self.selection != before;
        }
        #[cfg(feature = "gpu")]
        if let Some((mode, pointer, pick_viewport)) = self.gpu_pick.take_fallback() {
            let before = self.selection.clone();
            if let Some(atom) = self.pick_atom(pick_viewport, pointer) {
                self.selection.select_atom(atom, mode);
            } else if let Some(bond) = self.scene.pick_bond(self.camera, pick_viewport, pointer, 7.0) {
                self.selection.select_bond(bond, mode);
            } else if mode == SelectionMode::Replace {
                self.selection.clear();
            }
            selection_changed |= self.selection != before;
        }

        let claim = claim(self, viewport, &response);
        if response.dragged() && !(claim.drag && response.dragged_by(PointerButton::Primary)) {
            let delta = response.drag_delta();
            let pan = response.dragged_by(PointerButton::Middle) || ui.input(|input| input.modifiers.shift);
            if pan {
                self.camera.pan(delta, viewport);
            } else {
                self.camera.orbit(delta);
            }
        }
        if response.hovered() {
            // A pinch, or a scroll with the zoom modifier, arrives as a zoom factor.
            let (scroll, pinch) = ui.input(|input| (input.smooth_scroll_delta.y, input.zoom_delta()));
            if scroll != 0.0 || pinch != 1.0 {
                self.camera.zoom((f64::from(scroll) * 0.002).exp() * f64::from(pinch));
                ui.ctx().input_mut(|input| input.smooth_scroll_delta = Vec2::ZERO);
            }
        }
        if response.double_clicked() && !claim.click {
            self.fit(viewport);
        }

        if response.clicked()
            && !claim.click
            && let Some(pointer) = pointer
        {
            let before = self.selection.clone();
            let (shift, command) = ui.input(|input| (input.modifiers.shift, input.modifiers.command));
            let mode = if command {
                SelectionMode::Toggle
            } else if shift {
                SelectionMode::Add
            } else {
                SelectionMode::Replace
            };
            #[cfg(feature = "gpu")]
            let gpu_pick = self.style.renderer == Renderer3D::Gpu && crate::gpu::supports_gpu_picking();
            #[cfg(not(feature = "gpu"))]
            let gpu_pick = false;
            if gpu_pick {
                #[cfg(feature = "gpu")]
                self.gpu_pick.schedule(pointer, viewport, mode, ui.ctx());
            } else if let Some(atom) = self.pick_atom(viewport, pointer) {
                self.selection.select_atom(atom, mode);
            } else if let Some(bond) = self.scene.pick_bond(self.camera, viewport, pointer, 7.0) {
                self.selection.select_bond(bond, mode);
            } else if mode == SelectionMode::Replace {
                self.selection.clear();
            }
            selection_changed |= self.selection != before;
        }
        // Escape belongs to whatever the pointer is over: a dialog, another view.
        if response.hovered() && ui.input(|input| input.key_pressed(Key::Escape)) {
            let before = self.selection.clone();
            self.selection.clear();
            selection_changed |= self.selection != before;
        }

        let culls = self.scene.atoms.len() >= CULLING_THRESHOLD;
        let fingerprint = if culls { position_fingerprint(&self.scene) } else { 0 };
        if !culls {
            self.spatial = None;
        } else if self.spatial.is_none() || self.spatial_fingerprint != fingerprint {
            let extent = self.scene.bounds().map_or(8.0, |bounds| {
                Vec3::new(bounds[3] - bounds[0], bounds[4] - bounds[1], bounds[5] - bounds[2]).length()
            });
            self.spatial = Some(SpatialGrid::build(&self.scene, (extent / 24.0).max(0.5)));
            self.spatial_fingerprint = fingerprint;
        }
        let visible = self
            .spatial
            .as_ref()
            .map(|grid| grid.visible(&self.scene, self.camera, viewport));
        self.paint(ui, viewport, hovered, visible.as_deref());
        let shown = Mol3dResponse {
            response,
            hovered,
            selection_changed,
        };
        (shown, viewport)
    }

    /// The atom drawn under `pointer`. Atoms a representation shows only as bonds
    /// can still be picked at their joint.
    pub fn pick_atom(&self, viewport: Rect, pointer: egui::Pos2) -> Option<AtomId> {
        self.scene.pick_sized(self.camera, viewport, pointer, |atom| {
            let representation = self.representations.for_atom(atom.id);
            let drawn = representation.atom_radius(atom) * self.style.atom_scale;
            drawn.max(representation.bond_radius()).max(0.2)
        })
    }

    /// Forget the spatial index after the scene was replaced.
    pub(crate) fn reset_index(&mut self) {
        self.spatial = None;
    }

    /// Drop everything that describes the previous scene: its atom ids mean nothing in
    /// the new one.
    pub(crate) fn forget_scene(&mut self) {
        self.selection.clear();
        self.representations.clear_rules();
        self.measurements.clear();
        self.polyhedra.clear();
        self.miller_planes.clear();
        self.pore_points.clear();
        self.ribbons.clear();
        self.interactions.clear();
        self.surfaces.clear();
        self.reset_index();
    }

    fn push_measurement(&mut self, measurement: Measurement) {
        const MAX_MEASUREMENTS: usize = 1_000;
        if self.measurements.len() >= MAX_MEASUREMENTS {
            self.measurements.remove(0);
        }
        self.measurements.push(measurement);
    }

    /// Measure the distance between two atoms and draw it.
    pub fn measure_distance(&mut self, a: AtomId, b: AtomId) -> Option<f64> {
        let measurement = Measurement::Distance { a, b };
        let value = measurement.evaluate(&self.scene)?;
        self.push_measurement(measurement);
        Some(value.value)
    }

    /// Measure the bond angle at `b` and draw it.
    pub fn measure_angle(&mut self, a: AtomId, b: AtomId, c: AtomId) -> Option<f64> {
        let measurement = Measurement::Angle { a, b, c };
        let value = measurement.evaluate(&self.scene)?;
        self.push_measurement(measurement);
        Some(value.value)
    }

    /// Measure the dihedral `a-b-c-d` and draw it.
    pub fn measure_dihedral(&mut self, a: AtomId, b: AtomId, c: AtomId, d: AtomId) -> Option<f64> {
        let measurement = Measurement::Dihedral { a, b, c, d };
        let value = measurement.evaluate(&self.scene)?;
        self.push_measurement(measurement);
        Some(value.value)
    }

    /// The mean plane of the selected atoms, or `None` when they are missing.
    pub fn add_plane(&mut self, atoms: Vec<AtomId>) -> Option<()> {
        let value = Measurement::Plane { atoms: atoms.clone() }.evaluate(&self.scene)?;
        self.push_measurement(Measurement::Plane { atoms });
        let _ = value;
        Some(())
    }

    /// Expand the current scene into a supercell, replacing it.
    pub fn expand_supercell(&mut self, na: usize, nb: usize, nc: usize) {
        let expanded = self.scene.supercell(na, nb, nc);
        // A scene without a cell, or too large to repeat, comes back as it was.
        if expanded.atoms.len() != self.scene.atoms.len() {
            self.scene = expanded;
            self.forget_scene();
            self.fit(Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(800.0, 600.0)));
        }
    }

    /// Detect coordination polyhedra around the given metal symbols.
    pub fn toggle_polyhedra(&mut self, metals: &[&str], cutoff: f64) {
        const MAX_POLYHEDRA: usize = 10_000;
        self.polyhedra = self.scene.coordination_polyhedra(metals, cutoff);
        self.polyhedra.truncate(MAX_POLYHEDRA);
    }

    /// Add a Miller plane, or remove it when it is already shown.
    pub fn toggle_miller_plane(&mut self, h: i32, k: i32, l: i32) {
        const MAX_PLANES: usize = 64;
        if let Some(index) = self.miller_planes.iter().position(|plane| *plane == (h, k, l)) {
            self.miller_planes.remove(index);
        } else {
            if self.miller_planes.len() >= MAX_PLANES {
                self.miller_planes.remove(0);
            }
            self.miller_planes.push((h, k, l));
        }
    }

    /// Sample accessible pore points with a probe radius and grid spacing.
    pub fn highlight_pores(&mut self, probe_radius: f64, spacing: f64) {
        const MAX_PORE_POINTS: usize = 1_000_000;
        self.pore_points = self.scene.pore_points(probe_radius, spacing);
        self.pore_points.truncate(MAX_PORE_POINTS);
    }

    /// Build cartoon ribbons from the current CA traces.
    pub fn show_cartoon(&mut self) {
        self.ribbons = crate::biomol::ribbon_meshes(&self.scene);
    }

    /// Detect and draw non-covalent interactions.
    pub fn show_interactions(&mut self) {
        const MAX_INTERACTIONS: usize = 100_000;
        self.interactions = crate::biomol::detect_interactions(&self.scene);
        self.interactions.truncate(MAX_INTERACTIONS);
    }

    /// Add a translucent surface layer.
    pub fn add_surface(&mut self, mesh: SurfaceMesh, color: [u8; 4]) {
        const MAX_SURFACES: usize = 16;
        if self.surfaces.len() >= MAX_SURFACES {
            self.surfaces.remove(0);
        }
        self.surfaces.push(SurfaceLayer { mesh, color });
    }

    /// Sample and display a hydrogen-like orbital isosurface.
    pub fn show_orbital(&mut self, kind: crate::volume::OrbitalKind, center: Vec3, isovalue: f64, resolution: usize) {
        let grid = crate::volume::orbital_grid(kind, center, 7.0, resolution);
        let positive = crate::volume::isosurface(&grid, isovalue);
        let negative = crate::volume::isosurface(&grid, -isovalue);
        if !positive.triangles.is_empty() {
            self.add_surface(positive, [80, 140, 255, 70]);
        }
        if !negative.triangles.is_empty() {
            self.add_surface(negative, [255, 90, 80, 70]);
        }
    }

    /// The world-space position of `id`.
    pub fn atom_position(&self, id: AtomId) -> Option<Vec3> {
        self.scene.atom(id).map(|atom| atom.position)
    }
}

/// A number that changes when an atom moves, for the index built from the positions.
fn position_fingerprint(scene: &Mol3dScene) -> u64 {
    scene.atoms.iter().fold(scene.atoms.len() as u64, |hash, atom| {
        [atom.position.x, atom.position.y, atom.position.z]
            .iter()
            .fold(hash, |hash, value| {
                (hash.rotate_left(5) ^ value.to_bits()).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            })
    })
}

#[cfg(test)]
mod tests;
