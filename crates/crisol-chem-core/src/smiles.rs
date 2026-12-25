//! Writing a molecule as SMILES. Reading it lives in the 2D editor crate.

mod marks;

use std::collections::BTreeMap;

use crate::element::Element;
use crate::id::AtomId;
use crate::model::{Atom, BondOrder, Molecule};
use crate::valence::implicit_hydrogens;

/// Write a SMILES string for `molecule`.
///
/// The output is canonical only for the atom order in the molecule; it preserves
/// branches, ring closures, aromatic atoms, charges, and explicit hydrogens.
pub fn to_smiles(molecule: &Molecule) -> String {
    to_smiles_with_order(molecule).0
}

/// [`to_smiles`], plus the atom ids in the order the string names them.
///
/// An engine that reads the string back numbers its atoms in that order, so the list
/// is what maps its results onto `molecule`.
pub fn to_smiles_with_order(molecule: &Molecule) -> (String, Vec<AtomId>) {
    let count = molecule.atoms.len();
    let index = molecule
        .atoms
        .iter()
        .enumerate()
        .map(|(index, atom)| (atom.id, index))
        .collect::<BTreeMap<_, _>>();
    let mut adjacency = vec![Vec::<(usize, usize)>::new(); count];
    let mut orders = Vec::new();
    for bond in &molecule.bonds {
        if let (Some(a), Some(b)) = (index.get(&bond.a), index.get(&bond.b))
            && a != b
        {
            adjacency[*a].push((*b, orders.len()));
            adjacency[*b].push((*a, orders.len()));
            orders.push(bond.order);
        }
    }
    let aromatic = (0..count)
        .map(|atom| {
            matches!(molecule.atoms[atom].element.symbol(), "C" | "N" | "O" | "S" | "P")
                && adjacency[atom]
                    .iter()
                    .any(|(_, bond)| orders[*bond] == BondOrder::Aromatic)
        })
        .collect::<Vec<_>>();

    // A depth-first spanning forest: every bond left out of it joins an atom to one of
    // its ancestors, so it is written as a ring closure opened at the ancestor.
    let mut visited = vec![false; count];
    let mut used = vec![false; orders.len()];
    let mut children = vec![Vec::<(usize, usize)>::new(); count];
    let mut closures = vec![Vec::<usize>::new(); count];
    let mut roots = Vec::new();
    for root in 0..count {
        if visited[root] {
            continue;
        }
        visited[root] = true;
        roots.push(root);
        let mut stack = vec![(root, 0)];
        while let Some((atom, next)) = stack.pop() {
            let Some(&(other, bond)) = adjacency[atom].get(next) else {
                continue;
            };
            stack.push((atom, next + 1));
            if used[bond] {
                continue;
            }
            used[bond] = true;
            if visited[other] {
                closures[other].push(bond);
                closures[atom].push(bond);
            } else {
                visited[other] = true;
                children[atom].push((other, bond));
                stack.push((other, 0));
            }
        }
    }

    let tree = marks::Tree {
        adjacency: &adjacency,
        children: &children,
        closures: &closures,
        roots: &roots,
    };
    let directions = marks::directions(molecule, &tree);

    enum Step {
        Atom(usize, Option<usize>),
        Text(char),
    }
    let mut output = String::new();
    let mut written = Vec::with_capacity(count);
    let mut open = BTreeMap::<usize, u8>::new();
    let mut busy = [false; 100];
    for (component, root) in roots.iter().enumerate() {
        if component > 0 {
            output.push('.');
        }
        let mut steps = vec![Step::Atom(*root, None)];
        let mut parents = vec![usize::MAX; count];
        while let Some(step) = steps.pop() {
            let (atom, via) = match step {
                Step::Text(character) => {
                    output.push(character);
                    continue;
                }
                Step::Atom(atom, via) => (atom, via),
            };
            if let Some(bond) = via {
                match directions.get(&bond) {
                    Some(rising) => output.push(if *rising { '/' } else { '\\' }),
                    None => output.push_str(bond_symbol(orders[bond], aromatic[parents[atom]], aromatic[atom])),
                }
            }
            written.push(molecule.atoms[atom].id);
            let parent = via.map(|_| parents[atom]);
            let chirality = marks::chirality(molecule, &tree, atom, parent);
            write_atom(molecule, &molecule.atoms[atom], aromatic[atom], chirality, &mut output);
            let mut closed = Vec::new();
            for bond in &closures[atom] {
                let digit = if let Some(digit) = open.remove(bond) {
                    closed.push(digit);
                    digit
                } else {
                    // 1 to 99, then 0; a molecule with more rings open at once than that
                    // has no SMILES this parser reads.
                    let digit = (1..100).find(|digit| !busy[usize::from(*digit)]).unwrap_or(0);
                    busy[usize::from(digit)] = true;
                    open.insert(*bond, digit);
                    let other = adjacency[atom]
                        .iter()
                        .find(|(_, candidate)| candidate == bond)
                        .map_or(atom, |(other, _)| *other);
                    output.push_str(bond_symbol(orders[*bond], aromatic[atom], aromatic[other]));
                    digit
                };
                if digit > 9 {
                    output.push('%');
                }
                output.push_str(&digit.to_string());
            }
            for digit in closed {
                busy[usize::from(digit)] = false;
            }
            // The last child continues the chain; the others are branches. The stack is
            // popped from the end, so push in reverse.
            for (position, (child, bond)) in children[atom].iter().enumerate().rev() {
                parents[*child] = atom;
                let branch = position + 1 < children[atom].len();
                if branch {
                    steps.push(Step::Text(')'));
                }
                steps.push(Step::Atom(*child, Some(*bond)));
                if branch {
                    steps.push(Step::Text('('));
                }
            }
        }
    }
    (output, written)
}

fn write_atom(molecule: &Molecule, atom: &Atom, aromatic: bool, chirality: Option<&str>, output: &mut String) {
    let symbol = if aromatic {
        atom.element.symbol().to_lowercase()
    } else {
        atom.element.symbol().to_owned()
    };
    let isotope = molecule.isotope(atom.id);
    if atom.element == Element::UNKNOWN && atom.charge == 0 && isotope.is_none() {
        output.push('*');
        return;
    }
    // A lowercase nitrogen without brackets is pyridine's: pyrrole's names its hydrogen.
    let bracket = (aromatic && matches!(symbol.as_str(), "n" | "p") && implicit_hydrogens(molecule, atom.id) > 0)
        || atom.charge != 0
        || chirality.is_some()
        || isotope.is_some()
        || !matches!(
            atom.element.symbol(),
            "B" | "C" | "N" | "O" | "P" | "S" | "F" | "Cl" | "Br" | "I"
        );
    if !bracket {
        output.push_str(&symbol);
        return;
    }
    output.push('[');
    if let Some(mass_number) = isotope {
        output.push_str(&mass_number.to_string());
    }
    output.push_str(&symbol);
    output.push_str(chirality.unwrap_or_default());
    // A bracket atom has no implied hydrogens, so the ones the model implies are spelled
    // out. Only for the organic elements: nobody means `[H+]` or a metal to gain any.
    let implied = match atom.element.symbol() {
        "B" | "C" | "N" | "O" | "P" | "S" | "F" | "Cl" | "Br" | "I" => implicit_hydrogens(molecule, atom.id),
        _ => 0,
    };
    match implied {
        0 => {}
        1 => output.push('H'),
        count => {
            output.push('H');
            output.push_str(&count.to_string());
        }
    }
    if atom.charge != 0 {
        output.push(if atom.charge > 0 { '+' } else { '-' });
        if atom.charge.unsigned_abs() > 1 {
            output.push_str(&atom.charge.unsigned_abs().to_string());
        }
    }
    output.push(']');
}

/// The bond text between two atoms, empty when it is what the parser assumes.
fn bond_symbol(order: BondOrder, from_aromatic: bool, to_aromatic: bool) -> &'static str {
    let both = from_aromatic && to_aromatic;
    match order {
        BondOrder::Double => "=",
        BondOrder::Triple => "#",
        BondOrder::Aromatic if both => "",
        BondOrder::Aromatic => ":",
        _ if both => "-",
        _ => "",
    }
}
