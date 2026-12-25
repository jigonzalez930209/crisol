//! Holding the engine to the stereochemistry of the drawing.
//!
//! `sci-form` does not follow SMILES neighbour order for every chiral centre, and reads
//! `/` and `\` one at a time, so the result is checked against the drawing and corrected.

use std::collections::BTreeSet;

use crisol_chem_core::stereo::{can_be_cis_or_trans, clockwise, has_wedge, same_side};
use crisol_chem_core::{AtomId, BondOrder, Molecule};
use sci_form_core::graph::{Bond, BondOrder as Order, BondStereo, ChiralType, Molecule as Graph};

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

/// A double bond inside a ring, which cannot be turned once the ring is there.
pub(crate) struct RingBond {
    pub a: AtomId,
    pub b: AtomId,
    near: AtomId,
    far: AtomId,
    together: bool,
}

/// The double bonds in rings that the drawing shows as cis or trans.
pub(crate) fn ring_bonds(drawing: &Molecule) -> Vec<RingBond> {
    let bonds = drawing.bonds.iter();
    bonds
        .filter(|bond| can_be_cis_or_trans(drawing, bond.id) && far_side(drawing, bond.a, bond.b).is_none())
        .filter_map(|bond| {
            let (near, far) = substituents(drawing, bond.a, bond.b)?;
            Some(RingBond {
                a: bond.a,
                b: bond.b,
                near,
                far,
                together: same_side(drawing, bond.a, bond.b, near, far)?,
            })
        })
        .collect()
}

impl RingBond {
    pub fn is_kept(&self, shaped: &Molecule) -> bool {
        same_side(shaped, self.a, self.b, self.near, self.far) == Some(self.together)
    }

    fn joins(&self, ends: [Option<AtomId>; 2]) -> bool {
        ends == [Some(self.a), Some(self.b)] || ends == [Some(self.b), Some(self.a)]
    }
}

/// Keep the marks of the double bonds in rings only, and return those of this graph:
/// [`turn_double_bonds`] sees to the rest. The bonds of an aromatic ring are not double,
/// whatever Kekulé structure the drawing has.
pub(crate) fn forget_bond_stereo<'a>(
    graph: &mut Graph,
    ids: &[AtomId],
    ring_bonds: &'a [RingBond],
) -> Vec<&'a RingBond> {
    let mut own = Vec::new();
    each_bond(graph, ids, |bond, ends| {
        let drawn = ring_bonds.iter().find(|drawn| drawn.joins(ends));
        match drawn.filter(|_| bond.order != Order::Aromatic) {
            None => bond.stereo = BondStereo::None,
            Some(drawn) => {
                own.push(drawn);
                if bond.stereo == BondStereo::None {
                    bond.stereo = if drawn.together { BondStereo::Z } else { BondStereo::E };
                }
            }
        }
    });
    own
}

/// Call `change` with each bond of the graph and its ends.
fn each_bond(graph: &mut Graph, ids: &[AtomId], mut change: impl FnMut(&mut Bond, [Option<AtomId>; 2])) {
    for edge in graph.graph.edge_indices().collect::<Vec<_>>() {
        if let Some((a, b)) = graph.graph.edge_endpoints(edge) {
            let ends = [a, b].map(|node| ids.get(node.index()).copied());
            change(&mut graph.graph[edge], ends);
        }
    }
}

/// Flip the mark of every double bond of `ring_bonds` that `shaped` got wrong, and say
/// whether any was.
pub(crate) fn retag_bonds(graph: &mut Graph, ids: &[AtomId], shaped: &Molecule, ring_bonds: &[&RingBond]) -> bool {
    let wrong = ring_bonds
        .iter()
        .filter(|bond| !bond.is_kept(shaped))
        .collect::<Vec<_>>();
    each_bond(graph, ids, |bond, ends| {
        if wrong.iter().any(|drawn| drawn.joins(ends)) {
            bond.stereo = match bond.stereo {
                BondStereo::Z => BondStereo::E,
                _ => BondStereo::Z,
            };
        }
    });
    !wrong.is_empty()
}

/// A neighbour of each end of a double bond.
fn substituents(drawing: &Molecule, a: AtomId, b: AtomId) -> Option<(AtomId, AtomId)> {
    let substituent = |end: AtomId, other: AtomId| drawing.neighbors(end).into_iter().find(|id| *id != other);
    Some((substituent(a, b)?, substituent(b, a)?))
}

/// The atoms on the `b` side of the `a`–`b` bond, or `None` when the bond is in a ring.
fn far_side(molecule: &Molecule, a: AtomId, b: AtomId) -> Option<BTreeSet<AtomId>> {
    let mut side = BTreeSet::from([b]);
    let mut pending = vec![b];
    while let Some(atom) = pending.pop() {
        for next in molecule.neighbors(atom) {
            if next == a && atom != b {
                return None;
            }
            if next != a && side.insert(next) {
                pending.push(next);
            }
        }
    }
    Some(side)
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
        let Some((near, far)) = substituents(drawing, bond.a, bond.b) else {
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
    let Some(side) = far_side(molecule, a, b) else {
        return;
    };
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
