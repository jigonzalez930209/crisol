//! Common valences, and the hydrogens they imply.

use crate::element::Element;
use crate::id::AtomId;
use crate::model::{BondOrder, Molecule};

/// Atoms whose common valence is exceeded by their bond orders.
pub fn valence_issues(molecule: &Molecule) -> Vec<(AtomId, i16)> {
    let mut issues = Vec::new();
    for atom in &molecule.atoms {
        let Some(target) = target_valence(atom.element, atom.charge) else {
            continue;
        };
        let Some(bonded) = bonded_valence(molecule, atom.id, atom.element) else {
            continue;
        };
        if bonded > target {
            issues.push((atom.id, bonded - target));
        }
    }
    issues
}

/// The valence used by one atom in its bonds, or `None` when it cannot be known.
///
/// Aromatic bonds count 1.5, so a carbon shared by two rings (three aromatic bonds) sums
/// to 4.5; rounding that up to 5 reported a valence error on every naphthalene. It uses
/// one sigma bond per neighbour plus the single pi bond a carbon contributes, so the sum
/// is truncated for carbon. Aromatic N, O, S, and Se need a Kekulé structure: `None`.
fn bonded_valence(molecule: &Molecule, id: AtomId, element: Element) -> Option<i16> {
    let mut sum = 0.0;
    let mut aromatic = false;
    for bond in molecule.bonds.iter().filter(|bond| bond.a == id || bond.b == id) {
        sum += f64::from(bond.order.order());
        aromatic |= bond.order == BondOrder::Aromatic;
    }
    if !aromatic {
        return Some(sum.round() as i16);
    }
    if matches!(element.atomic_number(), 7 | 8 | 16 | 34) {
        return None;
    }
    Some(sum.floor() as i16)
}

/// The hydrogens an atom carries without their being atoms of their own.
pub fn implicit_hydrogens(molecule: &Molecule, id: AtomId) -> usize {
    let Some(atom) = molecule.atom(id) else {
        return 0;
    };
    let Some(target) = target_valence(atom.element, atom.charge) else {
        return 0;
    };
    // An aromatic heteroatom cannot be given a hydrogen count without kekulizing the ring
    // (pyridine N has none, pyrrole N has one), so it gets none rather than a guess.
    let Some(bonded) = bonded_valence(molecule, id, atom.element) else {
        return 0;
    };
    usize::try_from((target - bonded).max(0)).unwrap_or(0)
}

/// The valence an atom of `element` with formal `charge` fills with bonds and hydrogens.
///
/// Charge moves the valence in opposite directions by group: boron gains a bond when it
/// is negative (BH4-), carbon and silicon lose one either way (a carbocation and a
/// carbanion are both trivalent), and the elements of groups 15-17 gain one when positive
/// (NH4+, H3O+) and lose one when negative (NH2-, OH-).
pub fn target_valence(element: Element, charge: i8) -> Option<i16> {
    let base = common_valence(element)?;
    let charge = i16::from(charge);
    let target = match element.atomic_number() {
        5 => base - charge,
        6 | 14 => base - charge.abs(),
        _ => base + charge,
    };
    Some(target.max(0))
}

fn common_valence(element: Element) -> Option<i16> {
    Some(match element.atomic_number() {
        1 => 1,
        5 => 3,
        6 => 4,
        7 => 3,
        8 => 2,
        9 => 1,
        14 => 4,
        15 => 3,
        16 => 2,
        17 => 1,
        34 => 2,
        35 => 1,
        53 => 1,
        _ => return None,
    })
}
