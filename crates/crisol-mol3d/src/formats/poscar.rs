//! The VASP POSCAR/CONTCAR reader.

use crisol_chem_core::Element;

use super::{FormatError, error};
use crate::lattice::Lattice;
use crate::math::Vec3;
use crate::scene::Mol3dScene;

/// Read a VASP POSCAR/CONTCAR.
///
/// A negative scale is the cell volume, and a VASP 4 file, which has no species line,
/// takes the species from its comment.
///
/// # Errors
/// When the lattice, species, or coordinate block is malformed.
pub fn parse_poscar(text: &str) -> Result<Mol3dScene, FormatError> {
    let lines = text.lines().collect::<Vec<_>>();
    if lines.len() < 7 {
        return Err(error("short POSCAR"));
    }
    let mut vectors = [Vec3::ZERO; 3];
    for (vector, line) in vectors.iter_mut().zip(&lines[2..5]) {
        *vector = vector_of(line).ok_or_else(|| error("bad POSCAR lattice"))?;
    }
    let scale = lines[1]
        .split_whitespace()
        .next()
        .and_then(|value| value.parse::<f64>().ok())
        .filter(|scale| scale.is_finite() && *scale != 0.0)
        .ok_or_else(|| error("bad POSCAR scale"))?;
    let scale = if scale < 0.0 {
        let volume = vectors[0].dot(vectors[1].cross(vectors[2])).abs();
        (-scale / volume).cbrt()
    } else {
        scale
    };
    let lattice =
        Lattice::new(vectors.map(|vector| vector * scale)).ok_or_else(|| error("the POSCAR lattice has no volume"))?;

    let counts_of = |line: &str| {
        line.split_whitespace()
            .map(|part| part.parse::<usize>().ok())
            .collect::<Option<Vec<_>>>()
            .filter(|counts| !counts.is_empty())
    };
    let (species, counts, mut cursor) = match counts_of(lines[5]) {
        Some(counts) => (lines[0], counts, 6),
        None => (
            lines[5],
            counts_of(lines[6]).ok_or_else(|| error("bad POSCAR atom counts"))?,
            7,
        ),
    };
    let species = species.split_whitespace().map(species_element).collect::<Vec<_>>();

    let mode = |line: &&str| line.trim().chars().next().map(|first| first.to_ascii_lowercase());
    // VASP allows a "Selective dynamics" line before the coordinate mode.
    if lines.get(cursor).and_then(mode) == Some('s') {
        cursor += 1;
    }
    // VASP reads C, c, K, and k as Cartesian, and anything else as direct.
    let cartesian = matches!(lines.get(cursor).and_then(mode), Some('c' | 'k'));
    cursor += 1;

    let mut scene = Mol3dScene::default().with_cell(lattice.cell);
    for (index, count) in counts.iter().enumerate() {
        let element = species
            .get(index)
            .copied()
            .flatten()
            .ok_or_else(|| error("unknown POSCAR species"))?;
        for _ in 0..*count {
            let line = lines.get(cursor).ok_or_else(|| error("truncated POSCAR"))?;
            let position = vector_of(line).ok_or_else(|| error("bad POSCAR coordinate"))?;
            let position = if cartesian {
                lattice.place(position * scale)
            } else {
                lattice.place_fractional(position)
            };
            scene.push_atom(element, [position.x, position.y, position.z]);
            cursor += 1;
        }
    }
    if scene.atoms.is_empty() {
        return Err(error("no POSCAR atoms"));
    }
    scene.infer_bonds();
    Ok(scene)
}

/// The element of a species name, which may carry a potential, as in `Fe_pv` or `O/abc`.
fn species_element(name: &str) -> Option<Element> {
    Element::from_symbol(name.split(['_', '/']).next().unwrap_or(name))
}

fn vector_of(line: &str) -> Option<Vec3> {
    let mut fields = line.split_whitespace().map(|field| field.parse::<f64>().ok());
    let vector = Vec3::new(fields.next()??, fields.next()??, fields.next()??);
    vector.is_finite().then_some(vector)
}
