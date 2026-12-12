//! Holding the engine to the stereochemistry of the drawing.
//!
//! `sci-form` 3.1 does not follow SMILES neighbour order for every chiral centre, and reads
//! `/` and `\` one at a time, so the result is checked against the drawing and corrected.

use std::collections::BTreeSet;

use crisol_chem_core::stereo::{can_be_cis_or_trans, clockwise, has_wedge, same_side};
use crisol_chem_core::{AtomId, BondOrder, Molecule};
use sci_form_core::graph::{BondStereo, ChiralType, Molecule as Graph};

/// A chiral centre of the drawing: its neighbours and how they turn.
pub(crate) struct Center {
    pub atom: AtomId,
    order: [Option<AtomId>; 4],
    clockwise: bool,
}

/// The centres a wedge or a hash specifies.
pub(crate) fn centers(drawing: &Molecule) -> Vec<Center> {
    drawing
        .atoms
        .iter()
        .filter(|atom| has_wedge(drawing, atom.id))
        .filter_map(|atom| {
            let mut order = drawing.neighbors(atom.id).into_iter().map(Some).collect::<Vec<_>>();
            if order.len() == 3 {
                order.push(None);
            }
            let order: [_; 4] = order.try_into().ok()?;
            let clockwise = clockwise(drawing, atom.id, &order)?;
            Some(Center {
                atom: atom.id,
                order,
                clockwise,
            })
        })
        .collect()
}

/// Leave the double bonds to [`turn_double_bonds`].
pub(crate) fn forget_bond_stereo(graph: &mut Graph) {
    for bond in graph.graph.edge_weights_mut() {
        bond.stereo = BondStereo::None;
    }
}

/// Flip the chirality tag of every centre of `centers` that `shaped` got wrong, and say
/// whether any was.
pub(crate) fn retag(graph: &mut Graph, ids: &[AtomId], shaped: &Molecule, centers: &[&Center]) -> bool {
    let mut wrong = false;
    for center in centers {
        let Some(node) = graph
            .graph
            .node_indices()
            .find(|node| ids.get(node.index()) == Some(&center.atom))
        else {
            continue;
        };
        if clockwise(shaped, center.atom, &center.order) == Some(center.clockwise) {
            continue;
        }
        wrong = true;
        let tag = &mut graph.graph[node].chiral_tag;
        *tag = match tag {
            ChiralType::TetrahedralCW => ChiralType::TetrahedralCCW,
            _ => ChiralType::TetrahedralCW,
        };
    }
    wrong
}

/// Turn half a turn the end of each double bond whose sides differ from the drawing. A
/// rigid rotation about the bond keeps every length, angle and chirality.
pub(crate) fn turn_double_bonds(drawing: &Molecule, shaped: &mut Molecule) {
    for bond in &drawing.bonds {
        if bond.order != BondOrder::Double || !can_be_cis_or_trans(drawing, bond.id) {
            continue;
        }
        let substituent = |end: AtomId, other: AtomId| drawing.neighbors(end).into_iter().find(|id| *id != other);
        let (Some(near), Some(far)) = (substituent(bond.a, bond.b), substituent(bond.b, bond.a)) else {
            continue;
        };
        let wanted = same_side(drawing, bond.a, bond.b, near, far);
        if wanted.is_none() || same_side(shaped, bond.a, bond.b, near, far) == wanted {
            continue;
        }
        rotate_half_turn(shaped, bond.a, bond.b);
    }
}

/// Rotate everything on the `b` side of the `a`–`b` bond by 180° about it.
fn rotate_half_turn(molecule: &mut Molecule, a: AtomId, b: AtomId) {
    let mut side = BTreeSet::from([b]);
    let mut pending = vec![b];
    while let Some(atom) = pending.pop() {
        for next in molecule.neighbors(atom) {
            // Reaching `a` another way means the bond is in a ring: leave it be.
            if next == a && atom != b {
                return;
            }
            if next != a && side.insert(next) {
                pending.push(next);
            }
        }
    }
    let (Some(from), Some(to)) = (
        molecule.atom(a).map(|x| x.position),
        molecule.atom(b).map(|x| x.position),
    ) else {
        return;
    };
    let axis = [0, 1, 2].map(|i| to[i] - from[i]);
    let length = axis.iter().map(|v| v * v).sum::<f64>().sqrt();
    if length < 1e-9 {
        return;
    }
    let axis = axis.map(|v| v / length);
    for id in side {
        if let Some(atom) = molecule.atom_mut(id) {
            let arm = [0, 1, 2].map(|i| atom.position[i] - from[i]);
            let along = (0..3).map(|i| arm[i] * axis[i]).sum::<f64>();
            atom.position = [0, 1, 2].map(|i| from[i] + 2.0 * along * axis[i] - arm[i]);
        }
    }
}

/// Whether every centre of the drawing kept its chirality.
pub(crate) fn kept(shaped: &Molecule, centers: &[Center]) -> bool {
    centers
        .iter()
        .all(|center| clockwise(shaped, center.atom, &center.order) == Some(center.clockwise))
}
