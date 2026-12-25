//! Common valences, and the hydrogens they imply.

use crate::element::Element;
use crate::id::AtomId;
use crate::kekule;
use crate::model::{BondOrder, Molecule};

/// Atoms with more bonds than any of their valences takes, and by how many.
///
/// Sulfur, phosphorus, silicon, selenium and the heavier halogens also have the expanded
/// valences of sulfones, phosphates and perchlorates, and a nitrogen with five bonds is
/// the uncharged way to draw a nitro group.
pub fn valence_issues(molecule: &Molecule) -> Vec<(AtomId, i16)> {
    let mut issues = Vec::new();
    for atom in &molecule.atoms {
        let Some(target) = target_valence(atom.element, atom.charge) else {
            continue;
        };
        let Some(bonded) = bonded_valence(molecule, atom.id, atom.element) else {
            continue;
        };
        if bonded <= target || (atom.element.atomic_number() == 7 && atom.charge == 0 && bonded == 5) {
            continue;
        }
        let highest = highest_valence(atom.element, atom.charge, target);
        // The hydrogens a drawing leaves out complete an odd count, except on a halogen,
        // which has none to give.
        let fits = bonded <= highest && (!is_halogen(atom.element) || (bonded - target) % 2 == 0);
        if !fits {
            let nearest = target + (highest.min(bonded) - target) / 2 * 2;
            issues.push((atom.id, bonded - nearest));
        }
    }
    issues
}

/// The valence used by one atom in its bonds, or `None` when it cannot be known.
///
/// Aromatic bonds count 1.5, so a carbon shared by two rings (three aromatic bonds) sums
/// to 4.5; rounding that up to 5 reported a valence error on every naphthalene. It uses
/// one sigma bond per neighbour plus the single pi bond a carbon contributes, so the sum
/// is truncated for carbon. Aromatic N, O, P, S, and Se need a Kekulé structure: `None`.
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
    if matches!(element.atomic_number(), 7 | 8 | 15 | 16 | 34) {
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
    let Some(bonded) = bonded_valence(molecule, id, atom.element) else {
        // Pyridine's nitrogen has no hydrogen and pyrrole's has one: the double bonds of
        // the whole ring system tell which this is.
        return usize::from(kekule::lacks_double_bond(molecule, id));
    };
    let mut target = target;
    if !is_halogen(atom.element) {
        let highest = highest_valence(atom.element, atom.charge, target);
        while target < bonded && target < highest {
            target += 2;
        }
    }
    usize::try_from((target - bonded).max(0)).unwrap_or(0)
}

/// The most bonds an atom below the second row makes: all its outer electrons, two at a
/// time above the common valence.
fn highest_valence(element: Element, charge: i8, common: i16) -> i16 {
    let outer = match element.atomic_number() {
        14 => 4,
        15 => 5,
        16 | 34 => 6,
        17 | 35 | 53 => 7,
        _ => return common,
    } - i16::from(charge);
    if (5..=7).contains(&outer) {
        outer.max(common)
    } else {
        common
    }
}

fn is_halogen(element: Element) -> bool {
    matches!(element.atomic_number(), 9 | 17 | 35 | 53)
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
