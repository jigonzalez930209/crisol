//! A practical SMILES reader/writer for the 2D editor.

use std::collections::BTreeMap;

use crisol_chem_core::{BondOrder, Element};

use crate::document::{ChemDocument, Molecule2D};

pub use crisol_chem_core::to_smiles;

/// Why a SMILES string could not be parsed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SmilesError {
    /// Human-readable reason.
    pub message: String,
}

impl std::fmt::Display for SmilesError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for SmilesError {}

#[derive(Clone, Debug, PartialEq)]
struct SmilesAtom {
    element: Element,
    charge: i8,
    aromatic: bool,
    hydrogens: usize,
    isotope: Option<u16>,
    /// `Some(true)` for `@@`, `Some(false)` for `@`.
    clockwise: Option<bool>,
}

/// A parsed SMILES graph.
#[derive(Clone, Debug, PartialEq)]
pub struct SmilesGraph {
    /// Atoms in parse order.
    pub atoms: Vec<Element>,
    /// Formal charges.
    pub charges: Vec<i8>,
    /// Aromatic flags.
    pub aromatic: Vec<bool>,
    /// Bonds with orders.
    pub bonds: Vec<(usize, usize, BondOrder)>,
    hydrogens: Vec<usize>,
    isotopes: Vec<Option<u16>>,
    stereo: stereo::Marks,
}

/// Parse a SMILES string.
///
/// Supports the organic subset, bracket atoms with charge/hydrogen counts, branches,
/// ring closures 1-9, aromatic lowercase atoms, and `-`, `=`, `#`, `:` bond symbols.
///
/// # Errors
/// When the string has an unknown atom, an unmatched branch/ring, or an invalid bond.
pub fn parse_smiles(text: &str) -> Result<SmilesGraph, SmilesError> {
    /// Most atoms one SMILES string may describe.
    const MAX_ATOMS: usize = 100_000;
    let chars = text.chars().collect::<Vec<_>>();
    let mut atoms = Vec::<SmilesAtom>::new();
    let mut bonds = Vec::<(usize, usize, BondOrder)>::new();
    let mut current = None::<usize>;
    let mut branches = Vec::<usize>::new();
    let mut rings = BTreeMap::<u8, (usize, Option<BondOrder>)>::new();
    let mut pending = None::<BondOrder>;
    let mut marks = stereo::Marks::default();
    let mut index = 0;
    while index < chars.len() {
        let character = chars[index];
        match character {
            '(' => {
                branches.push(current.ok_or_else(|| error("branch without an atom"))?);
                index += 1;
            }
            ')' => {
                current = Some(branches.pop().ok_or_else(|| error("unmatched `)`"))?);
                index += 1;
            }
            '-' => {
                pending = Some(BondOrder::Single);
                index += 1;
            }
            '=' => {
                pending = Some(BondOrder::Double);
                index += 1;
            }
            '#' => {
                pending = Some(BondOrder::Triple);
                index += 1;
            }
            ':' => {
                pending = Some(BondOrder::Aromatic);
                index += 1;
            }
            '/' | '\\' => {
                marks.pending = Some(character == '/');
                pending = Some(BondOrder::Single);
                index += 1;
            }
            '.' => {
                current = None;
                pending = None;
                marks.pending = None;
                index += 1;
            }
            '0'..='9' | '%' => {
                let number = if character == '%' {
                    let digits = chars.get(index + 1..index + 3).unwrap_or_default();
                    let [Some(tens), Some(ones)] = [0, 1].map(|at| digits.get(at).and_then(|digit| digit.to_digit(10)))
                    else {
                        return Err(error("`%` needs two ring digits"));
                    };
                    index += 3;
                    (tens * 10 + ones) as u8
                } else {
                    index += 1;
                    character as u8 - b'0'
                };
                let atom = current.ok_or_else(|| error("ring closure without an atom"))?;
                if let Some((other, stored)) = rings.remove(&number) {
                    let order = pending
                        .or(stored)
                        .unwrap_or_else(|| default_order(atoms[atom].aromatic, atoms[other].aromatic));
                    bonds.push((other, atom, order));
                    marks.close(number, other, atom);
                } else {
                    rings.insert(number, (atom, pending));
                    marks.open(number, atom);
                }
                marks.pending = None;
                pending = None;
            }
            '[' => {
                let start = index + 1;
                let mut end = start;
                while end < chars.len() && chars[end] != ']' {
                    end += 1;
                }
                if end >= chars.len() {
                    return Err(error("unclosed bracket atom"));
                }
                let body = chars[start..end].iter().collect::<String>();
                let atom = parse_bracket(&body)?;
                let atom_index = atoms.len();
                let aromatic = atom.aromatic;
                let hydrogen = atom.hydrogens == 1;
                atoms.push(atom);
                marks.atom(current, atom_index, hydrogen);
                if let Some(previous) = current {
                    let order = pending.unwrap_or_else(|| default_order(atoms[previous].aromatic, aromatic));
                    bonds.push((previous, atom_index, order));
                }
                current = Some(atom_index);
                pending = None;
                index = end + 1;
            }
            'C' | 'N' | 'O' | 'P' | 'S' | 'F' | 'I' | 'B' => {
                let mut symbol = String::from(character);
                if index + 1 < chars.len() && matches!((character, chars[index + 1]), ('C', 'l') | ('B', 'r')) {
                    symbol.push(chars[index + 1]);
                    index += 1;
                }
                let element = Element::from_symbol(&symbol).ok_or_else(|| error("unknown element"))?;
                let atom_index = atoms.len();
                atoms.push(SmilesAtom {
                    element,
                    charge: 0,
                    aromatic: false,
                    hydrogens: 0,
                    isotope: None,
                    clockwise: None,
                });
                marks.atom(current, atom_index, false);
                if let Some(previous) = current {
                    bonds.push((previous, atom_index, pending.unwrap_or(BondOrder::Single)));
                }
                current = Some(atom_index);
                pending = None;
                index += 1;
            }
            'c' | 'n' | 'o' | 's' | 'p' => {
                let element = Element::from_symbol(&character.to_uppercase().to_string())
                    .ok_or_else(|| error("unknown aromatic element"))?;
                let atom_index = atoms.len();
                atoms.push(SmilesAtom {
                    element,
                    charge: 0,
                    aromatic: true,
                    hydrogens: 0,
                    isotope: None,
                    clockwise: None,
                });
                marks.atom(current, atom_index, false);
                if let Some(previous) = current {
                    let order = pending.unwrap_or_else(|| default_order(atoms[previous].aromatic, true));
                    bonds.push((previous, atom_index, order));
                }
                current = Some(atom_index);
                pending = None;
                index += 1;
            }
            other => return Err(error(&format!("unexpected `{other}`"))),
        }
    }
    if atoms.len() > MAX_ATOMS {
        return Err(error("the SMILES has too many atoms"));
    }
    if !branches.is_empty() {
        return Err(error("unclosed branch"));
    }
    if !rings.is_empty() {
        return Err(error("unclosed ring"));
    }
    if atoms.is_empty() {
        return Err(error("empty SMILES"));
    }
    let hydrogens = atoms.iter().map(|atom| atom.hydrogens).collect::<Vec<_>>();
    marks.clockwise = atoms.iter().map(|atom| atom.clockwise).collect();
    Ok(SmilesGraph {
        atoms: atoms.iter().map(|atom| atom.element).collect(),
        charges: atoms.iter().map(|atom| atom.charge).collect(),
        aromatic: atoms.iter().map(|atom| atom.aromatic).collect(),
        bonds,
        hydrogens,
        isotopes: atoms.iter().map(|atom| atom.isotope).collect(),
        stereo: marks,
    })
}

fn parse_bracket(body: &str) -> Result<SmilesAtom, SmilesError> {
    let mass = body.chars().take_while(char::is_ascii_digit).collect::<String>();
    let isotope = if mass.is_empty() {
        None
    } else {
        let number = mass.parse::<u16>().ok().filter(|number| (1..=999).contains(number));
        Some(number.ok_or_else(|| error("isotope mass number out of range"))?)
    };
    let mut chars = body.chars().skip(mass.len()).peekable();
    let mut symbol = String::new();
    if let Some(first) = chars.next() {
        if !first.is_ascii_alphabetic() {
            return Err(error("bracket atom must start with an element"));
        }
        symbol.push(first);
        if first.is_ascii_lowercase() {
            while chars.peek().is_some_and(|next| next.is_ascii_lowercase()) {
                symbol.push(chars.next().unwrap_or_default());
            }
        } else {
            while chars
                .peek()
                .is_some_and(|next| next.is_ascii_lowercase() && symbol.len() == 1)
            {
                symbol.push(chars.next().unwrap_or_default());
            }
        }
    }
    let aromatic = symbol.chars().next().is_some_and(|first| first.is_ascii_lowercase());
    let element = Element::from_symbol(&symbol.to_uppercase()).ok_or_else(|| error("unknown bracket element"))?;
    let mut hydrogens = 0;
    let mut charge = 0;
    let rest = chars.collect::<String>();
    let clockwise = rest.find('@').map(|at| rest[at + 1..].starts_with('@'));
    if let Some(position) = rest.find('H') {
        let suffix = &rest[position + 1..];
        let digits = suffix
            .chars()
            .take_while(|character| character.is_ascii_digit())
            .collect::<String>();
        hydrogens = digits.parse().unwrap_or(1);
        // `to_molecule` adds one atom per hydrogen, so an unchecked count is a memory bomb.
        if hydrogens > MAX_BRACKET_HYDROGENS {
            return Err(error("too many hydrogens on a bracket atom"));
        }
    }
    for sign in ['+', '-'] {
        if let Some(position) = rest.find(sign) {
            let digits = rest[position + 1..]
                .chars()
                .take_while(|character| character.is_ascii_digit())
                .collect::<String>();
            // `[Fe++]` repeats the sign instead of giving a digit.
            let repeated = rest[position..]
                .chars()
                .take_while(|character| *character == sign)
                .count();
            let magnitude = if digits.is_empty() {
                i8::try_from(repeated).unwrap_or(i8::MAX)
            } else {
                digits.parse::<i8>().map_err(|_| error("charge out of range"))?
            };
            charge = if sign == '+' { magnitude } else { -magnitude };
            break;
        }
    }
    Ok(SmilesAtom {
        element,
        charge,
        aromatic,
        hydrogens,
        isotope,
        clockwise,
    })
}

/// Most explicit hydrogens accepted inside one bracket atom.
const MAX_BRACKET_HYDROGENS: usize = 8;

fn default_order(left: bool, right: bool) -> BondOrder {
    if left && right {
        BondOrder::Aromatic
    } else {
        BondOrder::Single
    }
}

fn error(message: &str) -> SmilesError {
    SmilesError {
        message: message.to_owned(),
    }
}

impl SmilesGraph {
    /// Build a 2D molecule with a deterministic force-directed layout.
    pub fn to_molecule(&self) -> Molecule2D {
        let mut molecule = Molecule2D::new();
        let count = self.atoms.len();
        let mut ids = Vec::with_capacity(count);
        for index in 0..count {
            let angle = std::f64::consts::TAU * index as f64 / count.max(1) as f64;
            let radius = 1.4 * (count as f64).sqrt();
            let id = molecule.add_atom(self.atoms[index], [radius * angle.cos(), radius * angle.sin(), 0.0]);
            if let Some(atom) = molecule.atom_mut(id) {
                atom.charge = self.charges[index];
            }
            molecule.set_isotope(id, self.isotopes[index]);
            ids.push(id);
        }
        for (a, b, order) in &self.bonds {
            if let (Some(a), Some(b)) = (ids.get(*a), ids.get(*b)) {
                let _ = molecule.add_bond(*a, *b, *order);
            }
        }
        for (index, count) in self.hydrogens.iter().enumerate() {
            if let Some(parent) = ids.get(index) {
                for _ in 0..*count {
                    let position = molecule.atom(*parent).map_or([0.0, 0.0, 0.0], |atom| atom.position);
                    let hydrogen = molecule.add_atom(
                        Element::from_symbol("H").unwrap_or(Element::UNKNOWN),
                        [position[0] + 1.0, position[1] + 0.5, position[2]],
                    );
                    let _ = molecule.add_bond(*parent, hydrogen, BondOrder::Single);
                }
            }
        }
        crate::layout::relax(&mut molecule);
        self.stereo.apply(&mut molecule, &ids);
        molecule
    }

    /// Add the parsed graph at `center` and return its atom ids.
    pub fn insert(&self, document: &mut ChemDocument, center: [f64; 2]) -> Vec<crisol_chem_core::AtomId> {
        let molecule = self.to_molecule();
        insert_molecule(document, &molecule, center)
    }
}

/// Copy a laid-out molecule into a document, offset by `offset`.
pub(crate) fn insert_molecule(
    document: &mut ChemDocument,
    molecule: &Molecule2D,
    offset: [f64; 2],
) -> Vec<crisol_chem_core::AtomId> {
    let mut ids = Vec::new();
    for atom in &molecule.atoms {
        let id = document.molecule.add_atom(
            atom.element,
            [atom.position[0] + offset[0], atom.position[1] + offset[1], 0.0],
        );
        if let Some(target) = document.molecule.atom_mut(id) {
            target.charge = atom.charge;
            target.label.clone_from(&atom.label);
        }
        document.molecule.set_isotope(id, molecule.isotope(atom.id));
        ids.push(id);
    }
    for bond in &molecule.bonds {
        let a = molecule.atoms.iter().position(|atom| atom.id == bond.a);
        let b = molecule.atoms.iter().position(|atom| atom.id == bond.b);
        if let (Some(a), Some(b)) = (a, b)
            && let (Some(a), Some(b)) = (ids.get(a), ids.get(b))
        {
            let Ok(added) = document.molecule.add_bond(*a, *b, bond.order) else {
                continue;
            };
            if let Some(added) = document.molecule.bonds.iter_mut().find(|other| other.id == added) {
                added.stereo = bond.stereo;
            }
        }
    }
    ids
}

pub(crate) mod stereo;

#[cfg(test)]
mod tests;
