//! The mmCIF reader.

use super::star::{self, is_missing};
use super::{FormatError, error, loose_element};
use crate::scene::{Mol3dScene, Residue3D};

/// Read the `_atom_site` loop of an mmCIF file.
///
/// Atoms carry their name, residue, chain, occupancy, and B factor. Only the first model
/// is read, and only the first alternate location of a residue.
///
/// # Errors
/// When the atom-site headers are missing.
pub fn parse_mmcif(text: &str) -> Result<Mol3dScene, FormatError> {
    let blocks = star::parse(text);
    // Real files open with other loops; use the one that lists atoms.
    let table = blocks
        .iter()
        .flat_map(|block| &block.loops)
        .find(|table| table.tags.first().is_some_and(|tag| tag.starts_with("_atom_site_")))
        .ok_or_else(|| error("no atom_site loop"))?;
    let (Some(x), Some(y), Some(z), Some(element)) = (
        table.column(&["_atom_site_cartn_x"]),
        table.column(&["_atom_site_cartn_y"]),
        table.column(&["_atom_site_cartn_z"]),
        table.column(&["_atom_site_type_symbol"]),
    ) else {
        return Err(error("missing atom_site Cartesian columns"));
    };
    // Authors' names first: they are the ones used in papers, and the ones in PDB files.
    let name = table.column(&["_atom_site_auth_atom_id", "_atom_site_label_atom_id"]);
    let residue = table.column(&["_atom_site_auth_comp_id", "_atom_site_label_comp_id"]);
    let chain = table.column(&["_atom_site_auth_asym_id", "_atom_site_label_asym_id"]);
    let sequence = table.column(&["_atom_site_auth_seq_id", "_atom_site_label_seq_id"]);
    let alternate = table.column(&["_atom_site_label_alt_id"]);
    let model = table.column(&["_atom_site_pdbx_pdb_model_num"]);
    let occupancy = table.column(&["_atom_site_occupancy"]);
    let b_factor = table.column(&["_atom_site_b_iso_or_equiv"]);

    let mut scene = Mol3dScene::default();
    let mut locations = super::pdb::Alternates::default();
    let mut first_model = None;
    for row in table.rows() {
        let text = |column: Option<usize>| {
            column
                .and_then(|column| row.get(column))
                .map(String::as_str)
                .filter(|value| !is_missing(value))
        };
        let model = text(model).unwrap_or_default();
        if *first_model.get_or_insert(model) != model {
            break;
        }
        let residue = Residue3D {
            name: text(residue).unwrap_or_default().to_owned(),
            chain: text(chain).unwrap_or_default().to_owned(),
            number: text(sequence).and_then(|value| value.parse().ok()).unwrap_or(0),
        };
        if !locations.keep(&residue, text(alternate).unwrap_or_default()) {
            continue;
        }
        let coordinate = |column: usize, name: &str| {
            row.get(column)
                .and_then(|value| value.parse::<f64>().ok())
                .filter(|value| value.is_finite())
                .ok_or_else(|| error(name))
        };
        let position = [
            coordinate(x, "bad mmCIF x")?,
            coordinate(y, "bad mmCIF y")?,
            coordinate(z, "bad mmCIF z")?,
        ];
        let element = row
            .get(element)
            .and_then(|symbol| loose_element(symbol))
            .ok_or_else(|| error("unknown mmCIF element"))?;
        scene.push_atom(element, position);
        if let Some(atom) = scene.atoms.last_mut() {
            atom.label = text(name).map(str::to_owned);
            atom.residue = (!residue.name.is_empty()).then_some(residue);
            atom.occupancy = text(occupancy).and_then(|value| value.parse().ok()).unwrap_or(1.0);
            atom.b_factor = text(b_factor).and_then(|value| value.parse().ok()).unwrap_or(0.0);
        }
    }
    if scene.atoms.is_empty() {
        return Err(error("no mmCIF atoms"));
    }
    scene.infer_bonds();
    Ok(scene)
}
