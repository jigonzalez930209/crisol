//! A compact CDXML subset for the 2D editor.

use std::collections::HashMap;

use crisol_chem_core::{AtomId, BondOrder, BondStereo, Element};
use roxmltree::{Document, Node, ParsingOptions};

use crate::document::Molecule2D;
use crate::molfile::MolfileError;

/// The bond length of an ACS drawing in ChemDraw, in points.
const POINTS: f64 = 14.4;
/// The bond length of this editor, in ångström.
const BOND: f64 = 1.5;
/// Nicknames inside nicknames, at most.
const MAX_DEPTH: usize = 16;

/// Write a CDXML document with one fragment, in points and with y down.
pub fn to_cdxml(molecule: &Molecule2D) -> String {
    let mut output = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<CDXML BondLength=\"{POINTS}\"><page id=\"1\"><fragment id=\"2\">\n"
    );
    let scale = POINTS / BOND;
    // Keep the drawing on the page, a bond away from its corner.
    let [left, _, _, top] = molecule.bounds().unwrap_or_default();
    let mut ids = HashMap::<AtomId, usize>::new();
    for (id, atom) in (3..).zip(&molecule.atoms) {
        ids.insert(atom.id, id);
        let isotope = molecule
            .isotope(atom.id)
            .map_or_else(String::new, |mass_number| format!(" Isotope=\"{mass_number}\""));
        let kind = if atom.element == Element::UNKNOWN {
            " NodeType=\"Unspecified\"".to_owned()
        } else {
            format!(" Element=\"{}\"", atom.element.atomic_number())
        };
        output.push_str(&format!(
            "  <n id=\"{id}\" p=\"{:.2} {:.2}\"{kind} Charge=\"{}\"{isotope}/>\n",
            (atom.position[0] - left) * scale + POINTS,
            (top - atom.position[1]) * scale + POINTS,
            atom.charge
        ));
    }
    for (id, bond) in (molecule.atoms.len() + 3..).zip(&molecule.bonds) {
        let (Some(a), Some(b)) = (ids.get(&bond.a), ids.get(&bond.b)) else {
            continue;
        };
        let order = match bond.order {
            BondOrder::Double => "2",
            BondOrder::Triple => "3",
            BondOrder::Aromatic => "1.5",
            BondOrder::Dative => "dative",
            _ => "1",
        };
        let display = match bond.stereo {
            BondStereo::Wedge => " Display=\"WedgeBegin\"",
            BondStereo::Hash => " Display=\"WedgedHashBegin\"",
            BondStereo::Wavy | BondStereo::Either => " Display=\"Wavy\"",
            BondStereo::Dotted => " Display=\"Dash\"",
            _ => "",
        };
        output.push_str(&format!(
            "  <b id=\"{id}\" B=\"{a}\" E=\"{b}\" Order=\"{order}\"{display}/>\n"
        ));
    }
    output.push_str("</fragment></page></CDXML>\n");
    output
}

/// What a CDXML node stands for.
enum Place {
    Atom(AtomId),
    /// A nickname such as `Ph`, drawn as one node: its atoms that bonds from outside meet.
    Group(Vec<String>),
}

/// Read the atoms and bonds of a CDXML document.
///
/// Coordinates are turned to y up and scaled to the bond length of the editor. A nickname
/// that holds its structure, such as `Ph`, is read as that structure.
///
/// # Errors
/// When the XML, an atom or a bond is malformed.
pub fn from_cdxml(text: &str) -> Result<Molecule2D, MolfileError> {
    let options = ParsingOptions {
        allow_dtd: true,
        ..Default::default()
    };
    let document =
        Document::parse_with_options(text, options).map_err(|reason| error(&format!("bad CDXML: {reason}")))?;
    let named = |name: &'static str| document.descendants().filter(move |node| node.has_tag_name(name));
    // Where a bond of a nickname leaves it: the atom inside that the connection point holds.
    let mut exits = HashMap::<&str, &str>::new();
    let mut points = std::collections::HashSet::new();
    for node in named("n") {
        if node.attribute("NodeType") == Some("ExternalConnectionPoint")
            && let Some(id) = node.attribute("id")
        {
            points.insert(id);
        }
    }
    for bond in named("b") {
        if let (Some(a), Some(b)) = (bond.attribute("B"), bond.attribute("E")) {
            if points.contains(a) {
                exits.insert(a, b);
            } else if points.contains(b) {
                exits.insert(b, a);
            }
        }
    }
    let mut molecule = Molecule2D::new();
    let mut places = HashMap::<&str, Place>::new();
    for node in named("n") {
        let id = node.attribute("id").ok_or_else(|| error("CDXML atom without id"))?;
        if points.contains(id) {
            continue;
        }
        if let Some(inside) = node.children().find(|child| child.has_tag_name("fragment")) {
            let exits = inside
                .children()
                .filter_map(|child| exits.get(child.attribute("id")?))
                .map(|exit| (*exit).to_owned())
                .collect();
            places.insert(id, Place::Group(exits));
            continue;
        }
        places.insert(id, Place::Atom(read_atom(&mut molecule, node)?));
    }
    let mut used = HashMap::<String, usize>::new();
    let mut resolve = |id: &str| {
        let mut id = id.to_owned();
        for _ in 0..MAX_DEPTH {
            match places.get(id.as_str())? {
                Place::Atom(atom) => return Some(*atom),
                Place::Group(exits) => {
                    let next = used.entry(id.clone()).or_default();
                    let exit = exits.get(*next).or(exits.last())?.clone();
                    *next += 1;
                    id = exit;
                }
            }
        }
        None
    };
    for bond in named("b") {
        let (Some(a), Some(b)) = (bond.attribute("B"), bond.attribute("E")) else {
            continue;
        };
        if points.contains(a) || points.contains(b) {
            continue;
        }
        let order = match bond.attribute("Order") {
            Some("2") => BondOrder::Double,
            Some("3") => BondOrder::Triple,
            // Files of earlier versions of this crate have `4`.
            Some("1.5" | "4") => BondOrder::Aromatic,
            Some("dative") => BondOrder::Dative,
            _ => BondOrder::Single,
        };
        let display = bond.attribute("Display").unwrap_or_default();
        let stereo = match (display, bond.attribute("Order")) {
            ("WedgeBegin" | "WedgeEnd", _) => BondStereo::Wedge,
            ("WedgedHashBegin" | "WedgedHashEnd", _) => BondStereo::Hash,
            ("Wavy", _) if order == BondOrder::Double => BondStereo::Either,
            ("Wavy", _) => BondStereo::Wavy,
            ("Dash" | "Dot", _) | (_, Some("hydrogen")) if order == BondOrder::Single => BondStereo::Dotted,
            _ => BondStereo::None,
        };
        let (Some(mut a), Some(mut b)) = (resolve(a), resolve(b)) else {
            continue;
        };
        // The narrow end of a wedge is at the first atom.
        if display.ends_with("End") {
            std::mem::swap(&mut a, &mut b);
        }
        if let Ok(id) = molecule.add_bond(a, b, order)
            && let Some(entry) = molecule.bonds.iter_mut().find(|entry| entry.id == id)
        {
            entry.stereo = stereo;
        }
    }
    if molecule.atoms.is_empty() {
        return Err(error("no CDXML atoms"));
    }
    let announced = document.root_element().attribute("BondLength");
    rescale(&mut molecule, announced.and_then(|length| length.parse().ok()));
    Ok(molecule)
}

fn read_atom(molecule: &mut Molecule2D, node: Node<'_, '_>) -> Result<AtomId, MolfileError> {
    let element = match (node.attribute("Element"), node.attribute("NodeType")) {
        (Some(value), _) => value.parse::<u8>().ok().and_then(Element::new),
        // ChemDraw omits `Element` on carbon atoms; only a present, invalid value is an error.
        (None, None | Some("Element")) => Element::new(6),
        (None, Some(_)) => Some(Element::UNKNOWN),
    };
    let element = element.ok_or_else(|| error("CDXML atom without a valid element"))?;
    let point = node.attribute("p").or(node.attribute("xyz")).unwrap_or("0 0");
    let mut parts = point.split_whitespace().map(|part| part.parse::<f64>().ok());
    let mut coordinate = || {
        let value = parts.next().flatten();
        value
            .filter(|value| value.is_finite())
            .ok_or_else(|| error("bad CDXML position"))
    };
    let atom = molecule.add_atom(element, [coordinate()?, -coordinate()?, 0.0]);
    let text = node
        .descendants()
        .filter_map(|child| child.text().filter(|_| child.is_text()));
    let label = text.collect::<String>().trim().to_owned();
    if let Some(entry) = molecule.atom_mut(atom) {
        entry.charge = node
            .attribute("Charge")
            .and_then(|value| value.parse().ok())
            .unwrap_or(0);
        // The label of an element is its own symbol and hydrogens; of a group, its name.
        if element == Element::UNKNOWN && !label.is_empty() {
            entry.label = Some(label);
        }
    }
    let mass = node.attribute("Isotope").and_then(|value| value.parse::<u16>().ok());
    molecule.set_isotope(atom, mass.filter(|mass| (1..=999).contains(mass)));
    Ok(atom)
}

/// Scale a drawing in points so that its usual bond has the length of the editor.
fn rescale(molecule: &mut Molecule2D, announced: Option<f64>) {
    let mut lengths = molecule
        .bonds
        .iter()
        .filter_map(|bond| {
            let (a, b) = (molecule.position_2d(bond.a)?, molecule.position_2d(bond.b)?);
            Some((a[0] - b[0]).hypot(a[1] - b[1]))
        })
        .filter(|length| *length > 1e-6)
        .collect::<Vec<_>>();
    lengths.sort_by(f64::total_cmp);
    let length = lengths.get(lengths.len() / 2).copied().or(announced).unwrap_or(POINTS);
    if length.is_finite() && length > 0.0 {
        let scale = BOND / length;
        for atom in &mut molecule.atoms {
            atom.position = atom.position.map(|value| value * scale);
        }
    }
}

fn error(message: &str) -> MolfileError {
    MolfileError {
        message: message.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cdxml_round_trips_atoms_and_bonds() {
        let mut molecule = Molecule2D::new();
        let c = molecule.add_atom(Element::from_symbol("C").expect("C"), [0.0, 0.0, 0.0]);
        let o = molecule.add_atom(Element::from_symbol("O").expect("O"), [1.2, 0.0, 0.0]);
        molecule.add_bond(c, o, BondOrder::Double).expect("bond");
        let text = to_cdxml(&molecule);
        assert!(text.contains("Element=\"6\""));
        let restored = from_cdxml(&text).expect("parse");
        assert_eq!(restored.atoms.len(), 2);
        assert_eq!(restored.bonds.len(), 1);
        assert_eq!(restored.bonds[0].order, BondOrder::Double);
    }
}
