//! Which atoms of an aromatic system hold a double bond in its Kekulé structure.

use std::collections::{BTreeMap, VecDeque};

use crate::id::AtomId;
use crate::model::{BondOrder, Molecule};

/// What the bonds of an aromatic atom allow it to do in the ring.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    /// It must hold a double bond: carbon, a pyridinium nitrogen.
    Double,
    /// A nitrogen with two neighbours: a double bond (pyridine) or a hydrogen (pyrrole).
    Either,
    /// Its lone pair, or a double bond outside the ring, completes it.
    None,
}

/// Whether the aromatic atom `id` is left without a double bond by the Kekulé structure
/// of its ring system, and so carries a hydrogen, as the nitrogen of pyrrole does.
pub(crate) fn lacks_double_bond(molecule: &Molecule, id: AtomId) -> bool {
    if role(molecule, id) != Role::Either {
        return false;
    }
    let mut around = BTreeMap::<AtomId, Vec<AtomId>>::new();
    for bond in &molecule.bonds {
        if bond.order == BondOrder::Aromatic {
            around.entry(bond.a).or_default().push(bond.b);
            around.entry(bond.b).or_default().push(bond.a);
        }
    }
    // The ring system of this atom alone, numbered so that the same drawing always gives
    // the same answer.
    let mut index = BTreeMap::from([(id, 0)]);
    let mut pending = vec![id];
    while let Some(atom) = pending.pop() {
        for next in around.get(&atom).into_iter().flatten() {
            if !index.contains_key(next) {
                index.insert(*next, 0);
                pending.push(*next);
            }
        }
    }
    for (number, slot) in index.values_mut().enumerate() {
        *slot = number;
    }
    let roles = index.keys().map(|atom| role(molecule, *atom)).collect::<Vec<_>>();
    let graph = index
        .iter()
        .map(|(atom, own)| {
            around
                .get(atom)
                .into_iter()
                .flatten()
                .filter_map(|next| index.get(next).copied())
                .filter(|next| roles[*own] != Role::None && roles[*next] != Role::None)
                .collect()
        })
        .collect::<Vec<Vec<usize>>>();
    let mut mate = vec![None; graph.len()];
    // An atom that has a partner keeps one, so the carbons are served first, and among
    // themselves before they take a nitrogen.
    let carbons = graph
        .iter()
        .enumerate()
        .map(|(own, around)| {
            let alike = |next: &usize| roles[own] == Role::Double && roles[*next] == Role::Double;
            around.iter().copied().filter(alike).collect()
        })
        .collect::<Vec<Vec<usize>>>();
    for (graph, wanted) in [(&carbons, Role::Double), (&graph, Role::Double), (&graph, Role::Either)] {
        for atom in 0..graph.len() {
            if roles[atom] == wanted && mate[atom].is_none() {
                augment(graph, &mut mate, atom);
            }
        }
    }
    index.get(&id).is_some_and(|own| mate[*own].is_none())
}

fn role(molecule: &Molecule, id: AtomId) -> Role {
    let Some(atom) = molecule.atom(id) else {
        return Role::None;
    };
    let mut neighbours = 0;
    let mut outside = false;
    for bond in molecule.bonds.iter().filter(|bond| bond.a == id || bond.b == id) {
        neighbours += 1;
        outside |= matches!(bond.order, BondOrder::Double | BondOrder::Triple);
    }
    if outside {
        return Role::None;
    }
    match (atom.element.atomic_number(), atom.charge) {
        (6, 0) => Role::Double,
        (7 | 15, 0) if neighbours == 2 => Role::Either,
        (7 | 15, 1) | (8 | 16 | 34, 1) => Role::Double,
        _ => Role::None,
    }
}

/// Grow the matching by one pair that includes `root`, if it can be (Edmonds' blossoms).
fn augment(graph: &[Vec<usize>], mate: &mut [Option<usize>], root: usize) {
    let count = graph.len();
    let mut parent = vec![None::<usize>; count];
    let mut base = (0..count).collect::<Vec<_>>();
    let mut reached = vec![false; count];
    reached[root] = true;
    let mut queue = VecDeque::from([root]);
    while let Some(atom) = queue.pop_front() {
        for &next in &graph[atom] {
            if base[atom] == base[next] || mate[atom] == Some(next) {
                continue;
            }
            let outer = next == root || mate[next].is_some_and(|partner| parent[partner].is_some());
            if outer {
                // An odd ring: shrink it to one atom.
                let top = common_base(&base, mate, &parent, atom, next);
                let mut inside = vec![false; count];
                mark_path(&base, mate, &mut parent, &mut inside, atom, top, next);
                mark_path(&base, mate, &mut parent, &mut inside, next, top, atom);
                for other in 0..count {
                    if inside[base[other]] {
                        base[other] = top;
                        if !reached[other] {
                            reached[other] = true;
                            queue.push_back(other);
                        }
                    }
                }
            } else if parent[next].is_none() {
                parent[next] = Some(atom);
                match mate[next] {
                    Some(partner) => {
                        reached[partner] = true;
                        queue.push_back(partner);
                    }
                    None => {
                        let mut end = Some(next);
                        while let Some(atom) = end {
                            let Some(previous) = parent[atom] else {
                                break;
                            };
                            end = mate[previous];
                            mate[atom] = Some(previous);
                            mate[previous] = Some(atom);
                        }
                        return;
                    }
                }
            }
        }
    }
}

fn common_base(base: &[usize], mate: &[Option<usize>], parent: &[Option<usize>], a: usize, b: usize) -> usize {
    let up = |atom: usize| mate[atom].and_then(|partner| parent[partner]).map(|atom| base[atom]);
    let mut seen = vec![false; base.len()];
    let mut at = Some(base[a]);
    while let Some(atom) = at {
        seen[atom] = true;
        at = up(atom);
    }
    let mut at = base[b];
    while !seen[at] {
        let Some(next) = up(at) else {
            break;
        };
        at = next;
    }
    at
}

fn mark_path(
    base: &[usize],
    mate: &[Option<usize>],
    parent: &mut [Option<usize>],
    inside: &mut [bool],
    from: usize,
    top: usize,
    child: usize,
) {
    let (mut atom, mut child) = (from, child);
    while base[atom] != top {
        let Some(partner) = mate[atom] else {
            return;
        };
        inside[base[atom]] = true;
        inside[base[partner]] = true;
        parent[atom] = Some(child);
        child = partner;
        let Some(next) = parent[partner] else {
            return;
        };
        atom = next;
    }
}
