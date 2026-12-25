//! Molfile V2000/V3000, SDF, and RXN readers and writers.

use std::collections::HashMap;

use crisol_chem_core::{AtomId, Bond, BondOrder, BondStereo, Element};

use crate::document::Molecule2D;

/// Why a molfile could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MolfileError {
    /// Human-readable reason.
    pub message: String,
}

impl std::fmt::Display for MolfileError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for MolfileError {}

impl From<crate::Chem2dError> for MolfileError {
    fn from(error: crate::Chem2dError) -> Self {
        Self {
            message: error.to_string(),
        }
    }
}

impl From<crisol_chem_core::ChemError> for MolfileError {
    fn from(error: crisol_chem_core::ChemError) -> Self {
        Self {
            message: error.to_string(),
        }
    }
}

/// Write a V2000 molfile.
///
/// A molecule the format cannot hold is written as V3000: more than 999 atoms or bonds,
/// coordinates too large for their columns, or a dative or dotted bond.
pub fn to_v2000(molecule: &Molecule2D, name: &str) -> String {
    let too_far = |value: &f64| !(-9_999.0..=99_999.0).contains(value);
    if molecule.atoms.len() > 999
        || molecule.bonds.len() > 999
        || molecule.atoms.iter().any(|atom| atom.position.iter().any(too_far))
        || molecule.bonds.iter().any(|bond| bond_type(bond) > 4)
    {
        return to_v3000(molecule, name);
    }
    let bonds = numbered_bonds(molecule);
    let mut output = format!(
        "{}\n  crisol\n\n{:>3}{:>3}  0  0  0  0  0  0  0  0999 V2000\n",
        sanitize_name(name),
        molecule.atoms.len(),
        bonds.len()
    );
    for atom in &molecule.atoms {
        let [x, y, z] = atom.position;
        let symbol = written_symbol(atom.element);
        output.push_str(&format!(
            "{x:>10.4}{y:>10.4}{z:>10.4} {symbol:<3} 0  0  0  0  0  0  0  0  0  0  0  0\n"
        ));
    }
    for (a, b, bond) in bonds {
        let stereo = match (bond.order, bond.stereo) {
            (BondOrder::Double, BondStereo::Either) => 3,
            (_, BondStereo::Wedge) => 1,
            (_, BondStereo::Wavy | BondStereo::Either) => 4,
            (_, BondStereo::Hash) => 6,
            _ => 0,
        };
        output.push_str(&format!("{a:>3}{b:>3}{:>3}{stereo:>3}  0  0  0\n", bond_type(bond)));
    }
    let charges = molecule.atoms.iter().enumerate().filter(|(_, atom)| atom.charge != 0);
    let charges = charges.map(|(index, atom)| (index + 1, i32::from(atom.charge)));
    push_property(&mut output, "CHG", &charges.collect::<Vec<_>>());
    let isotopes = molecule.atoms.iter().enumerate();
    let isotopes = isotopes.filter_map(|(index, atom)| Some((index + 1, i32::from(molecule.isotope(atom.id)?))));
    push_property(&mut output, "ISO", &isotopes.collect::<Vec<_>>());
    output.push_str("M  END\n");
    output
}

/// Write `M  CHG`-like lines. The format allows eight entries on each.
fn push_property(output: &mut String, name: &str, entries: &[(usize, i32)]) {
    for chunk in entries.chunks(8) {
        output.push_str(&format!("M  {name}{:>3}", chunk.len()));
        for (atom, value) in chunk {
            output.push_str(&format!("{atom:>4}{value:>4}"));
        }
        output.push('\n');
    }
}

/// The bonds with the 1-based numbers of their atoms.
fn numbered_bonds(molecule: &Molecule2D) -> Vec<(usize, usize, &Bond)> {
    let numbers = molecule.atoms.iter().zip(1..).map(|(atom, number)| (atom.id, number));
    let numbers = numbers.collect::<HashMap<AtomId, usize>>();
    let numbered = |bond: &'_ Bond| Some((*numbers.get(&bond.a)?, *numbers.get(&bond.b)?));
    let bonds = molecule.bonds.iter();
    bonds
        .filter_map(|bond| numbered(bond).map(|(a, b)| (a, b, bond)))
        .collect()
}

/// The CTfile bond type. Types 9 and 10 exist in V3000 only.
fn bond_type(bond: &Bond) -> u8 {
    match bond.order {
        BondOrder::Dative => 9,
        BondOrder::Single if bond.stereo == BondStereo::Dotted => 10,
        BondOrder::Double => 2,
        BondOrder::Triple => 3,
        BondOrder::Aromatic => 4,
        _ => 1,
    }
}

/// The order of a CTfile bond type, and the drawing it asks for.
fn read_bond_type(kind: u8) -> (BondOrder, BondStereo) {
    match kind {
        2 => (BondOrder::Double, BondStereo::None),
        3 => (BondOrder::Triple, BondStereo::None),
        4 => (BondOrder::Aromatic, BondStereo::None),
        9 => (BondOrder::Dative, BondStereo::None),
        10 => (BondOrder::Single, BondStereo::Dotted),
        _ => (BondOrder::Single, BondStereo::None),
    }
}

/// Undefined stereochemistry: a wavy single bond or a crossed double one.
fn undefined(order: BondOrder) -> BondStereo {
    match order {
        BondOrder::Double => BondStereo::Either,
        _ => BondStereo::Wavy,
    }
}

fn written_symbol(element: Element) -> &'static str {
    match element {
        Element::UNKNOWN => "*",
        element => element.symbol(),
    }
}

/// The element of a CTfile symbol, with the mass number of deuterium and tritium. Query
/// atoms, R groups and atom lists have an unknown element.
fn read_symbol(symbol: &str) -> Option<(Element, Option<u16>)> {
    match symbol {
        "D" => Some((Element::from_symbol("H")?, Some(2))),
        "T" => Some((Element::from_symbol("H")?, Some(3))),
        "*" | "A" | "Q" | "L" | "LP" | "R" | "R#" => Some((Element::UNKNOWN, None)),
        list if list.starts_with(['[', '"']) || list.starts_with("NOT") => Some((Element::UNKNOWN, None)),
        symbol => Some((Element::from_symbol(symbol)?, None)),
    }
}

/// A fixed-width column, or `None` when it is out of range or splits a character.
fn field(line: &str, from: usize, to: usize) -> Option<&str> {
    line.get(from..to.min(line.len())).map(str::trim)
}

fn number<T: std::str::FromStr>(line: &str, from: usize, to: usize) -> Option<T> {
    field(line, from, to).and_then(|part| part.parse().ok())
}

/// Read a V2000 or V3000 molfile.
///
/// # Errors
/// When the counts line, an atom, or a bond is malformed.
pub fn from_molfile(text: &str) -> Result<Molecule2D, MolfileError> {
    let lines = text.lines().collect::<Vec<_>>();
    // The title may hold any words, so the version counts only after the numbers.
    let version =
        |line: &str, version: &str| line.trim_end().ends_with(version) && number::<usize>(line, 0, 3).is_some();
    if lines.iter().any(|line| version(line, "V3000")) {
        return from_v3000(text);
    }
    let counts = lines
        .iter()
        .position(|line| version(line, "V2000"))
        .ok_or_else(|| error("missing V2000 counts line"))?;
    let count_line = lines[counts];
    let atom_count = number::<usize>(count_line, 0, 3).ok_or_else(|| error("invalid atom count"))?;
    let bond_count = number::<usize>(count_line, 3, 6).ok_or_else(|| error("invalid bond count"))?;
    let end = lines
        .iter()
        .position(|line| line.starts_with("M  END"))
        .unwrap_or(lines.len());
    let body = lines.get(counts + 1..end).unwrap_or_default();
    let atom_lines = body.get(..atom_count).ok_or_else(|| error("truncated atom block"))?;
    let bond_lines = body
        .get(atom_count..atom_count + bond_count)
        .ok_or_else(|| error("truncated bond block"))?;
    let properties = &body[atom_count + bond_count..];
    let has = |name: &str| properties.iter().any(|line| line.starts_with(name));
    // The property block replaces what the atom block says of charges and isotopes.
    let (charges_below, isotopes_below) = (has("M  CHG") || has("M  RAD"), has("M  ISO"));

    let mut molecule = Molecule2D::new();
    let mut ids = Vec::with_capacity(atom_count);
    // `str::get` instead of `[a..b]`: a multi-byte character inside a fixed column would
    // make the slice panic on untrusted input.
    for line in atom_lines {
        let coordinate = |from: usize, to: usize, name: &str| {
            number::<f64>(line, from, to)
                .filter(|value| value.is_finite())
                .ok_or_else(|| error(name))
        };
        let x = coordinate(0, 10, "bad x")?;
        let y = coordinate(10, 20, "bad y")?;
        let z = coordinate(20, 30, "bad z")?;
        let symbol = field(line, 31, 34).ok_or_else(|| error("short atom line"))?;
        let (element, mut isotope) = read_symbol(symbol).ok_or_else(|| error("unknown element"))?;
        let id = molecule.add_atom(element, [x, y, z]);
        if !isotopes_below && let Some(shift @ (-3..=-1 | 1..=4)) = number::<i16>(line, 34, 36) {
            let mass = element.atomic_mass().round() as i16 + shift;
            isotope = u16::try_from(mass).ok().filter(|mass| *mass > 0);
        }
        molecule.set_isotope(id, isotope);
        if !charges_below
            && let Some(code @ (1..=3 | 5..=7)) = number::<i8>(line, 36, 39)
            && let Some(atom) = molecule.atom_mut(id)
        {
            atom.charge = 4 - code;
        }
        ids.push(id);
    }
    for line in bond_lines {
        let a = number::<usize>(line, 0, 3).ok_or_else(|| error("bad bond atom"))?;
        let b = number::<usize>(line, 3, 6).ok_or_else(|| error("bad bond atom"))?;
        let (order, drawn) = read_bond_type(number(line, 6, 9).unwrap_or(1));
        let stereo = match number::<u8>(line, 9, 12) {
            Some(1) => BondStereo::Wedge,
            Some(3 | 4) => undefined(order),
            Some(6) => BondStereo::Hash,
            _ => drawn,
        };
        // Atom numbers are 1-based; a bond to an atom that is not there is left out.
        if let (Some(a), Some(b)) = (
            a.checked_sub(1).and_then(|index| ids.get(index)),
            b.checked_sub(1).and_then(|index| ids.get(index)),
        ) {
            let id = molecule.add_bond(*a, *b, order)?;
            if let Some(entry) = molecule.bonds.iter_mut().find(|entry| entry.id == id) {
                entry.stereo = stereo;
            }
        }
    }
    for (atom, charge) in property(properties, "M  CHG") {
        if let Some(entry) = ids.get(atom).and_then(|id| molecule.atom_mut(*id))
            && let Ok(charge) = i8::try_from(charge)
        {
            entry.charge = charge;
        }
    }
    for (atom, mass) in property(properties, "M  ISO") {
        if let Some(id) = ids.get(atom)
            && let Ok(mass @ 1..=999) = u16::try_from(mass)
        {
            molecule.set_isotope(*id, Some(mass));
        }
    }
    Ok(molecule)
}

/// The entries of every `M  CHG`-like line: the index of the atom and its value.
fn property(lines: &[&str], name: &str) -> Vec<(usize, i32)> {
    let mut entries = Vec::new();
    for line in lines.iter().filter_map(|line| line.strip_prefix(name)) {
        let numbers = line.split_whitespace().filter_map(|part| part.parse::<i32>().ok());
        // The first number is the entry count.
        for pair in numbers.skip(1).collect::<Vec<_>>().chunks_exact(2) {
            if let Some(atom) = usize::try_from(pair[0]).ok().and_then(|atom| atom.checked_sub(1)) {
                entries.push((atom, pair[1]));
            }
        }
    }
    entries
}

/// Write a V3000 molfile.
pub fn to_v3000(molecule: &Molecule2D, name: &str) -> String {
    let bonds = numbered_bonds(molecule);
    let mut output = format!(
        "{}\n  crisol\n\n  0  0  0  0  0  0  0  0  0  0999 V3000\nM  V30 BEGIN CTAB\nM  V30 COUNTS {} {} 0 0 0\nM  V30 BEGIN ATOM\n",
        sanitize_name(name),
        molecule.atoms.len(),
        bonds.len()
    );
    for (index, atom) in molecule.atoms.iter().enumerate() {
        // Field six is the atom-atom mapping number; the charge is the `CHG=` property.
        let charge = if atom.charge == 0 {
            String::new()
        } else {
            format!(" CHG={}", atom.charge)
        };
        let mass = molecule
            .isotope(atom.id)
            .map_or_else(String::new, |mass_number| format!(" MASS={mass_number}"));
        output.push_str(&format!(
            "M  V30 {} {} {:.4} {:.4} {:.4} 0{charge}{mass}\n",
            index + 1,
            written_symbol(atom.element),
            atom.position[0],
            atom.position[1],
            atom.position[2],
        ));
    }
    output.push_str("M  V30 END ATOM\nM  V30 BEGIN BOND\n");
    for (index, (a, b, bond)) in bonds.into_iter().enumerate() {
        let stereo = match bond.stereo {
            BondStereo::Wedge => " CFG=1",
            BondStereo::Wavy | BondStereo::Either => " CFG=2",
            BondStereo::Hash => " CFG=3",
            _ => "",
        };
        output.push_str(&format!("M  V30 {} {} {a} {b}{stereo}\n", index + 1, bond_type(bond)));
    }
    output.push_str("M  V30 END BOND\nM  V30 END CTAB\nM  END\n");
    output
}

/// Read a V3000 molfile.
///
/// # Errors
/// When a V30 atom or bond line is malformed, or there are fewer than announced.
pub fn from_v3000(text: &str) -> Result<Molecule2D, MolfileError> {
    let mut molecule = Molecule2D::new();
    let mut ids = HashMap::new();
    let mut section = "";
    let mut counts = None;
    let mut bond_lines = 0;
    let mut lines = text.lines().filter_map(|line| line.strip_prefix("M  V30 "));
    while let Some(line) = lines.next() {
        // A `-` at the end continues the entry on the next line.
        let mut entry = line.trim().to_owned();
        while entry.ends_with('-')
            && let Some(more) = lines.next()
        {
            entry.pop();
            entry.push_str(more.trim_end());
        }
        let fields = entry.split_whitespace().collect::<Vec<_>>();
        let value = |key: &str| fields.iter().skip(4).find_map(|field| field.strip_prefix(key));
        match (section, fields.as_slice()) {
            (_, ["BEGIN", "ATOM"]) => section = "atom",
            (_, ["BEGIN", "BOND"]) => section = "bond",
            (_, ["BEGIN" | "END", ..]) => section = "",
            ("", ["COUNTS", atoms, bonds, ..]) => {
                counts = atoms.parse::<usize>().ok().zip(bonds.parse::<usize>().ok());
            }
            ("atom", [index, symbol, x, y, z, ..]) => {
                let index = index.parse::<usize>().map_err(|_| error("bad V30 atom number"))?;
                let (element, isotope) = read_symbol(symbol).ok_or_else(|| error("unknown V30 element"))?;
                let coordinate = |field: &str, name: &str| {
                    let value = field.parse::<f64>().ok();
                    value.filter(|value| value.is_finite()).ok_or_else(|| error(name))
                };
                let position = [
                    coordinate(x, "bad V30 x")?,
                    coordinate(y, "bad V30 y")?,
                    coordinate(z, "bad V30 z")?,
                ];
                let id = molecule.add_atom(element, position);
                if let Some(charge) = value("CHG=").and_then(|value| value.parse().ok())
                    && let Some(atom) = molecule.atom_mut(id)
                {
                    atom.charge = charge;
                }
                let mass = value("MASS=").and_then(|value| value.parse::<u16>().ok());
                molecule.set_isotope(id, mass.filter(|mass| (1..=999).contains(mass)).or(isotope));
                ids.insert(index, id);
            }
            ("bond", [_, kind, a, b, ..]) => {
                bond_lines += 1;
                let (order, drawn) = read_bond_type(kind.parse().unwrap_or(1));
                let stereo = match value("CFG=") {
                    Some("1") => BondStereo::Wedge,
                    Some("2") => undefined(order),
                    Some("3") => BondStereo::Hash,
                    _ => drawn,
                };
                // A bond to an atom that is not there is left out.
                let atom = |field: &str| field.parse::<usize>().ok().and_then(|number| ids.get(&number));
                if let (Some(a), Some(b)) = (atom(a), atom(b))
                    && let Ok(id) = molecule.add_bond(*a, *b, order)
                    && let Some(entry) = molecule.bonds.iter_mut().find(|entry| entry.id == id)
                {
                    entry.stereo = stereo;
                }
            }
            _ => {}
        }
    }
    match counts {
        None if ids.is_empty() => Err(error("no V30 atoms")),
        Some((atoms, _)) if molecule.atoms.len() < atoms => Err(error("truncated V30 atom block")),
        Some((_, bonds)) if bond_lines < bonds => Err(error("truncated V30 bond block")),
        _ => Ok(molecule),
    }
}

fn sanitize_name(name: &str) -> String {
    name.replace(['\n', '\r'], " ")
        .replace("$$$$", "$ $ $ $")
        .replace("$MOL", "$ MOL")
}

/// Write an SDF with one molecule per record.
pub fn to_sdf(documents: &[crate::document::ChemDocument]) -> String {
    let mut output = String::new();
    for document in documents {
        output.push_str(&to_v2000(&document.molecule, &document.name));
        output.push_str("$$$$\n");
    }
    output
}

/// Read every record of an SDF.
pub fn from_sdf(text: &str) -> Vec<Result<Molecule2D, MolfileError>> {
    split_at_lines(text, "$$$$")
        .iter()
        .filter(|record| !record.trim().is_empty())
        .map(|record| from_molfile(record))
        .collect()
}

/// The parts of `text` between the lines that start with `mark`.
fn split_at_lines(text: &str, mark: &str) -> Vec<String> {
    let mut parts = vec![String::new()];
    for line in text.lines() {
        if line.starts_with(mark) {
            parts.push(String::new());
        } else if let Some(part) = parts.last_mut() {
            part.push_str(line);
            part.push('\n');
        }
    }
    parts
}

/// Write an RXN with its reactants and products.
pub fn to_rxn(reactants: &[Molecule2D], products: &[Molecule2D]) -> String {
    let mut output = format!("$RXN\n\n  crisol\n\n{:>3}{:>3}\n", reactants.len(), products.len());
    for molecule in reactants.iter().chain(products) {
        output.push_str("$MOL\n");
        output.push_str(&to_v2000(molecule, "mol"));
    }
    output
}

/// Read an RXN into reactants and products.
///
/// # Errors
/// When the counts line or a `$MOL` block is malformed.
pub fn from_rxn(text: &str) -> Result<(Vec<Molecule2D>, Vec<Molecule2D>), MolfileError> {
    let parts = split_at_lines(text, "$MOL");
    // The counts are the last line of the header; the name and the comment are free text.
    let counts = parts[0].lines().rev().find(|line| !line.trim().is_empty());
    let counts = counts.ok_or_else(|| error("missing RXN counts"))?;
    let spaced = counts.split_whitespace().map(|part| part.parse::<usize>().ok());
    let (reactants, products) = match spaced.collect::<Option<Vec<_>>>().as_deref() {
        Some([reactants, products, ..]) => Some((*reactants, *products)),
        // Three-digit counts leave no space between them.
        _ => number(counts, 0, 3).zip(number(counts, 3, 6)),
    }
    .ok_or_else(|| error("invalid RXN counts"))?;
    let mut blocks = parts.iter().skip(1).map(|block| from_molfile(block));
    let mut read = |count: usize, missing: &str| {
        (0..count)
            .map(|_| blocks.next().unwrap_or_else(|| Err(error(missing))))
            .collect::<Result<Vec<_>, _>>()
    };
    Ok((read(reactants, "missing reactant")?, read(products, "missing product")?))
}

fn error(message: &str) -> MolfileError {
    MolfileError {
        message: message.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn water() -> Molecule2D {
        let mut molecule = Molecule2D::new();
        let o = molecule.add_atom(Element::from_symbol("O").expect("O"), [0.0, 0.0, 0.0]);
        let h1 = molecule.add_atom(Element::from_symbol("H").expect("H"), [0.9, 0.0, 0.0]);
        let h2 = molecule.add_atom(Element::from_symbol("H").expect("H"), [-0.9, 0.0, 0.0]);
        molecule.add_bond(o, h1, BondOrder::Single).expect("bond");
        molecule.add_bond(o, h2, BondOrder::Single).expect("bond");
        molecule
    }

    #[test]
    fn v2000_round_trips() {
        let source = water();
        let text = to_v2000(&source, "water");
        let molecule = from_molfile(&text).expect("parse");
        assert_eq!(molecule.atoms.len(), 3);
        assert_eq!(molecule.bonds.len(), 2);
    }

    #[test]
    fn v3000_round_trips() {
        let source = water();
        let text = to_v3000(&source, "water");
        let molecule = from_molfile(&text).expect("parse");
        assert_eq!(molecule.atoms.len(), 3);
        assert_eq!(molecule.bonds.len(), 2);
    }

    #[test]
    fn sdf_round_trips_two_records() {
        let document = crate::document::ChemDocument {
            id: crisol_chem_core::DocumentId::new(1),
            name: "water".to_owned(),
            molecule: water(),
            superatoms: Vec::new(),
            annotations: Vec::new(),
        };
        let text = to_sdf(&[document.clone(), document]);
        let records = from_sdf(&text);
        assert_eq!(records.len(), 2);
        assert!(
            records
                .iter()
                .all(|record| record.as_ref().is_ok_and(|molecule| molecule.atoms.len() == 3))
        );
    }

    #[test]
    fn a_record_name_cannot_inject_a_newline_or_an_sdf_delimiter() {
        let text = to_sdf(&[crate::document::ChemDocument {
            id: crisol_chem_core::DocumentId::new(1),
            name: "bad\n$$$$\nM  END".to_owned(),
            molecule: water(),
            superatoms: Vec::new(),
            annotations: Vec::new(),
        }]);
        assert_eq!(text.matches("$$$$").count(), 1);
        assert!(!text.contains("bad\n"), "{text}");
    }

    #[test]
    fn rxn_round_trips() {
        let text = to_rxn(&[water()], &[water()]);
        let (reactants, products) = from_rxn(&text).expect("parse");
        assert_eq!(reactants.len(), 1);
        assert_eq!(products.len(), 1);
    }
}
