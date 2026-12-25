//! The sticks that draw a bond, shared by every renderer.

use std::collections::HashMap;

use crisol_chem_core::{AtomId, BondOrder};

use crate::math::Vec3;
use crate::representation::RepresentationSet;
use crate::scene::{Atom3D, Bond3D, Mol3dScene};

/// One straight piece of a bond, within the half that belongs to one of its atoms.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Stick {
    /// End nearer the first atom.
    pub a: Vec3,
    /// End nearer the second atom.
    pub b: Vec3,
    /// Radius in Angstrom.
    pub radius: f64,
    /// Whether it belongs to the half of the first atom.
    pub first: bool,
}

/// Atoms and neighbours by id, built once per frame.
pub(crate) struct Sticks<'a> {
    atoms: HashMap<AtomId, &'a Atom3D>,
    /// Neighbours of the atoms that hold a bond with a direction, and whether through an
    /// aromatic bond.
    neighbors: HashMap<AtomId, Vec<(AtomId, bool)>>,
}

impl<'a> Sticks<'a> {
    pub fn new(scene: &'a Mol3dScene) -> Self {
        let mut neighbors = HashMap::<AtomId, Vec<(AtomId, bool)>>::new();
        if scene.bonds.iter().any(|bond| has_plane(bond.order)) {
            for bond in &scene.bonds {
                let aromatic = bond.order == BondOrder::Aromatic;
                neighbors.entry(bond.a).or_default().push((bond.b, aromatic));
                neighbors.entry(bond.b).or_default().push((bond.a, aromatic));
            }
        }
        Self {
            atoms: scene.atoms.iter().map(|atom| (atom.id, atom)).collect(),
            neighbors,
        }
    }

    /// The two atoms of a bond.
    pub fn ends(&self, bond: &Bond3D) -> Option<(&'a Atom3D, &'a Atom3D)> {
        Some((*self.atoms.get(&bond.a)?, *self.atoms.get(&bond.b)?))
    }

    /// The pieces of `bond` for a single bond of `radius`, seen along `forward`.
    pub fn of(&self, bond: &Bond3D, radius: f64, forward: Vec3) -> Vec<Stick> {
        let Some((a, b)) = self.ends(bond) else {
            return Vec::new();
        };
        let axis = b.position - a.position;
        if axis.length() <= 1.0e-6 {
            return Vec::new();
        }
        let side = self
            .plane_side(bond, axis.normalized())
            .unwrap_or_else(|| across(axis, forward));
        // (offset along `side`, radius, dashes)
        let strokes: &[(f64, f64, usize)] = match bond.order {
            BondOrder::Double => &[(-0.85, 0.5, 1), (0.85, 0.5, 1)],
            BondOrder::Triple => &[(-1.2, 0.4, 1), (0.0, 0.4, 1), (1.2, 0.4, 1)],
            BondOrder::Aromatic => &[(0.0, 0.75, 1), (1.65, 0.45, 3)],
            BondOrder::Dative => &[(0.0, 0.6, 3)],
            _ => &[(0.0, 1.0, 1)],
        };
        let mut sticks = Vec::new();
        for (offset, scale, dashes) in strokes {
            let shift = side * (offset * radius);
            let point = |t: f64| a.position + axis * t + shift;
            for half in 0..2 {
                for dash in 0..*dashes {
                    // Dashes fill 60 % of their share of the half.
                    let fill = if *dashes > 1 { 0.6 } else { 1.0 };
                    let share = 0.5 / *dashes as f64;
                    let start = 0.5 * f64::from(half) + share * (dash as f64 + (1.0 - fill) * 0.5);
                    sticks.push(Stick {
                        a: point(start),
                        b: point(start + share * fill),
                        radius: radius * scale,
                        first: half == 0,
                    });
                }
            }
        }
        sticks
    }

    /// The pieces of `bond` as its atoms are drawn: each half has the thickness of the
    /// representation of its own atom, times `scale`, and none where that shows no bonds.
    pub fn drawn(&self, bond: &Bond3D, representations: &RepresentationSet, scale: f64, forward: Vec3) -> Vec<Stick> {
        let half = |atom: AtomId, first: bool| {
            let representation = representations.for_atom(atom);
            representation.shows_bonds().then(|| {
                let radius = (representation.bond_radius() * scale).max(0.02);
                self.of(bond, radius, forward)
                    .into_iter()
                    .filter(move |stick| stick.first == first)
            })
        };
        half(bond.a, true)
            .into_iter()
            .flatten()
            .chain(half(bond.b, false).into_iter().flatten())
            .collect()
    }

    /// The direction across a multiple bond in the plane of its neighbours, on the side
    /// of the ring when it is aromatic.
    fn plane_side(&self, bond: &Bond3D, axis: Vec3) -> Option<Vec3> {
        if !has_plane(bond.order) {
            return None;
        }
        let aromatic = bond.order == BondOrder::Aromatic;
        [(bond.a, bond.b), (bond.b, bond.a)]
            .into_iter()
            .flat_map(|(from, other)| {
                let origin = self.atoms.get(&from).map(|atom| atom.position);
                self.neighbors
                    .get(&from)
                    .into_iter()
                    .flatten()
                    .filter(move |(id, ring)| *id != other && (*ring || !aromatic))
                    .filter_map(move |(id, _)| Some(self.atoms.get(id)?.position - origin?))
            })
            .map(|toward| toward - axis * toward.dot(axis))
            .find(|side| side.length() > 0.2)
            .map(Vec3::normalized)
    }
}

fn has_plane(order: BondOrder) -> bool {
    matches!(order, BondOrder::Double | BondOrder::Aromatic)
}

/// A unit vector across `axis` that a viewer looking along `forward` sees in full.
fn across(axis: Vec3, forward: Vec3) -> Vec3 {
    let side = axis.cross(forward);
    if side.length() > 1.0e-6 * axis.length() {
        return side.normalized();
    }
    let up = Vec3::new(0.0, 1.0, 0.0);
    let side = axis.cross(up);
    if side.length() > 1.0e-6 * axis.length() {
        side.normalized()
    } else {
        Vec3::new(1.0, 0.0, 0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crisol_chem_core::{BondId, Element};

    fn benzene() -> Mol3dScene {
        let mut scene = Mol3dScene::default();
        let carbon = Element::from_symbol("C").expect("C");
        let ids = [0, 1, 2, 3, 4, 5].map(|index| {
            let angle = f64::from(index) * std::f64::consts::FRAC_PI_3;
            scene.push_atom(carbon, [1.4 * angle.cos(), 1.4 * angle.sin(), 0.0])
        });
        for index in 0..6 {
            scene.bonds.push(Bond3D {
                id: BondId::new(index as u32 + 1, 1),
                a: ids[index],
                b: ids[(index + 1) % 6],
                order: BondOrder::Aromatic,
            });
        }
        scene
    }

    #[test]
    fn the_dashed_side_of_an_aromatic_bond_is_inside_the_ring() {
        let scene = benzene();
        let sticks = Sticks::new(&scene);
        for bond in &scene.bonds {
            let pieces = sticks.of(bond, 0.13, Vec3::new(0.3, 0.2, -1.0));
            let (dashes, solid) = pieces.iter().partition::<Vec<_>, _>(|stick| stick.radius < 0.08);
            assert_eq!((solid.len(), dashes.len()), (2, 6));
            let reach = |stick: &Stick| ((stick.a + stick.b) * 0.5).length();
            let outer = solid.iter().copied().map(reach).fold(f64::INFINITY, f64::min);
            assert!(dashes.iter().all(|dash| reach(dash) < outer && dash.a.z.abs() < 1.0e-9));
        }
    }

    #[test]
    fn the_sticks_of_a_multiple_bond_do_not_touch() {
        let mut scene = benzene();
        for order in [BondOrder::Double, BondOrder::Triple] {
            scene.bonds.truncate(1);
            scene.bonds[0].order = order;
            let pieces = Sticks::new(&scene).of(&scene.bonds[0], 0.13, Vec3::new(0.0, 0.0, -1.0));
            let first = pieces.iter().filter(|stick| stick.first).collect::<Vec<_>>();
            assert_eq!(first.len(), usize::from(order.strokes()));
            for pair in first.windows(2) {
                assert!((pair[0].a - pair[1].a).length() > 1.2 * (pair[0].radius + pair[1].radius));
            }
        }
    }
}
