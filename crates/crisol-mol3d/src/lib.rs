//! A 3D molecular and crystal viewport for crisol.
//!
//! The viewport uses the shared [`crisol_chem_core`] molecule, ids, and selection:
//!
//! - [`scene`]: atoms, bonds, radii, and cell edges.
//! - [`math`]: a small quaternion/vector layer used by the camera.
//! - [`camera`]: an arcball orbit camera with perspective and orthographic projection.
//! - [`view`]: a depth-sorted `egui::Painter` viewport with picking and selection.
//! - [`render`]: headless figures.
//!
//! With the `gpu` feature the atoms and bonds are ray-traced on the GPU; [`view`] is the
//! reference renderer and the fallback.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod actions;
pub mod biomol;
pub mod builder;
pub mod camera;
pub mod cif;
pub mod color;
pub mod crystal;
pub mod descriptor;
pub mod formats;
#[cfg(feature = "gpu")]
pub mod gpu;
mod lattice;
pub mod math;
pub mod measure;
pub mod render;
pub mod representation;
pub mod scene;
pub mod spatial;
mod sticks;
pub mod surface;
pub mod trajectory;
pub mod view;
pub mod volume;

pub use actions::{ActionOutcome, Mol3dAction};
pub use biomol::{BackboneTrace, Interaction, InteractionKind, SecondaryStructure, detect_interactions, ribbon_meshes};
pub use builder::{BuildTool, Mol3dBuilder};
pub use camera::{Camera3D, Projection3D};
pub use cif::{SymmetryOperation, parse_cif, parse_operation};
pub use color::ColorScheme;
pub use crisol_chem_core::{AtomId, BondId, ChemSelection, Element, SelectionMode};
pub use crystal::{CellAxes, Polyhedron, miller_plane, miller_polygon};
pub use descriptor::SceneDescriptor;
pub use formats::{FormatError, parse_mmcif, parse_mol, parse_pdb, parse_poscar, parse_xyz};
#[cfg(feature = "gpu")]
pub use gpu::set_output_format;
pub use math::{Quat, Vec3};
pub use measure::{Measurement, MeasurementValue};
pub use render::{ClipPlane, RenderOptions, render_png, render_rgba};
pub use representation::{Representation, RepresentationSet};
pub use scene::{Atom3D, Bond3D, Mol3dScene, Residue3D};
pub use spatial::SpatialGrid;
pub use surface::{cell_from_vectors, smoothed_surface_grid, surface_grid};
pub use trajectory::{Trajectory, TrajectoryPlayer, VibrationalMode, animate_mode, parse_extended_xyz};
pub use view::{Mol3dResponse, Mol3dStyle, Mol3dView, Renderer3D};
pub use volume::{OrbitalKind, SurfaceMesh, VolumeGrid, isosurface, orbital_grid, parse_cube};
