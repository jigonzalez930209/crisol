//! Cahn-Ingold-Prelog descriptors: `R` and `S` of a centre, `E` and `Z` of a double bond.
//!
//! The substituents are ranked by the sequence rules 1 to 5 over the hierarchical digraph
//! of the molecule. Where only the last one tells them apart the unit is pseudoasymmetric.

mod branch;
mod digraph;
mod resonance;

use crisol_chem_core::stereo::{can_be_cis_or_trans, clockwise, same_side};
use crisol_chem_core::{AtomId, Bond, Molecule, implicit_hydrogens};

use digraph::{Digraph, ROOT};

/// The descriptor of a stereogenic unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Label {
    /// `R` of a centre, `Z` of a double bond.
    pub(crate) first: bool,
    /// Whether a mirror treats it unlike the others: it keeps the label of a centre, and
    /// changes that of a double bond.
    pub(crate) pseudo: bool,
}

impl Label {
    /// The one of `names` that it has: first, second, and the same two when pseudoasymmetric.
    pub(crate) fn name(self, names: [&str; 4]) -> &str {
        let [first, second, pseudo_first, pseudo_second] = names;
        match (self.first, self.pseudo) {
            (true, false) => first,
            (false, false) => second,
            (true, true) => pseudo_first,
            (false, true) => pseudo_second,
        }
    }
}

/// The arms of an atom that are ranked. `None` is a hydrogen that is not drawn, or else a
/// lone pair.
struct Arms {
    ids: Vec<Option<AtomId>>,
    hydrogen: bool,
}

impl Arms {
    fn of_centre(molecule: &Molecule, center: AtomId) -> Option<Self> {
        let atom = molecule.atom(center)?;
        let mut ids = molecule.neighbors(center).into_iter().map(Some).collect::<Vec<_>>();
        let hydrogens = implicit_hydrogens(molecule, center);
        let has_lone_pair = matches!(atom.element.symbol(), "S" | "Se" | "P" | "As");
        match (ids.len(), hydrogens) {
            (4, 0) => {}
            (3, 1) => ids.push(None),
            (3, 0) if has_lone_pair => ids.push(None),
            _ => return None,
        }
        Some(Self {
            ids,
            hydrogen: hydrogens == 1,
        })
    }

    /// The arms of one end of a double bond.
    fn of_end(molecule: &Molecule, end: AtomId, other: AtomId) -> Option<Self> {
        let ends = molecule.neighbors(end).into_iter().filter(|id| *id != other);
        let mut ids = ends.map(Some).collect::<Vec<_>>();
        let hydrogens = implicit_hydrogens(molecule, end);
        let is_carbon = molecule.atom(end)?.element.symbol() == "C";
        match (ids.len(), hydrogens) {
            (2, 0) => {}
            // The middle of an allene.
            (1, 0) if is_carbon => return None,
            // A hydrogen, or the lone pair of an imine.
            (1, 0 | 1) => ids.push(None),
            _ => return None,
        }
        Some(Self {
            ids,
            hydrogen: hydrogens == 1,
        })
    }
}

/// The arms of an atom, highest first.
struct Ranking {
    ids: Vec<Option<AtomId>>,
    /// Whether one pair of them differs only as an object and its mirror image do.
    mirrored: bool,
}

/// `R` or `S`; `None` when `center` is no stereocentre or the drawing does not tell.
pub(crate) fn centre(molecule: &Molecule, center: AtomId) -> Option<Label> {
    let arms = Arms::of_centre(molecule, center)?;
    centre_label(molecule, center, &rank(molecule, center, &arms)?)
}

/// `E` or `Z`.
pub(crate) fn double_bond(molecule: &Molecule, bond: &Bond) -> Option<Label> {
    if !can_be_cis_or_trans(molecule, bond.id) {
        return None;
    }
    let rank = |end, other| rank(molecule, end, &Arms::of_end(molecule, end, other)?);
    double_bond_label(
        molecule,
        [bond.a, bond.b],
        [&rank(bond.a, bond.b)?, &rank(bond.b, bond.a)?],
    )
}

fn centre_label(molecule: &Molecule, center: AtomId, ranking: &Ranking) -> Option<Label> {
    let &[a, b, c, lowest] = ranking.ids.as_slice() else {
        return None;
    };
    // Seen from the lowest, the turn is the opposite of the one seen with it behind.
    clockwise(molecule, center, &[lowest, a, b, c]).map(|turn| Label {
        first: !turn,
        pseudo: ranking.mirrored,
    })
}

fn double_bond_label(molecule: &Molecule, ends: [AtomId; 2], rankings: [&Ranking; 2]) -> Option<Label> {
    let [near, far] = rankings.map(|ranking| ranking.ids.first().copied().flatten());
    same_side(molecule, ends[0], ends[1], near?, far?).map(|first| Label {
        first,
        pseudo: rankings[0].mirrored != rankings[1].mirrored,
    })
}

/// The arms of `atom`, or `None` when two of them are alike.
fn rank(molecule: &Molecule, atom: AtomId, arms: &Arms) -> Option<Ranking> {
    // Most arms differ near the atom, and the whole digraph of a cage is large.
    let partners = resonance::partners(molecule);
    let mut depth = 2;
    loop {
        let mut digraph = Digraph::new(molecule, &partners, atom, depth)?;
        let ranking = digraph.rank(ROOT, arms);
        if ranking.is_some() {
            return ranking;
        }
        if !digraph.is_cut() {
            digraph.add_labels()?;
            return digraph.rank(ROOT, arms);
        }
        depth *= 2;
    }
}
