//! The `@`, `@@`, `/` and `\` marks of a SMILES, drawn as wedges and cis or trans.

use std::collections::{BTreeMap, BTreeSet};

use crisol_chem_core::stereo::{can_be_cis_or_trans, clockwise, same_side};
use crisol_chem_core::{AtomId, BondOrder, BondStereo, Molecule};

use crate::document::Molecule2D;

/// A neighbour of an atom, in the order the SMILES names them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Neighbor {
    Atom(usize),
    /// The hydrogen inside the atom's brackets.
    Hydrogen,
    /// A ring closure whose partner has not been read yet.
    Ring(u8),
}

/// What the parser notes for stereochemistry.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Marks {
    /// The `/` (`true`) or `\` waiting for its second atom.
    pub pending: Option<bool>,
    /// `@@` or `@`, by atom.
    pub clockwise: Vec<Option<bool>>,
    neighbors: Vec<Vec<Neighbor>>,
    /// The mark an open ring closure carried.
    ring_marks: BTreeMap<u8, bool>,
    /// `(first, second, rising)` of every marked bond, as written.
    directions: Vec<(usize, usize, bool)>,
}

impl Marks {
    /// Note a new atom, bonded to `previous`.
    pub fn atom(&mut self, previous: Option<usize>, atom: usize, hydrogen: bool) {
        let mut own = previous.map(Neighbor::Atom).into_iter().collect::<Vec<_>>();
        if hydrogen {
            own.push(Neighbor::Hydrogen);
        }
        self.neighbors.push(own);
        if let Some(previous) = previous {
            self.neighbors[previous].push(Neighbor::Atom(atom));
            if let Some(rising) = self.pending {
                self.directions.push((previous, atom, rising));
            }
        }
        self.pending = None;
    }

    pub fn open(&mut self, number: u8, atom: usize) {
        self.neighbors[atom].push(Neighbor::Ring(number));
        if let Some(rising) = self.pending {
            self.ring_marks.insert(number, rising);
        }
    }

    pub fn close(&mut self, number: u8, opener: usize, atom: usize) {
        if let Some(slot) = self.neighbors[opener]
            .iter_mut()
            .find(|n| **n == Neighbor::Ring(number))
        {
            *slot = Neighbor::Atom(atom);
        }
        self.neighbors[atom].push(Neighbor::Atom(opener));
        if let Some(rising) = self.ring_marks.remove(&number) {
            self.directions.push((opener, atom, rising));
        } else if let Some(rising) = self.pending {
            self.directions.push((atom, opener, rising));
        }
    }

    /// Make the laid-out `molecule`, whose parsed atoms are `ids`, say what the marks say.
    pub fn apply(&self, molecule: &mut Molecule2D, ids: &[AtomId]) {
        self.apply_double_bonds(molecule, ids);
        self.apply_centers(molecule, ids);
    }

    fn apply_double_bonds(&self, molecule: &mut Molecule2D, ids: &[AtomId]) {
        // The side of a substituent relative to its end of the bond: a mark says the
        // second atom written is above (`/`) or below the first.
        let side = |end: usize| {
            self.directions.iter().find_map(|(first, second, rising)| {
                if *first == end {
                    Some((*second, *rising))
                } else {
                    (*second == end).then_some((*first, !*rising))
                }
            })
        };
        let doubles = molecule
            .bonds
            .iter()
            .filter(|bond| bond.order == BondOrder::Double)
            .map(|bond| (bond.id, bond.a, bond.b))
            .collect::<Vec<_>>();
        for (bond, a, b) in doubles {
            if !can_be_cis_or_trans(molecule, bond) {
                continue;
            }
            let index = |id| ids.iter().position(|candidate| *candidate == id);
            let (Some(first), Some(second)) = (index(a), index(b)) else {
                continue;
            };
            let (Some((near, near_up)), Some((far, far_up))) = (side(first), side(second)) else {
                continue;
            };
            if same_side(molecule, a, b, ids[near], ids[far]).is_some_and(|drawn| drawn != (near_up == far_up)) {
                mirror_side(molecule, a, b);
            }
        }
    }

    fn apply_centers(&self, molecule: &mut Molecule2D, ids: &[AtomId]) {
        for (index, wanted) in self.clockwise.iter().enumerate() {
            let (Some(wanted), Some(&center)) = (wanted, ids.get(index)) else {
                continue;
            };
            // The hydrogen atoms added for the brackets are the neighbours not parsed.
            let hydrogen = molecule.neighbors(center).into_iter().find(|id| !ids.contains(id));
            let order = self.neighbors[index]
                .iter()
                .map(|neighbor| match neighbor {
                    Neighbor::Atom(other) => ids.get(*other).copied(),
                    _ => hydrogen,
                })
                .collect::<Vec<_>>();
            let Ok(order) = <[Option<AtomId>; 4]>::try_from(order) else {
                continue;
            };
            mark_center(molecule, center, &order, *wanted);
        }
    }
}

/// Put a wedge or a hash on one bond of `center` so that it reads as `wanted`.
pub(crate) fn mark_center(molecule: &mut Molecule2D, center: AtomId, order: &[Option<AtomId>; 4], wanted: bool) {
    let degree = |molecule: &Molecule, id| molecule.neighbors(id).len();
    let mut candidates = order.iter().flatten().copied().collect::<Vec<_>>();
    // A bond to a hydrogen or a chain end reads best; one already marked is kept free.
    candidates.sort_by_key(|id| {
        let element = molecule.atom(*id).map_or(0, |atom| atom.element.atomic_number());
        (degree(molecule, *id) > 1, element != 1)
    });
    for other in candidates {
        let Some((bond, order_of, taken)) = molecule
            .bond_between(center, other)
            .map(|bond| (bond.id, bond.order, bond.stereo != BondStereo::None))
        else {
            continue;
        };
        if taken || order_of != BondOrder::Single {
            continue;
        }
        // A wedge starts at its `a` atom, which must be the centre.
        molecule.remove_bond(bond);
        let Ok(bond) = molecule.add_bond(center, other, order_of) else {
            continue;
        };
        for stereo in [BondStereo::Wedge, BondStereo::Hash] {
            if let Some(bond) = molecule.bonds.iter_mut().find(|candidate| candidate.id == bond) {
                bond.stereo = stereo;
            }
            if clockwise(molecule, center, order) == Some(wanted) {
                return;
            }
        }
        if let Some(bond) = molecule.bonds.iter_mut().find(|candidate| candidate.id == bond) {
            bond.stereo = BondStereo::None;
        }
    }
}

/// Mirror everything on the `b` side of the double bond through its axis.
pub(crate) fn mirror_side(molecule: &mut Molecule2D, a: AtomId, b: AtomId) {
    let mut side = BTreeSet::from([b]);
    let mut pending = vec![b];
    while let Some(atom) = pending.pop() {
        for next in molecule.neighbors(atom) {
            if next == a && atom == b {
                continue;
            }
            if next == a {
                return;
            }
            if side.insert(next) {
                pending.push(next);
            }
        }
    }
    let (Some(origin), Some(end)) = (
        molecule.atom(a).map(|x| x.position),
        molecule.atom(b).map(|x| x.position),
    ) else {
        return;
    };
    let axis = [end[0] - origin[0], end[1] - origin[1]];
    let length = axis[0].hypot(axis[1]);
    if length < 1e-9 {
        return;
    }
    let axis = axis.map(|value| value / length);
    for id in side {
        if let Some(atom) = molecule.atom_mut(id) {
            let arm = [atom.position[0] - origin[0], atom.position[1] - origin[1]];
            let along = arm[0] * axis[0] + arm[1] * axis[1];
            atom.position[0] = origin[0] + 2.0 * along * axis[0] - arm[0];
            atom.position[1] = origin[1] + 2.0 * along * axis[1] - arm[1];
        }
    }
}
