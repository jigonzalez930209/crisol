//! Cahn-Ingold-Prelog descriptors: `R` and `S` of a centre, `E` and `Z` of a double bond.
//!
//! Substituents are ranked by the constitutional rules, 1a, 1b and 2. Where they differ
//! only in their own stereochemistry (rules 3 to 5) there is no answer.

use std::cmp::Ordering;

use crisol_chem_core::stereo::{can_be_cis_or_trans, clockwise, same_side};
use crisol_chem_core::{AtomId, Bond, BondOrder, Element, Molecule, implicit_hydrogens};

/// The most atoms a substituent is unfolded to: the paths of a large cage have no end.
const LARGEST_TREE: usize = 100_000;

/// `Some(true)` for `R`, `Some(false)` for `S`, `None` when `center` is no stereocentre or
/// the drawing or the rules do not tell.
pub(crate) fn is_r(molecule: &Molecule, center: AtomId) -> Option<bool> {
    let atom = molecule.atom(center)?;
    let mut ranked = molecule.neighbors(center).into_iter().map(Some).collect::<Vec<_>>();
    let hydrogens = implicit_hydrogens(molecule, center);
    let has_lone_pair = matches!(atom.element.symbol(), "S" | "Se" | "P" | "As") && ranked.len() == 3;
    match (ranked.len(), hydrogens) {
        (4, 0) => {}
        (3, 1) => ranked.push(None),
        (3, 0) if has_lone_pair => ranked.push(None),
        _ => return None,
    }
    let ranked = rank(molecule, center, ranked, hydrogens == 1)?;
    let [a, b, c, lowest] = ranked.try_into().ok()?;
    // Seen from the lowest, the turn is the opposite of the one seen with it behind.
    clockwise(molecule, center, &[lowest, a, b, c]).map(|turn| !turn)
}

/// `Some(true)` for `Z`, `Some(false)` for `E`.
pub(crate) fn is_z(molecule: &Molecule, bond: &Bond) -> Option<bool> {
    if !can_be_cis_or_trans(molecule, bond.id) {
        return None;
    }
    let highest = |end: AtomId, other: AtomId| {
        let mut ends = molecule.neighbors(end);
        ends.retain(|id| *id != other);
        let mut ends = ends.into_iter().map(Some).collect::<Vec<_>>();
        let hydrogens = implicit_hydrogens(molecule, end);
        match (ends.len(), hydrogens) {
            (2, 0) => {}
            // A hydrogen, or the lone pair of an imine.
            (1, 0 | 1) => ends.push(None),
            _ => return None,
        }
        *rank(molecule, end, ends, hydrogens == 1)?.first()?
    };
    same_side(
        molecule,
        bond.a,
        bond.b,
        highest(bond.a, bond.b)?,
        highest(bond.b, bond.a)?,
    )
}

/// The substituents of `root`, highest first, or `None` when two are alike. A `None`
/// among them is an implied hydrogen, or else a lone pair.
fn rank(
    molecule: &Molecule,
    root: AtomId,
    substituents: Vec<Option<AtomId>>,
    hydrogen: bool,
) -> Option<Vec<Option<AtomId>>> {
    let mut depth = 2;
    loop {
        let mut unfolding = Unfolding {
            molecule,
            depth,
            cut: false,
            left: LARGEST_TREE,
        };
        let mut trees = Vec::with_capacity(substituents.len());
        for substituent in &substituents {
            let tree = match substituent {
                Some(id) => unfolding.tree(*id, &mut vec![root])?,
                None if hydrogen => hydrogen_tree(1),
                None => Tree(vec![vec![Key::default()]]),
            };
            trees.push((tree, *substituent));
        }
        trees.sort_by(|a, b| b.0.compare(&a.0));
        // The first rule goes through the whole molecule before the next one speaks.
        let rules = if unfolding.cut { 1 } else { Key::RULES };
        if trees.windows(2).all(|pair| pair[0].0.differs(&pair[1].0, rules)) {
            return Some(trees.into_iter().map(|(_, id)| id).collect());
        }
        if !unfolding.cut {
            return None;
        }
        depth *= 2;
    }
}

/// What the rules compare of one atom, larger first.
#[derive(Clone, Copy, Default)]
struct Key {
    /// Rule 1a: twelve times the atomic number, so that the mean of an aromatic ring is whole.
    number: u32,
    /// Rule 1b: a duplicate of an atom nearer the root is higher.
    nearness: i32,
    /// Rule 2: thousandths of the mass.
    mass: u32,
}

impl Key {
    const RULES: usize = 3;

    fn new(element: Element, distance: usize) -> Self {
        Self {
            number: 12 * u32::from(element.atomic_number()),
            nearness: -i32::try_from(distance).unwrap_or(i32::MAX),
            mass: (element.atomic_mass() * 1000.0) as u32,
        }
    }

    fn compare(&self, other: &Self, rule: usize) -> Ordering {
        match rule {
            0 => self.number.cmp(&other.number),
            1 => self.nearness.cmp(&other.nearness),
            _ => self.mass.cmp(&other.mass),
        }
    }
}

/// A substituent, sphere by sphere. The atoms of each are in the order of their parents.
struct Tree(Vec<Vec<Key>>);

impl Tree {
    fn by_rule(&self, other: &Self, rule: usize) -> Ordering {
        for (a, b) in self.0.iter().zip(&other.0) {
            for (a, b) in a.iter().zip(b) {
                let order = a.compare(b, rule);
                if order != Ordering::Equal {
                    return order;
                }
            }
        }
        Ordering::Equal
    }

    fn compare(&self, other: &Self) -> Ordering {
        (0..Key::RULES).fold(Ordering::Equal, |order, rule| {
            order.then_with(|| self.by_rule(other, rule))
        })
    }

    fn differs(&self, other: &Self, rules: usize) -> bool {
        (0..rules).any(|rule| self.by_rule(other, rule) != Ordering::Equal)
    }
}

fn hydrogen_tree(distance: usize) -> Tree {
    Tree(vec![vec![Key::new(
        Element::new(1).unwrap_or(Element::UNKNOWN),
        distance,
    )]])
}

struct Unfolding<'a> {
    molecule: &'a Molecule,
    depth: usize,
    /// Whether some branch was longer than `depth`.
    cut: bool,
    left: usize,
}

impl Unfolding<'_> {
    /// Every atom has this many places for children; the empty ones rank below hydrogen.
    /// They keep the children of one atom from being compared with those of the next.
    const PLACES: usize = 8;

    /// The tree that grows from `id`, reached along `path`.
    fn tree(&mut self, id: AtomId, path: &mut Vec<AtomId>) -> Option<Tree> {
        self.left = self.left.checked_sub(1)?;
        let atom = self.molecule.atom(id)?;
        let distance = path.len();
        let mut key = Key::new(atom.element, distance);
        if let Some(mass) = self.molecule.isotope(id) {
            key.mass = 1000 * u32::from(mass);
        }
        if distance >= self.depth {
            self.cut = true;
            return Some(Tree(vec![vec![key]]));
        }
        let from = path.last().copied();
        path.push(id);
        let mut children = Vec::new();
        for bond in self.molecule.bonds.iter().filter(|bond| bond.a == id || bond.b == id) {
            let next = if bond.a == id { bond.b } else { bond.a };
            let element = self.molecule.atom(next)?.element;
            // A multiple bond, and a ring that closes, end in a copy of the atom.
            let copies = match bond.order {
                BondOrder::Double => 1,
                BondOrder::Triple => 2,
                _ => 0,
            };
            for _ in 0..copies {
                children.push(Tree(vec![vec![Key::new(element, distance + 1)]]));
            }
            if Some(next) == from {
                continue;
            }
            children.push(match path.iter().position(|earlier| *earlier == next) {
                Some(there) => Tree(vec![vec![Key {
                    nearness: Key::new(element, there).nearness,
                    ..Key::new(element, distance + 1)
                }]]),
                None => self.tree(next, path)?,
            });
        }
        path.pop();
        children.extend(self.aromatic_copy(id, distance + 1));
        children.extend((0..implicit_hydrogens(self.molecule, id)).map(|_| hydrogen_tree(distance + 1)));
        children.sort_by(|a, b| b.compare(a));
        children.resize_with(children.len().max(Self::PLACES), || Tree(vec![vec![Key::default()]]));
        let mut spheres = vec![vec![key]];
        for child in children {
            for (sphere, keys) in child.0.into_iter().enumerate() {
                if spheres.len() <= sphere + 1 {
                    spheres.push(Vec::new());
                }
                spheres[sphere + 1].extend(keys);
            }
        }
        Some(Tree(spheres))
    }

    /// The copy that the double bond of an aromatic atom gives: the mean of the atoms it
    /// may go to.
    fn aromatic_copy(&self, id: AtomId, distance: usize) -> Option<Tree> {
        if !self.takes_double_bond(id) {
            return None;
        }
        let partners = self.aromatic_neighbors(id).filter(|next| self.takes_double_bond(*next));
        let keys = partners
            .filter_map(|next| Some(Key::new(self.molecule.atom(next)?.element, distance)))
            .collect::<Vec<_>>();
        let count = u32::try_from(keys.len()).ok().filter(|count| *count > 0)?;
        Some(Tree(vec![vec![Key {
            number: keys.iter().map(|key| key.number).sum::<u32>() / count,
            nearness: keys[0].nearness,
            mass: keys.iter().map(|key| key.mass).sum::<u32>() / count,
        }]]))
    }

    fn aromatic_neighbors(&self, id: AtomId) -> impl Iterator<Item = AtomId> {
        let bonds = self.molecule.bonds.iter();
        bonds
            .filter(move |bond| bond.order == BondOrder::Aromatic && (bond.a == id || bond.b == id))
            .map(move |bond| if bond.a == id { bond.b } else { bond.a })
    }

    /// Whether an aromatic atom has a double bond of the ring in some Kekulé structure.
    fn takes_double_bond(&self, id: AtomId) -> bool {
        let Some(atom) = self
            .molecule
            .atom(id)
            .filter(|_| self.aromatic_neighbors(id).next().is_some())
        else {
            return false;
        };
        let outside = self
            .molecule
            .bonds
            .iter()
            .any(|bond| bond.order == BondOrder::Double && (bond.a == id || bond.b == id));
        let arms = self.molecule.neighbors(id).len() + implicit_hydrogens(self.molecule, id);
        match atom.element.symbol() {
            "C" => !outside,
            "N" | "P" => arms == 2 || atom.charge > 0,
            _ => false,
        }
    }
}
