//! Instance construction from the scene.

use egui::Rect;

use crisol_chem_core::{AtomId, BondId};

use super::{BOND_BIT, BondInstance, Instance};
use crate::camera::Camera3D;
use crate::math::Vec3;
use crate::scene::Mol3dScene;
use crate::sticks::Sticks;

/// Build sphere and bond instances plus their pick-id tables.
#[allow(clippy::too_many_arguments)]
pub(super) fn build(
    scene: &Mol3dScene,
    camera: Camera3D,
    viewport: Rect,
    scale: f64,
    representations: &crate::representation::RepresentationSet,
    colors: crate::color::ColorScheme,
    style: &crate::view::Mol3dStyle,
) -> (Vec<Instance>, Vec<BondInstance>, Vec<AtomId>, Vec<BondId>) {
    let mut spheres = Vec::new();
    let mut atom_ids = Vec::new();
    for atom in &scene.atoms {
        let representation = representations.for_atom(atom.id);
        // An atom shown only by its bonds is a ball as wide as they are: a joint that can be
        // picked, and all there is of an ion with no bonds.
        let radius = if representation.shows_atoms() {
            representation.atom_radius(atom) * scale
        } else {
            (representation.bond_radius() * f64::from(style.bond_width) * 0.5).max(0.02)
        };
        let Some((_, depth)) = camera.project(atom.position, viewport) else {
            continue;
        };
        let [r, g, b] = colors.color(atom);
        let pick = atom_ids.len() as u32 + 1;
        atom_ids.push(atom.id);
        spheres.push((
            depth,
            Instance {
                center: [atom.position.x as f32, atom.position.y as f32, atom.position.z as f32],
                radius: radius as f32,
                color: [f32::from(r) / 255.0, f32::from(g) / 255.0, f32::from(b) / 255.0, 1.0],
                pick,
                _pad: [0; 3],
            },
        ));
    }
    spheres.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut bonds = Vec::new();
    let mut bond_ids = Vec::new();
    let sticks = Sticks::new(scene);
    let thickness = f64::from(style.bond_width) * 0.5;
    let point = |point: Vec3| [point.x as f32, point.y as f32, point.z as f32];
    for bond in &scene.bonds {
        let Some((a, b)) = sticks.ends(bond) else {
            continue;
        };
        let pieces = sticks.drawn(bond, representations, thickness, camera.forward());
        if pieces.is_empty() {
            continue;
        }
        let pick = BOND_BIT | (bond_ids.len() as u32 + 1);
        bond_ids.push(bond.id);
        for stick in pieces {
            let [red, green, blue] = colors.color(if stick.first { a } else { b });
            bonds.push(BondInstance {
                a: point(stick.a),
                _pad0: 0.0,
                b: point(stick.b),
                radius: stick.radius as f32,
                color: [
                    f32::from(red) / 255.0,
                    f32::from(green) / 255.0,
                    f32::from(blue) / 255.0,
                    1.0,
                ],
                pick,
                _pad1: [0; 3],
            });
        }
    }
    (
        spheres.into_iter().map(|(_, instance)| instance).collect(),
        bonds,
        atom_ids,
        bond_ids,
    )
}
