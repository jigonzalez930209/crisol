//! Double bonds that have no fixed place, in aromatic rings and in those drawn as one
//! Kekulé structure.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crisol_chem_core::{AtomId, BondOrder, Molecule, implicit_hydrogens};

/// The atoms that the double bond of each delocalized atom may go to.
pub(super) type Partners = BTreeMap<AtomId, BTreeSet<AtomId>>;

pub(super) fn partners(molecule: &Molecule) -> Partners {
    let mut partners = Partners::new();
    let mut join = |a: AtomId, b: AtomId| {
        partners.entry(a).or_default().insert(b);
        partners.entry(b).or_default().insert(a);
    };
    for bond in &molecule.bonds {
        if bond.order == BondOrder::Aromatic
            && takes_double_bond(molecule, bond.a)
            && takes_double_bond(molecule, bond.b)
        {
            join(bond.a, bond.b);
        }
    }
    let kekule = Kekule::new(molecule);
    for bond in molecule.bonds.iter().filter(|bond| bond.order == BondOrder::Single) {
        for (a, b) in kekule.cycle(bond.a, bond.b).unwrap_or_default() {
            join(a, b);
        }
    }
    partners
}

/// Whether an atom of an aromatic bond has a double bond of the ring in some Kekulé
/// structure.
fn takes_double_bond(molecule: &Molecule, id: AtomId) -> bool {
    let Some(atom) = molecule.atom(id) else {
        return false;
    };
    let mut bonds = molecule.bonds.iter();
    let outside = bonds.any(|bond| bond.order == BondOrder::Double && (bond.a == id || bond.b == id));
    let arms = molecule.neighbors(id).len() + implicit_hydrogens(molecule, id);
    match atom.element.symbol() {
        "C" => !outside,
        "N" | "P" => arms == 2 || atom.charge > 0,
        _ => false,
    }
}

/// The double bonds as they are drawn.
struct Kekule {
    /// The other end of the double bond of each atom that has one.
    mates: BTreeMap<AtomId, AtomId>,
    /// Which of those atoms single bonds join.
    singles: BTreeMap<AtomId, Vec<AtomId>>,
}

impl Kekule {
    fn new(molecule: &Molecule) -> Self {
        let mut mates = BTreeMap::new();
        for bond in molecule.bonds.iter().filter(|bond| bond.order == BondOrder::Double) {
            mates.insert(bond.a, bond.b);
            mates.insert(bond.b, bond.a);
        }
        // Not the middle of an allene, nor what else has two double bonds.
        let paired = mates.iter().filter(|(a, b)| mates.get(b) == Some(a));
        let mates = paired.map(|(a, b)| (*a, *b)).collect::<BTreeMap<_, _>>();
        let mut singles = BTreeMap::<_, Vec<_>>::new();
        for bond in molecule.bonds.iter().filter(|bond| bond.order == BondOrder::Single) {
            if mates.contains_key(&bond.a) && mates.contains_key(&bond.b) {
                singles.entry(bond.a).or_default().push(bond.b);
                singles.entry(bond.b).or_default().push(bond.a);
            }
        }
        Self { mates, singles }
    }

    /// The bonds of the shortest ring of alternating bonds through the single bond from
    /// `start` to `next`: its double bonds may as well be where the single ones are.
    fn cycle(&self, start: AtomId, next: AtomId) -> Option<Vec<(AtomId, AtomId)>> {
        let end = *self.mates.get(&start)?;
        self.mates.get(&next)?;
        // From where the path came to each atom that it reached by a single bond.
        let mut came_from = BTreeMap::from([(next, start)]);
        let mut queue = VecDeque::from([next]);
        while let Some(atom) = queue.pop_front() {
            if atom == end {
                return self.path(start, end, &came_from);
            }
            let mate = *self.mates.get(&atom)?;
            for further in self.singles.get(&mate).into_iter().flatten() {
                if *further != start && !came_from.contains_key(further) {
                    came_from.insert(*further, mate);
                    queue.push_back(*further);
                }
            }
        }
        None
    }

    fn path(&self, start: AtomId, end: AtomId, came_from: &BTreeMap<AtomId, AtomId>) -> Option<Vec<(AtomId, AtomId)>> {
        let mut bonds = vec![(end, start)];
        let mut seen = BTreeSet::from([start, end]);
        let mut atom = end;
        loop {
            let from = *came_from.get(&atom)?;
            bonds.push((from, atom));
            if from == start {
                return Some(bonds);
            }
            atom = *self.mates.get(&from)?;
            bonds.push((atom, from));
            // A path that crosses itself is no ring.
            if !seen.insert(from) || !seen.insert(atom) {
                return None;
            }
        }
    }
}
