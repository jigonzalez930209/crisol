//! The stereo marks of a SMILES being written.

use std::collections::BTreeMap;

use crate::model::{BondOrder, Molecule};
use crate::stereo::{can_be_cis_or_trans, clockwise, has_wedge, same_side};
use crate::valence::implicit_hydrogens;

/// The spanning forest the writer walks, by atom and bond index.
pub(super) struct Tree<'a> {
    pub adjacency: &'a [Vec<(usize, usize)>],
    pub children: &'a [Vec<(usize, usize)>],
    pub closures: &'a [Vec<usize>],
    pub roots: &'a [usize],
}

/// `@` or `@@` for an atom a wedge or hash starts at, given the atom written before it.
pub(super) fn chirality(
    molecule: &Molecule,
    tree: &Tree<'_>,
    atom: usize,
    parent: Option<usize>,
) -> Option<&'static str> {
    let center = molecule.atoms[atom].id;
    if !has_wedge(molecule, center) {
        return None;
    }
    let hydrogens = implicit_hydrogens(molecule, center);
    // The lone pair of a sulfoxide or a phosphine has the place of a hydrogen.
    let lone_pair = hydrogens == 0
        && tree.adjacency[atom].len() == 3
        && matches!(molecule.atoms[atom].element.symbol(), "S" | "Se" | "P" | "As");
    let hidden = hydrogens + usize::from(lone_pair);
    let id = |index: usize| Some(molecule.atoms[index].id);
    // The order a reader sees: the previous atom, the hydrogen in the brackets, the ring
    // closures, then the branches and the chain.
    let mut order = parent.map(id).into_iter().collect::<Vec<_>>();
    order.extend(std::iter::repeat_n(None, hidden));
    order.extend(tree.closures[atom].iter().filter_map(|bond| {
        let (other, _) = tree.adjacency[atom].iter().find(|(_, candidate)| candidate == bond)?;
        Some(id(*other))
    }));
    order.extend(tree.children[atom].iter().map(|(child, _)| id(*child)));
    let order: [_; 4] = order.try_into().ok()?;
    clockwise(molecule, center, &order).map(|clockwise| if clockwise { "@@" } else { "@" })
}

/// Which single bonds are written `/` (`true`) or `\` (`false`) to fix the double bonds.
pub(super) fn directions(molecule: &Molecule, tree: &Tree<'_>) -> BTreeMap<usize, bool> {
    // The tree bonds as written: who comes first.
    let mut written = BTreeMap::new();
    let mut pending = tree.roots.to_vec();
    while let Some(atom) = pending.pop() {
        for (child, bond) in &tree.children[atom] {
            written.insert(*bond, (atom, *child));
            pending.push(*child);
        }
    }
    let index = molecule
        .atoms
        .iter()
        .enumerate()
        .map(|(index, atom)| (atom.id, index))
        .collect::<BTreeMap<_, _>>();

    let mut marks = BTreeMap::<usize, bool>::new();
    for bond in &molecule.bonds {
        if !can_be_cis_or_trans(molecule, bond.id) {
            continue;
        }
        let (Some(&a), Some(&b)) = (index.get(&bond.a), index.get(&bond.b)) else {
            continue;
        };
        // One marked substituent per end; a bond already marked for a neighbouring
        // double bond is reused, so that conjugated chains agree.
        let pick = |end: usize, other_end: usize| {
            let candidates = tree.adjacency[end].iter().filter(|(other, bond)| {
                *other != other_end
                    && written.contains_key(bond)
                    && molecule
                        .bond_between(molecule.atoms[end].id, molecule.atoms[*other].id)
                        .is_some_and(|bond| bond.order == BondOrder::Single)
            });
            candidates
                .clone()
                .find(|(_, bond)| marks.contains_key(bond))
                .or_else(|| candidates.clone().next())
                .copied()
        };
        let (Some((near, near_bond)), Some((far, far_bond))) = (pick(a, b), pick(b, a)) else {
            continue;
        };
        let ids = |atom: usize| molecule.atoms[atom].id;
        let Some(together) = same_side(molecule, ids(a), ids(b), ids(near), ids(far)) else {
            continue;
        };
        // A mark says the second atom written is above (`/`) or below the first. Turn it
        // into the side of the substituent relative to its double-bond atom, and back.
        let side = |marks: &BTreeMap<usize, bool>, bond: usize, substituent: usize| {
            marks
                .get(&bond)
                .map(|rising| *rising == (written[&bond].1 == substituent))
        };
        let (near_side, far_side) = match (side(&marks, near_bond, near), side(&marks, far_bond, far)) {
            (Some(_), Some(_)) => continue,
            (Some(near_side), None) => (near_side, near_side == together),
            (None, Some(far_side)) => (far_side == together, far_side),
            (None, None) => (true, together),
        };
        for (bond, substituent, up) in [(near_bond, near, near_side), (far_bond, far, far_side)] {
            marks.insert(bond, up == (written[&bond].1 == substituent));
        }
    }
    marks
}
