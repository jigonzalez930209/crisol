//! The hierarchical digraph: every path that leaves an atom, unfolded to a tree.

use std::cmp::Reverse;

use crisol_chem_core::stereo::{can_be_cis_or_trans, clockwise};
use crisol_chem_core::{AtomId, BondOrder, Element, Molecule, implicit_hydrogens};

use super::branch::{Branch, Decision, Key};
use super::resonance::Partners;
use super::{Arms, Label, Ranking, centre_label, double_bond_label};

/// The most atoms a digraph has: the paths of a large cage have no end.
const LARGEST: usize = 100_000;

/// The most atoms that are visited to label the units inside a digraph.
const MOST_VISITS: usize = 5_000_000;

/// The place of the atom that a digraph is of.
pub(super) const ROOT: usize = 0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// An atom; it has children unless the digraph was cut there.
    Atom,
    /// The end of a path that came back to an atom it had passed.
    RingCopy,
    /// The copy that a multiple bond gives, or a hydrogen that is not drawn.
    Leaf,
}

struct Node {
    /// `None` for what has no atom of its own.
    atom: Option<AtomId>,
    kind: Kind,
    key: Key,
    parent: Option<usize>,
    distance: usize,
    children: Vec<usize>,
}

/// The digraph of one atom, down to some depth.
pub(super) struct Digraph<'a> {
    molecule: &'a Molecule,
    partners: &'a Partners,
    nodes: Vec<Node>,
    depth: usize,
    cut: bool,
}

impl<'a> Digraph<'a> {
    pub(super) fn new(molecule: &'a Molecule, partners: &'a Partners, root: AtomId, depth: usize) -> Option<Self> {
        let mut digraph = Self {
            molecule,
            partners,
            nodes: Vec::new(),
            depth,
            cut: false,
        };
        digraph.push(None, Some(root), Kind::Atom, digraph.key(root)?);
        let mut next = ROOT;
        while next < digraph.nodes.len() {
            if digraph.nodes.len() > LARGEST {
                return None;
            }
            digraph.grow(next)?;
            next += 1;
        }
        Some(digraph)
    }

    /// Whether some path was longer than the depth.
    pub(super) fn is_cut(&self) -> bool {
        self.cut
    }

    fn key(&self, atom: AtomId) -> Option<Key> {
        let mut key = Key::new(self.molecule.atom(atom)?.element);
        if let Some(mass) = self.molecule.isotope(atom) {
            key.mass = 1000 * u32::from(mass);
        }
        Some(key)
    }

    fn push(&mut self, parent: Option<usize>, atom: Option<AtomId>, kind: Kind, key: Key) {
        let place = self.nodes.len();
        let mut distance = 0;
        if let Some(parent) = parent.and_then(|index| self.nodes.get_mut(index)) {
            parent.children.push(place);
            distance = parent.distance + 1;
        }
        self.nodes.push(Node {
            atom,
            kind,
            key,
            parent,
            distance,
            children: Vec::new(),
        });
    }

    /// Adds the children of a node.
    fn grow(&mut self, index: usize) -> Option<()> {
        let node = self.nodes.get(index)?;
        let (Kind::Atom, Some(id)) = (node.kind, node.atom) else {
            return Some(());
        };
        if node.distance >= self.depth {
            self.cut = true;
            return Some(());
        }
        let from = node.parent.and_then(|parent| self.nodes.get(parent)?.atom);
        let molecule = self.molecule;
        for bond in molecule.bonds.iter().filter(|bond| bond.a == id || bond.b == id) {
            let next = if bond.a == id { bond.b } else { bond.a };
            // A multiple bond, and a ring that closes, end in a copy of the atom.
            let mut copy = Key::new(molecule.atom(next)?.element);
            for _ in 0..self.copies(id, next, bond.order) {
                self.push(Some(index), Some(next), Kind::Leaf, copy);
            }
            if Some(next) == from {
                continue;
            }
            match self.distance_on_path(index, next) {
                Some(distance) => {
                    copy.nearness = u32::MAX - u32::try_from(distance).unwrap_or(u32::MAX);
                    self.push(Some(index), Some(next), Kind::RingCopy, copy);
                }
                None => self.push(Some(index), Some(next), Kind::Atom, self.key(next)?),
            }
        }
        if let Some(copy) = self.mean_copy(id) {
            self.push(Some(index), None, Kind::Leaf, copy);
        }
        for _ in 0..implicit_hydrogens(molecule, id) {
            let hydrogen = Key::new(Element::new(1).unwrap_or(Element::UNKNOWN));
            self.push(Some(index), None, Kind::Leaf, hydrogen);
        }
        Some(())
    }

    /// How far `atom` is from the root, when the path to a node passes it.
    fn distance_on_path(&self, index: usize, atom: AtomId) -> Option<usize> {
        let node = |index: &usize| self.nodes.get(*index);
        std::iter::successors(Some(index), |index| node(index)?.parent)
            .filter_map(|index| node(&index))
            .find(|node| node.atom == Some(atom))
            .map(|node| node.distance)
    }

    /// The arms of the atom at a node, or `None` when two of them are alike.
    pub(super) fn rank(&self, at: usize, arms: &Arms) -> Option<Ranking> {
        let mut branches = Vec::with_capacity(arms.ids.len());
        for id in &arms.ids {
            let branch = match id {
                None if !arms.hydrogen => Branch::empty(),
                id => self.branch(self.arm(at, *id)?, at),
            };
            branches.push((branch, *id));
        }
        branches.sort_by(|(a, _), (b, _)| b.compare(a).0);
        let mut mirrors = 0;
        for pair in branches.windows(2) {
            let [(a, _), (b, _)] = pair else {
                continue;
            };
            match a.compare(b).1 {
                Decision::Alike => return None,
                // The first rule goes through the whole molecule before the next one speaks.
                Decision::Number => {}
                _ if self.cut => return None,
                Decision::Mirror => mirrors += 1,
                Decision::BeforePairs | Decision::Pairs => {}
            }
        }
        Some(Ranking {
            ids: branches.into_iter().map(|(_, id)| id).collect(),
            // The mirror image swaps the two of a pair, and two swaps cancel.
            mirrored: mirrors == 1,
        })
    }

    /// The node of an arm: a neighbour, or the hydrogen that is not drawn.
    fn arm(&self, at: usize, id: Option<AtomId>) -> Option<usize> {
        let node = self.nodes.get(at)?;
        let mut around = node.parent.iter().chain(&node.children).copied();
        around.find(|index| {
            self.nodes.get(*index).is_some_and(|node| match id {
                Some(_) => node.atom == id && node.kind != Kind::Leaf,
                None => node.atom.is_none() && node.key.is_hydrogen(),
            })
        })
    }

    /// What grows from a node away from its neighbour `from`, be it a child or the parent.
    fn branch(&self, index: usize, from: usize) -> Branch {
        let Some(node) = self.nodes.get(index) else {
            return Branch::empty();
        };
        if self.cut && node.kind == Kind::Atom && node.distance >= self.depth {
            return Branch::cut(node.key);
        }
        let around = node.children.iter().chain(&node.parent);
        let children = around.filter(|next| **next != from);
        Branch::new(node.key, children.map(|next| self.branch(*next, index)).collect())
    }

    /// Labels the stereogenic units inside the digraph as they are seen in it, the
    /// farthest first: the rules 3 to 5 compare these auxiliary descriptors.
    pub(super) fn add_labels(&mut self) -> Option<()> {
        let mut units = self.units();
        if units.len().saturating_mul(self.nodes.len()) > MOST_VISITS {
            return None;
        }
        units.sort_by_key(|unit| Reverse(unit.distance));
        for sphere in units.chunk_by(|a, b| a.distance == b.distance) {
            let labels = sphere.iter().map(|unit| self.label(unit)).collect::<Vec<_>>();
            for (unit, label) in sphere.iter().zip(labels) {
                if let (Some(node), Some(label)) = (self.nodes.get_mut(unit.index), label) {
                    match unit.double_bond_to {
                        None => node.key.set_centre(label),
                        Some(_) => node.key.set_double_bond(label),
                    }
                }
            }
        }
        Some(())
    }

    /// The nodes that may be stereogenic. A double bond is at the end nearer the root.
    fn units(&self) -> Vec<Unit> {
        let molecule = self.molecule;
        let is_drawn = |center: AtomId| {
            let arms = Arms::of_centre(molecule, center)?;
            clockwise(molecule, center, arms.ids.as_slice().try_into().ok()?)
        };
        let atoms = molecule.atoms.iter().map(|atom| atom.id);
        let centres = atoms.filter(|id| is_drawn(*id).is_some()).collect::<Vec<_>>();
        let bonds = molecule.bonds.iter();
        let doubles = bonds
            .filter(|bond| can_be_cis_or_trans(molecule, bond.id))
            .map(|bond| [bond.a, bond.b])
            .collect::<Vec<_>>();
        let mut units = Vec::new();
        for (index, node) in self.nodes.iter().enumerate().skip(1) {
            let (Kind::Atom, Some(id)) = (node.kind, node.atom) else {
                continue;
            };
            let unit = |double_bond_to| Unit {
                index,
                distance: node.distance,
                double_bond_to,
            };
            if centres.contains(&id) {
                units.push(unit(None));
            }
            for far in &node.children {
                let next = self.nodes.get(*far).filter(|node| node.kind == Kind::Atom);
                let Some(next) = next.and_then(|node| node.atom) else {
                    continue;
                };
                if doubles.contains(&[id, next]) || doubles.contains(&[next, id]) {
                    units.push(unit(Some(*far)));
                }
            }
        }
        units
    }

    fn label(&self, unit: &Unit) -> Option<Label> {
        let molecule = self.molecule;
        let near = self.nodes.get(unit.index)?.atom?;
        match unit.double_bond_to {
            None => {
                let ranking = self.rank(unit.index, &Arms::of_centre(molecule, near)?)?;
                centre_label(molecule, near, &ranking)
            }
            Some(other) => {
                let far = self.nodes.get(other)?.atom?;
                let rankings = [
                    self.rank(unit.index, &Arms::of_end(molecule, near, far)?)?,
                    self.rank(other, &Arms::of_end(molecule, far, near)?)?,
                ];
                double_bond_label(molecule, [near, far], [&rankings[0], &rankings[1]])
            }
        }
    }

    /// The copy that the double bond of a delocalized atom gives: the mean of the atoms it
    /// may go to.
    fn mean_copy(&self, id: AtomId) -> Option<Key> {
        let partners = self.partners.get(&id)?;
        let atoms = partners.iter().filter_map(|next| self.molecule.atom(*next));
        let keys = atoms.map(|atom| Key::new(atom.element)).collect::<Vec<_>>();
        let count = u32::try_from(keys.len()).ok().filter(|count| *count > 0)?;
        let mut copy = Key::default();
        copy.number = keys.iter().map(|key| key.number).sum::<u32>() / count;
        copy.mass = keys.iter().map(|key| key.mass).sum::<u32>() / count;
        Some(copy)
    }

    /// How many copies the bond of `id` to `next` gives each of them.
    fn copies(&self, id: AtomId, next: AtomId, order: BondOrder) -> usize {
        let delocalized = || self.partners.get(&id).is_some_and(|partners| partners.contains(&next));
        match order {
            BondOrder::Double if !delocalized() && !self.is_full(id) && !self.is_full(next) => 1,
            BondOrder::Triple => 2,
            _ => 0,
        }
    }

    /// Whether an atom such as the P of a phosphate or the S of a sulfone has four arms
    /// already: its double bonds count as single ones.
    fn is_full(&self, id: AtomId) -> bool {
        let symbol = self.molecule.atom(id).map(|atom| atom.element.symbol());
        matches!(symbol, Some("P" | "S" | "Cl" | "As" | "Se" | "Br" | "Sb" | "Te" | "I"))
            && self.molecule.neighbors(id).len() + implicit_hydrogens(self.molecule, id) >= 4
    }
}

/// A stereogenic unit at a node: a centre, or the double bond to a child.
struct Unit {
    index: usize,
    distance: usize,
    double_bond_to: Option<usize>,
}
