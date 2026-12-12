//! Turning implied hydrogens into atoms.

use crisol_chem_core::{AtomId, BondOrder, Element, Molecule, implicit_hydrogens};

/// A hydrogen bond length, in ångström.
const BOND: f64 = 1.09;

/// Add the hydrogens the valences of `molecule` imply, and return their ids.
///
/// Each one starts on the far side of its parent from the other neighbours, a little out
/// of plane, which is a good enough guess for an optimizer to finish.
pub fn add_hydrogens(molecule: &mut Molecule) -> Vec<AtomId> {
    let Some(hydrogen) = Element::from_symbol("H") else {
        return Vec::new();
    };
    let heavy = molecule.atoms.iter().map(|atom| atom.id).collect::<Vec<_>>();
    let mut added = Vec::new();
    for parent in heavy {
        let count = implicit_hydrogens(molecule, parent);
        let Some(center) = molecule.atom(parent).map(|atom| atom.position) else {
            continue;
        };
        let away = away_from_neighbours(molecule, parent, center);
        for index in 0..count {
            // Spread the hydrogens on a cone around the free direction.
            let turn = std::f64::consts::TAU * index as f64 / count as f64 + 0.5;
            let (side, up) = perpendiculars(away);
            let spread = if count > 1 { 0.8 } else { 0.2 };
            let direction = normalize(
                [0, 1, 2].map(|axis| away[axis] + spread * (turn.cos() * side[axis] + turn.sin() * up[axis])),
            );
            let id = molecule.add_atom(hydrogen, [0, 1, 2].map(|axis| center[axis] + BOND * direction[axis]));
            if molecule.add_bond(parent, id, BondOrder::Single).is_ok() {
                added.push(id);
            }
        }
    }
    added
}

fn away_from_neighbours(molecule: &Molecule, parent: AtomId, center: [f64; 3]) -> [f64; 3] {
    let mut sum = [0.0; 3];
    for bond in &molecule.bonds {
        let other = match parent {
            id if id == bond.a => bond.b,
            id if id == bond.b => bond.a,
            _ => continue,
        };
        if let Some(atom) = molecule.atom(other) {
            let toward = normalize([0, 1, 2].map(|axis| atom.position[axis] - center[axis]));
            for axis in 0..3 {
                sum[axis] -= toward[axis];
            }
        }
    }
    normalize(sum)
}

/// A unit vector along `vector`, or the x axis when it has no direction.
fn normalize(vector: [f64; 3]) -> [f64; 3] {
    let length = vector.iter().map(|value| value * value).sum::<f64>().sqrt();
    if length < 1e-6 {
        [1.0, 0.0, 0.0]
    } else {
        vector.map(|value| value / length)
    }
}

fn perpendiculars(axis: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    let cross = |a: [f64; 3], b: [f64; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let helper = if axis[2].abs() < 0.9 {
        [0.0, 0.0, 1.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let side = normalize(cross(axis, helper));
    (side, normalize(cross(axis, side)))
}
