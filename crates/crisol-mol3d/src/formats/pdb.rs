//! The PDB reader.

use std::collections::{BTreeMap, HashMap};

use crisol_chem_core::{AtomId, BondId, BondOrder, Element};

use super::{FormatError, error};
use crate::scene::{Bond3D, Mol3dScene, Residue3D};

/// Which alternate location of each residue is read: the first one that appears.
///
/// Drawing them all puts two atoms where the molecule has one, a fraction of an Angstrom
/// apart and bonded to each other.
#[derive(Default)]
pub(super) struct Alternates(HashMap<(String, i32), String>);

impl Alternates {
    /// Whether an atom of `residue` at `location` belongs to the molecule shown.
    pub fn keep(&mut self, residue: &Residue3D, location: &str) -> bool {
        location.is_empty()
            || self
                .0
                .entry((residue.chain.clone(), residue.number))
                .or_insert_with(|| location.to_owned())
                == location
    }
}

/// Read a PDB file, using `CONECT` records when present and inferred bonds otherwise.
///
/// Only the first model of an ensemble is read, and only the first alternate location of
/// a residue. A partner repeated in a `CONECT` record is a double or triple bond.
///
/// # Errors
/// When the file holds no atoms.
pub fn parse_pdb(text: &str) -> Result<Mol3dScene, FormatError> {
    let mut scene = Mol3dScene::default();
    let mut serials = HashMap::<&str, AtomId>::new();
    let mut locations = Alternates::default();
    let mut links = BTreeMap::<(AtomId, AtomId), u8>::new();
    let mut first_model = true;
    for line in text.lines() {
        if line.starts_with("ENDMDL") {
            first_model = scene.atoms.is_empty();
        } else if line.starts_with("ATOM  ") || line.starts_with("HETATM") {
            if first_model {
                read_atom(line, &mut scene, &mut serials, &mut locations);
            }
        } else if line.starts_with("CONECT") {
            let Some((from, partners)) = conect(line, &serials) else {
                continue;
            };
            // Writers list a bond from both ends, so count each direction apart.
            let mut counts = BTreeMap::<AtomId, u8>::new();
            for to in partners.into_iter().filter(|to| *to != from) {
                *counts.entry(to).or_default() += 1;
            }
            for (to, count) in counts {
                let entry = links.entry((from.min(to), from.max(to))).or_default();
                *entry = (*entry).max(count);
            }
        }
    }
    if scene.atoms.is_empty() {
        return Err(error("no PDB atoms"));
    }
    for ((a, b), count) in links {
        scene.bonds.push(Bond3D {
            id: BondId::new(scene.bonds.len() as u32 + 1, 1),
            a,
            b,
            order: match count {
                2 => BondOrder::Double,
                3 => BondOrder::Triple,
                _ => BondOrder::Single,
            },
        });
    }
    // CONECT usually lists only ligands and unusual links; the rest are inferred around
    // the ones it declares.
    scene.infer_bonds();
    Ok(scene)
}

fn read_atom<'a>(
    line: &'a str,
    scene: &mut Mol3dScene,
    serials: &mut HashMap<&'a str, AtomId>,
    locations: &mut Alternates,
) {
    let field = |from: usize, to: usize| line.get(from..to).map(str::trim).unwrap_or_default();
    let value = |from: usize, to: usize| field(from, to).parse::<f64>().ok().filter(|value| value.is_finite());
    let (Some(x), Some(y), Some(z)) = (value(30, 38), value(38, 46), value(46, 54)) else {
        return;
    };
    let Some(element) = Element::from_symbol(field(76, 78))
        .filter(|_| !field(76, 78).is_empty())
        .or_else(|| element_of_name(line.get(12..16).unwrap_or_default()))
    else {
        return;
    };
    let residue = Residue3D {
        name: field(17, 20).to_owned(),
        chain: field(21, 22).to_owned(),
        number: field(22, 26).parse().unwrap_or(0),
    };
    if !locations.keep(&residue, field(16, 17)) {
        return;
    }
    let id = scene.push_atom(element, [x, y, z]);
    if let Some(atom) = scene.atoms.last_mut() {
        atom.label = Some(field(12, 16)).filter(|name| !name.is_empty()).map(str::to_owned);
        atom.residue = Some(residue);
        atom.b_factor = value(60, 66).unwrap_or(0.0);
        atom.occupancy = value(54, 60).unwrap_or(1.0);
    }
    // Past 99,999 atoms the serial is `*****` or in another base: the atom is still there,
    // and only a CONECT record needs the serial.
    serials.insert(field(6, 11), id);
}

/// The element of a four-column atom name: symbols are right-aligned in the first two
/// columns, so ` CA ` is a carbon and `CA  ` is calcium.
fn element_of_name(name: &str) -> Option<Element> {
    let one = |text: &str| {
        text.chars()
            .find(char::is_ascii_alphabetic)
            .and_then(|letter| Element::from_symbol(&letter.to_string()))
    };
    let starts_with_letter = name.starts_with(|first: char| first.is_ascii_alphabetic());
    // Four-character hydrogen names start in the first column: `HG11`, `HH12`.
    let long_hydrogen = name.starts_with('H') && name.trim().len() == 4;
    if !starts_with_letter || long_hydrogen {
        return one(name);
    }
    name.get(..2)
        .and_then(|symbol| Element::from_symbol(symbol.trim()))
        .or_else(|| one(name))
}

/// The atom of a `CONECT` record and its partners, repeated as they are in the record.
fn conect(line: &str, serials: &HashMap<&str, AtomId>) -> Option<(AtomId, Vec<AtomId>)> {
    // Five-digit serials leave no blank between the columns.
    let columns = (6..31)
        .step_by(5)
        .filter_map(|from| line.get(from..(from + 5).min(line.len())))
        .map(str::trim)
        .filter(|field| !field.is_empty());
    let read = |fields: Vec<&str>| {
        let from = serials.get(fields.first()?).copied()?;
        let partners = fields[1..]
            .iter()
            .filter_map(|serial| serials.get(serial).copied())
            .collect::<Vec<_>>();
        (!partners.is_empty()).then_some((from, partners))
    };
    // Some writers separate the serials with blanks and ignore the columns.
    read(columns.collect()).or_else(|| read(line.get(6..)?.split_whitespace().collect()))
}
