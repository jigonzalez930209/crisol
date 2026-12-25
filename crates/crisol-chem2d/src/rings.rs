//! Ring perception: a smallest-first cycle basis and aromaticity.

use std::collections::{BTreeMap, HashSet, VecDeque};

use crisol_chem_core::{AtomId, BondId, BondOrder, Molecule};

/// One ring in the cycle basis.
#[derive(Clone, Debug, PartialEq)]
pub struct Ring {
    /// Atoms in ring order.
    pub atoms: Vec<AtomId>,
    /// Bonds in ring order.
    pub bonds: Vec<BondId>,
    /// Whether the ring is aromatic.
    pub aromatic: bool,
}

impl Ring {
    /// The average position of the ring atoms.
    pub fn centroid(&self, molecule: &Molecule) -> Option<[f64; 2]> {
        let mut sum = [0.0; 2];
        let mut count = 0.0;
        for id in &self.atoms {
            let atom = molecule.atom(*id)?;
            sum[0] += atom.position[0];
            sum[1] += atom.position[1];
            count += 1.0;
        }
        (count > 0.0).then(|| [sum[0] / count, sum[1] / count])
    }
}

/// A smallest-first cycle basis (the SSSR when the graph is well behaved).
pub fn cycle_basis(molecule: &Molecule) -> Vec<Ring> {
    let index = molecule
        .atoms
        .iter()
        .enumerate()
        .map(|(index, atom)| (atom.id, index))
        .collect::<BTreeMap<_, _>>();
    let mut adjacency = vec![Vec::<(usize, BondId)>::new(); molecule.atoms.len()];
    for bond in &molecule.bonds {
        let (Some(a), Some(b)) = (index.get(&bond.a), index.get(&bond.b)) else {
            continue;
        };
        adjacency[*a].push((*b, bond.id));
        adjacency[*b].push((*a, bond.id));
    }
    let mut seen = HashSet::new();
    let mut candidates = Vec::<Ring>::new();
    for bond in &molecule.bonds {
        let (Some(a), Some(b)) = (index.get(&bond.a), index.get(&bond.b)) else {
            continue;
        };
        if let Some((atoms, bonds)) = shortest_cycle(&adjacency, *a, *b, bond.id, &molecule.atoms) {
            let mut key = bonds.clone();
            key.sort_unstable_by_key(|id| id.slot());
            if seen.insert(key) {
                candidates.push(Ring {
                    atoms,
                    bonds,
                    aromatic: false,
                });
            }
        }
    }
    let expected = expected_rank(molecule);
    // In a cage the shortest ring through each bond is not always enough: there, take also
    // the shortest ring through each atom and bond.
    if candidates.len() < expected || is_cage(&candidates) {
        for ring in rings_through_atoms(&adjacency, molecule, &candidates) {
            let mut key = ring.bonds.clone();
            key.sort_unstable_by_key(|id| id.slot());
            if seen.insert(key) {
                candidates.push(ring);
            }
        }
    }
    candidates.sort_by_key(|ring| (ring.atoms.len(), ring.bonds.len()));
    let mut selected = Vec::new();
    let mut basis = Vec::<Vec<u64>>::new();
    // Index bond slots densely over the molecule, not up to `u32::MAX`: a forged
    // `BondId::slot` used to size every row at 512 MiB.
    let slots = molecule
        .bonds
        .iter()
        .enumerate()
        .map(|(index, bond)| (bond.id.slot(), index))
        .collect::<std::collections::HashMap<_, _>>();
    let max_bond = molecule.bonds.len().max(1);
    for ring in candidates {
        let mut row = vec![0u64; max_bond.div_ceil(64)];
        for bond in &ring.bonds {
            if let Some(slot) = slots.get(&bond.slot()).copied() {
                row[slot / 64] |= 1 << (slot % 64);
            }
        }
        for pivot in &basis {
            let Some((word, bit)) = pivot
                .iter()
                .enumerate()
                .find_map(|(word, value)| (*value != 0).then(|| (word, value.trailing_zeros())))
            else {
                continue;
            };
            if row[word] & (1 << bit) != 0 {
                for (index, value) in row.iter_mut().enumerate() {
                    *value ^= pivot[index];
                }
            }
        }
        if row.iter().any(|word| *word != 0) {
            basis.push(row);
            selected.push(ring);
            if selected.len() == expected {
                break;
            }
        }
    }
    let ring_bonds = selected
        .iter()
        .flat_map(|ring| ring.bonds.iter().copied())
        .collect::<HashSet<_>>();
    for ring in &mut selected {
        ring.aromatic = is_aromatic(molecule, ring, &ring_bonds);
    }
    selected
}

/// Whether two rings share more than one bond.
fn is_cage(rings: &[Ring]) -> bool {
    let mut owners = BTreeMap::<BondId, Vec<usize>>::new();
    for (index, ring) in rings.iter().enumerate() {
        for bond in &ring.bonds {
            owners.entry(*bond).or_default().push(index);
        }
    }
    let mut pairs = HashSet::new();
    owners.values().any(|sharing| {
        sharing
            .iter()
            .enumerate()
            .any(|(at, a)| sharing.iter().skip(at + 1).any(|b| !pairs.insert((*a, *b))))
    })
}

/// Horton's candidates: for every atom and bond of the rings, the shortest ring through both.
fn rings_through_atoms(adjacency: &[Vec<(usize, BondId)>], molecule: &Molecule, rings: &[Ring]) -> Vec<Ring> {
    /// Beyond this a cage keeps the rings already found: the search grows with the square.
    const MOST_ATOMS: usize = 300;
    let atoms = rings
        .iter()
        .flat_map(|ring| ring.atoms.iter().copied())
        .collect::<HashSet<_>>();
    if atoms.len() > MOST_ATOMS {
        return Vec::new();
    }
    let mut found = Vec::new();
    for root in 0..adjacency.len() {
        if !atoms.contains(&molecule.atoms[root].id) {
            continue;
        }
        let mut previous = vec![None::<(usize, BondId)>; adjacency.len()];
        let mut order = vec![root];
        let mut reached = vec![false; adjacency.len()];
        reached[root] = true;
        let mut at = 0;
        while let Some(node) = order.get(at).copied() {
            at += 1;
            for (next, bond) in &adjacency[node] {
                if !reached[*next] {
                    reached[*next] = true;
                    previous[*next] = Some((node, *bond));
                    order.push(*next);
                }
            }
        }
        let to_root = |mut node: usize| {
            let mut nodes = vec![node];
            let mut bonds = Vec::new();
            while let Some((up, bond)) = previous[node] {
                nodes.push(up);
                bonds.push(bond);
                node = up;
            }
            (nodes, bonds)
        };
        for a in &order {
            for (b, bond) in &adjacency[*a] {
                let tree = [previous[*a], previous[*b]]
                    .iter()
                    .flatten()
                    .any(|(_, own)| own == bond);
                if a > b || tree {
                    continue;
                }
                let (near, near_bonds) = to_root(*a);
                let (far, far_bonds) = to_root(*b);
                // The two ways back may meet only at the root.
                if near.iter().any(|node| *node != root && far.contains(node)) {
                    continue;
                }
                let nodes = near.iter().rev().chain(far.iter().take(far.len() - 1));
                found.push(Ring {
                    atoms: nodes.map(|node| molecule.atoms[*node].id).collect(),
                    bonds: near_bonds
                        .iter()
                        .rev()
                        .chain([bond])
                        .chain(&far_bonds)
                        .copied()
                        .collect(),
                    aromatic: false,
                });
            }
        }
    }
    found
}

/// The aromatic rings of the molecule.
pub fn aromatic_rings(molecule: &Molecule) -> Vec<Ring> {
    cycle_basis(molecule).into_iter().filter(|ring| ring.aromatic).collect()
}

/// The ring that contains `bond`, if any.
pub fn ring_for_bond(molecule: &Molecule, bond: BondId) -> Option<Ring> {
    cycle_basis(molecule)
        .into_iter()
        .find(|ring| ring.bonds.contains(&bond))
}

fn shortest_cycle(
    adjacency: &[Vec<(usize, BondId)>],
    start: usize,
    end: usize,
    avoided: BondId,
    atoms: &[crisol_chem_core::Atom],
) -> Option<(Vec<AtomId>, Vec<BondId>)> {
    let mut previous = vec![None::<(usize, BondId)>; adjacency.len()];
    let mut queue = VecDeque::from([start]);
    let mut visited = vec![false; adjacency.len()];
    visited[start] = true;
    while let Some(node) = queue.pop_front() {
        if node == end {
            break;
        }
        for (next, bond) in &adjacency[node] {
            if *bond == avoided || visited[*next] {
                continue;
            }
            visited[*next] = true;
            previous[*next] = Some((node, *bond));
            queue.push_back(*next);
        }
    }
    if !visited[end] {
        return None;
    }
    let mut atom_path = vec![end];
    let mut bond_path = Vec::new();
    let mut node = end;
    while node != start {
        let (previous_node, bond) = previous[node]?;
        bond_path.push(bond);
        atom_path.push(previous_node);
        node = previous_node;
    }
    atom_path.reverse();
    bond_path.reverse();
    bond_path.push(avoided);
    let atoms = atom_path
        .into_iter()
        .filter_map(|index| atoms.get(index).map(|atom| atom.id))
        .collect();
    Some((atoms, bond_path))
}

fn expected_rank(molecule: &Molecule) -> usize {
    let components = component_count(molecule);
    molecule.bonds.len().saturating_sub(molecule.atoms.len()) + components
}

fn component_count(molecule: &Molecule) -> usize {
    let mut parent = (0..molecule.atoms.len()).collect::<Vec<_>>();
    fn find(parent: &mut [usize], mut index: usize) -> usize {
        // Iterative path compression: a long chain used to overflow the stack.
        let mut root = index;
        while parent[root] != root {
            root = parent[root];
        }
        while parent[index] != index {
            let next = parent[index];
            parent[index] = root;
            index = next;
        }
        root
    }
    let index = molecule
        .atoms
        .iter()
        .enumerate()
        .map(|(index, atom)| (atom.id, index))
        .collect::<BTreeMap<_, _>>();
    for bond in &molecule.bonds {
        if let (Some(a), Some(b)) = (index.get(&bond.a), index.get(&bond.b)) {
            let (a, b) = (find(&mut parent, *a), find(&mut parent, *b));
            parent[a] = b;
        }
    }
    (0..molecule.atoms.len())
        .map(|index| find(&mut parent, index))
        .collect::<HashSet<_>>()
        .len()
}

/// Whether `ring` is aromatic, drawn with aromatic bonds or in a Kekulé form.
///
/// A Kekulé ring is aromatic when every atom takes part with a p orbital and the pi
/// electrons obey Hückel's rule, 4n + 2. An atom gives one electron when its double bond
/// is in this ring or in one fused to it, and two when it is a heteroatom that keeps its
/// lone pair, as in furan. A double bond that leaves the ring system (a quinone) breaks it.
fn is_aromatic(molecule: &Molecule, ring: &Ring, ring_bonds: &HashSet<BondId>) -> bool {
    let bonds = ring
        .bonds
        .iter()
        .filter_map(|id| molecule.bond(*id))
        .collect::<Vec<_>>();
    if bonds.is_empty() {
        return false;
    }
    if bonds.iter().all(|bond| bond.order == BondOrder::Aromatic) {
        return true;
    }
    let mut electrons = 0;
    for id in &ring.atoms {
        let Some(atom) = molecule.atom(*id) else {
            return false;
        };
        let (mut doubles, mut aromatic) = (0, false);
        for bond in molecule.bonds.iter().filter(|bond| bond.a == *id || bond.b == *id) {
            match bond.order {
                BondOrder::Double if ring_bonds.contains(&bond.id) => doubles += 1,
                BondOrder::Aromatic => aromatic = true,
                BondOrder::Double | BondOrder::Triple => return false,
                _ => {}
            }
        }
        let pi = if aromatic { 1 } else { doubles };
        electrons += match (pi, atom.element.atomic_number(), atom.charge) {
            (1, _, _) => 1,
            (0, 7 | 8 | 16 | 34, 0) | (0, 6 | 7, -1) => 2,
            (0, 6, 1) | (0, 5, 0) => 0,
            _ => return false,
        };
    }
    electrons % 4 == 2
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::Molecule2D;
    use crisol_chem_core::Element;

    fn carbon() -> Element {
        Element::from_symbol("C").expect("carbon")
    }

    fn ring(size: usize) -> (Molecule2D, Vec<AtomId>) {
        let mut molecule = Molecule2D::new();
        let ids = (0..size)
            .map(|index| {
                let angle = std::f64::consts::TAU * index as f64 / size as f64;
                molecule.add_atom(carbon(), [angle.cos(), angle.sin(), 0.0])
            })
            .collect::<Vec<_>>();
        for index in 0..size {
            molecule
                .add_bond(ids[index], ids[(index + 1) % size], BondOrder::Single)
                .expect("bond");
        }
        (molecule, ids)
    }

    #[test]
    fn a_benzene_ring_is_found_once() {
        let (molecule, _) = ring(6);
        let rings = cycle_basis(&molecule);
        assert_eq!(rings.len(), 1);
        assert_eq!(rings[0].atoms.len(), 6);
        assert_eq!(rings[0].bonds.len(), 6);
    }

    #[test]
    fn a_forged_bond_slot_does_not_allocate_a_huge_row() {
        let (mut molecule, _) = ring(6);
        molecule.bonds[0].id = BondId::new(u32::MAX, 1);
        let rings = cycle_basis(&molecule);
        assert!(rings.len() <= 1);
    }

    #[test]
    fn a_chain_has_no_rings() {
        let mut molecule = Molecule2D::new();
        let a = molecule.add_atom(carbon(), [0.0, 0.0, 0.0]);
        let b = molecule.add_atom(carbon(), [1.0, 0.0, 0.0]);
        molecule.add_bond(a, b, BondOrder::Single).expect("bond");
        assert!(cycle_basis(&molecule).is_empty());
    }

    #[test]
    fn alternating_bonds_mark_a_ring_aromatic() {
        let (mut molecule, ids) = ring(6);
        for index in 0..6 {
            let Some(bond) = molecule
                .bond_between(ids[index], ids[(index + 1) % 6])
                .map(|bond| bond.id)
            else {
                continue;
            };
            if let Some(entry) = molecule.bonds.iter_mut().find(|entry| entry.id == bond) {
                entry.order = if index.is_multiple_of(2) {
                    BondOrder::Double
                } else {
                    BondOrder::Single
                };
            }
        }
        let rings = aromatic_rings(&molecule);
        assert_eq!(rings.len(), 1);
        assert!(rings[0].aromatic);
    }

    #[test]
    fn only_huckel_sized_kekule_rings_are_aromatic() {
        for (size, expected) in [(4, false), (6, true), (8, false), (10, true)] {
            let (mut molecule, ids) = ring(size);
            for index in 0..size {
                let bond = molecule
                    .bond_between(ids[index], ids[(index + 1) % size])
                    .map(|bond| bond.id)
                    .expect("ring bond");
                if let Some(entry) = molecule.bonds.iter_mut().find(|entry| entry.id == bond) {
                    entry.order = if index % 2 == 0 {
                        BondOrder::Double
                    } else {
                        BondOrder::Single
                    };
                }
            }
            assert_eq!(
                molecule.aromatic_rings().len() == 1,
                expected,
                "a Kekulé ring of {size} atoms"
            );
        }
    }
}
