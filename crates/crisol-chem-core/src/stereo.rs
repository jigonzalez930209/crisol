//! Reading stereochemistry from a drawing or a 3D structure.
//!
//! A drawing is flat: the document's `y` axis points up and `z` toward the reader, so a
//! wedge lifts its far end and a hash lowers it.

use crate::id::{AtomId, BondId};
use crate::model::{BondOrder, BondStereo, Molecule};

type Vector = [f64; 3];

/// Rings smaller than this hold their double bonds cis, so nothing needs saying.
const SMALLEST_FREE_RING: usize = 8;

/// Whether every atom lies in the drawing plane.
pub fn is_flat(molecule: &Molecule) -> bool {
    molecule.atoms.iter().all(|atom| atom.position[2].abs() < 1e-6)
}

/// Whether a wedge or a hash starts at `center`.
pub fn has_wedge(molecule: &Molecule, center: AtomId) -> bool {
    molecule
        .bonds
        .iter()
        .any(|bond| bond.a == center && matches!(bond.stereo, BondStereo::Wedge | BondStereo::Hash))
}

/// The chirality of `center` seen through its neighbours in `order`, where `None` stands
/// for a hydrogen that is not drawn.
///
/// `Some(true)` means that, looking from the first neighbour toward the centre, the others
/// turn clockwise (`@@` in SMILES). `None` when the drawing does not tell.
pub fn clockwise(molecule: &Molecule, center: AtomId, order: &[Option<AtomId>; 4]) -> Option<bool> {
    if order.iter().filter(|neighbour| neighbour.is_none()).count() > 1 {
        return None;
    }
    let origin = molecule.atom(center)?.position;
    let flat = is_flat(molecule);
    let mut arms = [[0.0; 3]; 4];
    let mut sum = [0.0; 3];
    for (arm, neighbour) in arms.iter_mut().zip(order) {
        let Some(id) = neighbour else {
            continue;
        };
        let mut direction = unit(sub(molecule.atom(*id)?.position, origin))?;
        if flat {
            let stereo = molecule
                .bond_between(center, *id)
                .filter(|bond| bond.a == center)
                .map(|bond| bond.stereo);
            direction[2] = match stereo {
                Some(BondStereo::Wedge) => 1.0,
                Some(BondStereo::Hash) => -1.0,
                _ => 0.0,
            };
        }
        for axis in 0..3 {
            sum[axis] += direction[axis];
        }
        *arm = direction;
    }
    // The hydrogen that is not drawn points away from the three that are.
    if let Some(missing) = order.iter().position(Option::is_none) {
        arms[missing] = sum.map(|value| -value);
    }
    let [a, b, c] = [1, 2, 3].map(|index| sub(arms[index], arms[0]));
    let volume = dot(a, cross(b, c));
    (volume.abs() > 0.05).then_some(volume > 0.0)
}

/// Whether `near`, on atom `a`, and `far`, on atom `b`, are on the same side of the
/// double bond `a`=`b`. `None` when either is too close to the axis to tell.
pub fn same_side(molecule: &Molecule, a: AtomId, b: AtomId, near: AtomId, far: AtomId) -> Option<bool> {
    let at = |id| molecule.atom(id).map(|atom| atom.position);
    let axis = unit(sub(at(b)?, at(a)?))?;
    let across = |end: AtomId, substituent: AtomId| {
        let arm = unit(sub(at(substituent)?, at(end)?))?;
        let along = dot(arm, axis);
        let across = sub(arm, axis.map(|value| value * along));
        (dot(across, across) > 0.04).then_some(across)
    };
    let side = dot(across(a, near)?, across(b, far)?);
    (side.abs() > 0.01).then_some(side > 0.0)
}

/// Whether a double bond can have cis and trans forms: it is double, not drawn as
/// unknown, and in no small ring.
pub fn can_be_cis_or_trans(molecule: &Molecule, bond: BondId) -> bool {
    let Some(bond) = molecule.bond(bond) else {
        return false;
    };
    let unknown = molecule.bonds.iter().any(|other| {
        matches!(other.stereo, BondStereo::Either | BondStereo::Wavy)
            && [other.a, other.b].iter().any(|end| *end == bond.a || *end == bond.b)
    });
    bond.order == BondOrder::Double && !unknown && !in_small_ring(molecule, bond.a, bond.b)
}

fn in_small_ring(molecule: &Molecule, a: AtomId, b: AtomId) -> bool {
    let mut seen = std::collections::BTreeSet::from([a]);
    let mut frontier = vec![a];
    // A path of n bonds back to `b`, plus the bond itself, is a ring of n + 1 atoms.
    for _ in 1..SMALLEST_FREE_RING - 1 {
        let mut next = Vec::new();
        for atom in frontier {
            for neighbour in molecule.neighbors(atom) {
                if atom == a && neighbour == b {
                    continue;
                }
                if neighbour == b {
                    return true;
                }
                if seen.insert(neighbour) {
                    next.push(neighbour);
                }
            }
        }
        frontier = next;
    }
    false
}

fn sub(a: Vector, b: Vector) -> Vector {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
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

fn unit(vector: Vector) -> Option<Vector> {
    let length = dot(vector, vector).sqrt();
    (length > 1e-9).then(|| vector.map(|value| value / length))
}
