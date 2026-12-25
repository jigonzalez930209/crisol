//! Molecular file readers for the 3D viewer.

use crisol_chem_core::{BondId, BondOrder, Element};

use crate::scene::{Bond3D, Mol3dScene};

mod mmcif;
mod pdb;
mod poscar;
pub(crate) mod star;

pub use mmcif::parse_mmcif;
pub use pdb::parse_pdb;
pub use poscar::parse_poscar;

/// Why a molecular file could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormatError {
    /// Human-readable reason.
    pub message: String,
}

impl std::fmt::Display for FormatError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for FormatError {}

/// Read one or more XYZ frames.
///
/// # Errors
/// When a frame is truncated or an element is unknown.
pub fn parse_xyz(text: &str) -> Result<Vec<Mol3dScene>, FormatError> {
    Ok(xyz_frames(text)?.into_iter().map(|(scene, _)| scene).collect())
}

/// Every XYZ frame with its comment line.
pub(crate) fn xyz_frames(text: &str) -> Result<Vec<(Mol3dScene, &str)>, FormatError> {
    let lines = text.lines().collect::<Vec<_>>();
    let mut frames = Vec::new();
    let mut index = 0;
    while index < lines.len() {
        if lines[index].trim().is_empty() {
            index += 1;
            continue;
        }
        let count = lines[index]
            .trim()
            .parse::<usize>()
            .map_err(|_| error("invalid XYZ atom count"))?;
        let comment = lines.get(index + 1).copied().unwrap_or_default();
        index += 2;
        let mut scene = Mol3dScene::default();
        for _ in 0..count {
            let line = lines.get(index).ok_or_else(|| error("truncated XYZ frame"))?;
            let mut fields = line.split_whitespace();
            let symbol = fields.next().ok_or_else(|| error("missing XYZ element"))?;
            let element = loose_element(symbol).ok_or_else(|| error("unknown XYZ element"))?;
            let x = number(fields.next())?;
            let y = number(fields.next())?;
            let z = number(fields.next())?;
            scene.push_atom(element, [x, y, z]);
            index += 1;
        }
        scene.infer_bonds();
        frames.push((scene, comment));
    }
    if frames.is_empty() {
        return Err(error("empty XYZ file"));
    }
    Ok(frames)
}

/// The element named by a symbol, an atomic number, or a label such as `Cl1` or `Fe3+`.
pub(crate) fn loose_element(text: &str) -> Option<Element> {
    if let Ok(number) = text.parse::<u8>() {
        return Element::new(number);
    }
    let end = text
        .find(|character: char| !character.is_ascii_alphabetic())
        .unwrap_or(text.len());
    let letters = &text[..end];
    // Deuterium and tritium are hydrogen to every view.
    if letters.eq_ignore_ascii_case("D") || letters.eq_ignore_ascii_case("T") {
        return Element::from_symbol("H");
    }
    Element::from_symbol(letters)
        .or_else(|| letters.get(..2).and_then(Element::from_symbol))
        .or_else(|| letters.get(..1).and_then(Element::from_symbol))
}

/// A fixed-width column, or `None` when it is out of range or splits a character.
fn column(line: &str, from: usize, to: usize) -> Option<&str> {
    line.get(from..to).map(str::trim)
}

/// Read a V2000 molfile or the first SDF record.
///
/// # Errors
/// When the counts or atom lines are malformed.
pub fn parse_mol(text: &str) -> Result<Mol3dScene, FormatError> {
    let lines = text.lines().collect::<Vec<_>>();
    let counts = lines
        .iter()
        .position(|line| line.contains("V2000"))
        .ok_or_else(|| error("missing V2000 counts"))?;
    let count_line = lines[counts];
    let atom_count = count_line
        .get(0..3)
        .and_then(|part| part.trim().parse::<usize>().ok())
        .ok_or_else(|| error("bad mol atom count"))?;
    let bond_count = count_line
        .get(3..6)
        .and_then(|part| part.trim().parse::<usize>().ok())
        .ok_or_else(|| error("bad mol bond count"))?;
    let mut scene = Mol3dScene::default();
    let mut ids = Vec::new();
    // `str::get`, not `[a..b]`: a multi-byte character inside a column would panic.
    for line in lines.iter().skip(counts + 1).take(atom_count) {
        let coordinate = |from: usize, to: usize, name: &str| {
            column(line, from, to)
                .and_then(|part| part.parse::<f64>().ok())
                .filter(|value| value.is_finite())
                .ok_or_else(|| error(name))
        };
        let x = coordinate(0, 10, "bad mol x")?;
        let y = coordinate(10, 20, "bad mol y")?;
        let z = coordinate(20, 30, "bad mol z")?;
        let symbol = column(line, 31, 34).ok_or_else(|| error("short mol atom line"))?;
        let element = Element::from_symbol(symbol).ok_or_else(|| error("unknown mol element"))?;
        ids.push(scene.push_atom(element, [x, y, z]));
    }
    if ids.len() < atom_count {
        return Err(error("truncated mol atom block"));
    }
    for line in lines.iter().skip(counts + 1 + atom_count).take(bond_count) {
        let atom = |from: usize, to: usize| {
            column(line, from, to)
                .and_then(|part| part.parse::<usize>().ok())
                .and_then(|number| number.checked_sub(1))
                .and_then(|index| ids.get(index))
        };
        let order = match column(line, 6, 9).and_then(|part| part.parse::<u8>().ok()).unwrap_or(1) {
            2 => BondOrder::Double,
            3 => BondOrder::Triple,
            4 => BondOrder::Aromatic,
            _ => BondOrder::Single,
        };
        // A bad or zero atom number skips the bond; it used to bond atom 1.
        if let (Some(a), Some(b)) = (atom(0, 3), atom(3, 6)) {
            scene.bonds.push(Bond3D {
                id: BondId::new(scene.bonds.len() as u32 + 1, 1),
                a: *a,
                b: *b,
                order,
            });
        }
    }
    Ok(scene)
}

fn number(field: Option<&str>) -> Result<f64, FormatError> {
    field
        .ok_or_else(|| error("missing coordinate"))?
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite())
        .ok_or_else(|| error("bad coordinate"))
}

pub(crate) fn error(message: &str) -> FormatError {
    FormatError {
        message: message.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xyz_water_parses_and_infers_bonds() {
        let text = "3\nwater\nO 0 0 0\nH 0.96 0 0\nH -0.24 0.93 0\n";
        let frames = parse_xyz(text).expect("xyz");
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].atoms.len(), 3);
        assert!(!frames[0].bonds.is_empty());
    }

    #[test]
    fn pdb_uses_element_and_conect() {
        let text = "ATOM      1  O   HOH A   1       0.000   0.000   0.000  1.00  0.00           O\nATOM      2  H   HOH A   1       0.960   0.000   0.000  1.00  0.00           H\nCONECT    1    2\n";
        let scene = parse_pdb(text).expect("pdb");
        assert_eq!(scene.atoms.len(), 2);
        assert_eq!(scene.bonds.len(), 1);
    }

    #[test]
    fn mmcif_atom_site_parses() {
        let text = "loop_\n_atom_site.Cartn_x\n_atom_site.Cartn_y\n_atom_site.Cartn_z\n_atom_site.type_symbol\n0 0 0 O\n1 0 0 H\n#\n";
        let scene = parse_mmcif(text).expect("mmcif");
        assert_eq!(scene.atoms.len(), 2);
    }

    #[test]
    fn poscar_parses_direct_coordinates() {
        let text = "Si\n1.0\n5 0 0\n0 5 0\n0 0 5\nSi\n2\nDirect\n0 0 0\n0.5 0.5 0.5\n";
        let scene = parse_poscar(text).expect("poscar");
        assert_eq!(scene.atoms.len(), 2);
        assert!(scene.cell.is_some());
    }

    #[test]
    fn molfile_parses() {
        let text = "water\n  test\n\n  3  2  0  0  0  0  0  0  0  0999 V2000\n    0.0000    0.0000    0.0000 O   0  0\n    0.9600    0.0000    0.0000 H   0  0\n   -0.2400    0.9300    0.0000 H   0  0\n  1  2  1  0\n  1  3  1  0\nM  END\n";
        let scene = parse_mol(text).expect("mol");
        assert_eq!(scene.atoms.len(), 3);
        assert_eq!(scene.bonds.len(), 2);
    }

    #[test]
    fn a_conect_record_does_not_stop_bond_inference() {
        let atom = |serial: u32, x: f64| {
            format!(
                "HETATM{serial:>5}  C   LIG A   1    {x:>8.3}{:>8.3}{:>8.3}{:>6.2}{:>6.2}           C\n",
                0.0, 0.0, 1.0, 0.0
            )
        };
        let text = [
            atom(1, 0.0),
            atom(2, 1.5),
            atom(3, 20.0),
            atom(4, 21.5),
            "CONECT    4    3\n".to_owned(),
        ]
        .concat();
        assert_eq!(parse_pdb(&text).expect("pdb").bonds.len(), 2);
    }

    #[test]
    fn poscar_reads_cartesian_and_selective_dynamics() {
        let head = "c\n1.0\n10 0 0\n0 10 0\n0 0 10\nSi\n2\n";
        for body in [
            "Cartesian\n0 0 0\n5 5 5\n",
            "Direct\n0 0 0\n0.5 0.5 0.5\n",
            "Selective dynamics\nDirect\n0 0 0 T T T\n0.5 0.5 0.5 T T T\n",
            "Selective dynamics\nCartesian\n0 0 0 T T T\n5 5 5 F F F\n",
        ] {
            let scene = parse_poscar(&format!("{head}{body}")).unwrap_or_else(|error| panic!("{body}: {error}"));
            assert_eq!(scene.atoms.len(), 2, "{body}");
            assert!((scene.atoms[1].position.x - 5.0).abs() < 1.0e-9, "{body}");
        }
    }
}
