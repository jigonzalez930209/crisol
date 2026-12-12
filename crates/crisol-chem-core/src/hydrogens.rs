//! Implied hydrogens as real atoms, placed with ideal bond geometry.

use crate::element::Element;
use crate::id::AtomId;
use crate::model::{BondOrder, Molecule};
use crate::valence::implicit_hydrogens;

type Vector = [f64; 3];

/// The angle between two bonds of a tetrahedral centre.
const TETRAHEDRAL: f64 = 1.910_633_236;

/// The usual length of a bond between two elements, in ångström.
pub fn bond_length(a: Element, b: Element, order: BondOrder) -> f64 {
    let single = a.covalent_radius() + b.covalent_radius();
    single
        * match order {
            BondOrder::Double => 0.87,
            BondOrder::Triple => 0.78,
            BondOrder::Aromatic => 0.92,
            _ => 1.0,
        }
}

/// Unit vectors for `count` new bonds of `atom`, pointing where its geometry is free.
///
/// The geometry follows the bond orders already there: linear next to a triple bond or two
/// doubles, trigonal next to a double or aromatic bond, tetrahedral otherwise.
pub fn open_directions(molecule: &Molecule, atom: AtomId, count: usize) -> Vec<Vector> {
    let Some(center) = molecule.atom(atom).map(|atom| atom.position) else {
        return Vec::new();
    };
    let neighbours = molecule.neighbors(atom);
    let orders = neighbours
        .iter()
        .filter_map(|other| molecule.bond_between(atom, *other))
        .map(|bond| bond.order)
        .collect::<Vec<_>>();
    let triple = orders.contains(&BondOrder::Triple);
    let doubles = orders.iter().filter(|order| **order == BondOrder::Double).count();
    let flat = doubles == 1 || orders.contains(&BondOrder::Aromatic);
    let linear = triple || doubles > 1;
    let bonds = neighbours
        .iter()
        .filter_map(|other| molecule.atom(*other))
        .map(|other| unit(sub(other.position, center)))
        .collect::<Vec<_>>();

    let mut free = match bonds.as_slice() {
        [] if linear => vec![[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0]],
        [] => {
            let k = 1.0 / 3f64.sqrt();
            vec![[k, k, k], [-k, -k, k], [-k, k, -k], [k, -k, -k]]
        }
        [only] if linear => vec![scale(*only, -1.0)],
        [only] => {
            // Turn around the bond so that the new ones are staggered against (or, on a
            // flat centre, in the plane of) what the neighbour already carries.
            let reference = neighbour_reference(molecule, atom, neighbours[0], *only);
            let side = unit(sub(reference, scale(*only, dot(reference, *only))));
            let up = cross(*only, side);
            let (angle, turns): (f64, &[f64]) = if flat {
                (std::f64::consts::TAU / 3.0, &[180.0, 0.0])
            } else {
                (TETRAHEDRAL, &[180.0, 60.0, -60.0])
            };
            turns
                .iter()
                .map(|turn| {
                    let turn = turn.to_radians();
                    let across = add(scale(side, turn.cos()), scale(up, turn.sin()));
                    add(scale(*only, angle.cos()), scale(across, angle.sin()))
                })
                .collect()
        }
        [first, second] => {
            let away = unit_or(scale(add(*first, *second), -1.0), perpendicular(*first));
            if flat || linear {
                vec![away]
            } else {
                let normal = unit_or(cross(*first, *second), perpendicular(away));
                let half = TETRAHEDRAL / 2.0;
                [1.0, -1.0]
                    .map(|sign| add(scale(away, half.cos()), scale(normal, sign * half.sin())))
                    .to_vec()
            }
        }
        many => {
            let sum = many.iter().fold([0.0; 3], |sum, bond| add(sum, *bond));
            let normal = unit_or(cross(sub(many[1], many[0]), sub(many[2], many[0])), [0.0, 0.0, 1.0]);
            vec![unit_or(scale(sum, -1.0), normal)]
        }
    };
    // More bonds than the geometry has places for: fan them out so none coincide.
    let mut extra = 0;
    while free.len() < count {
        let turn = 2.4 * f64::from(extra);
        free.push(unit([turn.cos(), turn.sin(), 0.5 - 0.3 * f64::from(extra % 4)]));
        extra += 1;
    }
    free.truncate(count);
    free
}

/// Add the hydrogens the valence of `atom` implies, and return their ids.
pub fn add_hydrogens_to(molecule: &mut Molecule, atom: AtomId) -> Vec<AtomId> {
    let count = implicit_hydrogens(molecule, atom);
    let (Some(hydrogen), Some(parent)) = (Element::from_symbol("H"), molecule.atom(atom).cloned()) else {
        return Vec::new();
    };
    let length = bond_length(parent.element, hydrogen, BondOrder::Single);
    let mut added = Vec::with_capacity(count);
    // The directions are all computed before any hydrogen is added, so they agree.
    for direction in open_directions(molecule, atom, count) {
        let id = molecule.add_atom(hydrogen, add(parent.position, scale(direction, length)));
        if molecule.add_bond(atom, id, BondOrder::Single).is_ok() {
            added.push(id);
        }
    }
    added
}

/// Add every implied hydrogen of `molecule`, and return their ids.
pub fn add_hydrogens(molecule: &mut Molecule) -> Vec<AtomId> {
    let atoms = molecule.atoms.iter().map(|atom| atom.id).collect::<Vec<_>>();
    atoms
        .into_iter()
        .flat_map(|atom| add_hydrogens_to(molecule, atom))
        .collect()
}

/// A direction across the `bond` from `atom` to `neighbour`, taken from another bond of
/// the neighbour when it has one.
fn neighbour_reference(molecule: &Molecule, atom: AtomId, neighbour: AtomId, bond: Vector) -> Vector {
    let fallback = perpendicular(bond);
    let Some(origin) = molecule.atom(neighbour).map(|atom| atom.position) else {
        return fallback;
    };
    molecule
        .neighbors(neighbour)
        .into_iter()
        .filter(|other| *other != atom)
        .filter_map(|other| molecule.atom(other))
        .map(|other| unit(sub(other.position, origin)))
        .find(|direction| dot(*direction, bond).abs() < 0.99)
        .unwrap_or(fallback)
}

fn add(a: Vector, b: Vector) -> Vector {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: Vector, b: Vector) -> Vector {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scale(a: Vector, factor: f64) -> Vector {
    a.map(|value| value * factor)
}

fn dot(a: Vector, b: Vector) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Vector, b: Vector) -> Vector {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// A unit vector along `vector`, or `fallback` when it has no direction.
fn unit_or(vector: Vector, fallback: Vector) -> Vector {
    let length = dot(vector, vector).sqrt();
    if length < 1e-6 {
        fallback
    } else {
        scale(vector, 1.0 / length)
    }
}

fn unit(vector: Vector) -> Vector {
    unit_or(vector, [1.0, 0.0, 0.0])
}

fn perpendicular(axis: Vector) -> Vector {
    let helper = if axis[1].abs() < 0.9 {
        [0.0, 1.0, 0.0]
    } else {
        [0.0, 0.0, 1.0]
    };
    unit(cross(axis, helper))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn angle(molecule: &Molecule, center: AtomId, a: AtomId, b: AtomId) -> f64 {
        let at = |id| molecule.atom(id).expect("atom").position;
        let (a, b) = (unit(sub(at(a), at(center))), unit(sub(at(b), at(center))));
        dot(a, b).clamp(-1.0, 1.0).acos().to_degrees()
    }

    fn pair(element: &str, order: BondOrder) -> (Molecule, AtomId, AtomId) {
        let element = Element::from_symbol(element).expect("element");
        let mut molecule = Molecule::new();
        let a = molecule.add_atom(element, [0.0; 3]);
        let b = molecule.add_atom(element, [bond_length(element, element, order), 0.0, 0.0]);
        molecule.add_bond(a, b, order).expect("bond");
        (molecule, a, b)
    }

    #[test]
    fn a_lone_carbon_becomes_a_tetrahedron() {
        let mut molecule = Molecule::new();
        let carbon = molecule.add_atom(Element::from_symbol("C").expect("carbon"), [1.0, 2.0, 3.0]);
        let added = add_hydrogens(&mut molecule);
        assert_eq!(added.len(), 4);
        for (i, a) in added.iter().enumerate() {
            for b in &added[i + 1..] {
                assert!((angle(&molecule, carbon, *a, *b) - 109.47).abs() < 0.1);
            }
        }
    }

    #[test]
    fn ethene_is_flat_and_ethyne_is_straight() {
        let (mut ethene, a, b) = pair("C", BondOrder::Double);
        assert_eq!(add_hydrogens(&mut ethene).len(), 4);
        let z = ethene.atoms[2].position;
        let normal = unit(cross(
            sub(ethene.atoms[1].position, ethene.atoms[0].position),
            sub(z, [0.0; 3]),
        ));
        for atom in &ethene.atoms {
            assert!(dot(atom.position, normal).abs() < 1e-6, "ethene is planar");
        }
        let hydrogen = ethene.neighbors(a).into_iter().find(|id| *id != b).expect("hydrogen");
        assert!((angle(&ethene, a, b, hydrogen) - 120.0).abs() < 0.1);

        let (mut ethyne, a, b) = pair("C", BondOrder::Triple);
        let added = add_hydrogens(&mut ethyne);
        assert_eq!(added.len(), 2);
        assert!((angle(&ethyne, a, b, added[0]) - 180.0).abs() < 0.1);
    }

    #[test]
    fn ethane_is_staggered() {
        let (mut ethane, a, b) = pair("C", BondOrder::Single);
        let added = add_hydrogens(&mut ethane);
        assert_eq!(added.len(), 6);
        // Anti and gauche hydrogens only: none eclipses one on the other carbon.
        for first in &added[..3] {
            for second in &added[3..] {
                let at = |id| ethane.atom(id).expect("atom").position;
                let gap = sub(at(*first), at(*second));
                assert!(dot(gap, gap).sqrt() > 2.4, "eclipsed: {a:?} {b:?}");
            }
        }
    }
}
