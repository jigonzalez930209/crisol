//! The Gaussian cube reader.

use crisol_chem_core::Element;

use super::VolumeGrid;
use crate::math::Vec3;
use crate::scene::Mol3dScene;

/// Read a Gaussian `.cube` volume and its molecule.
///
/// Cube coordinates are in Bohr and are converted to Angstrom. A file with several
/// orbitals gives its first one.
///
/// # Errors
/// When the header or the value block is truncated, or the grid is not aligned with x, y,
/// and z.
pub fn parse_cube(text: &str) -> Result<(VolumeGrid, Mol3dScene), String> {
    let lines = text.lines().collect::<Vec<_>>();
    if lines.len() < 6 {
        return Err("short cube file".to_owned());
    }
    let header = lines[2].split_whitespace().collect::<Vec<_>>();
    let atom_count = header
        .first()
        .and_then(|value| value.parse::<i32>().ok())
        .ok_or_else(|| "bad cube atom count".to_owned())?;
    let origin = Vec3::new(
        header
            .get(1)
            .and_then(|value| value.parse::<f64>().ok())
            .ok_or_else(|| "bad cube origin".to_owned())?,
        header
            .get(2)
            .and_then(|value| value.parse::<f64>().ok())
            .ok_or_else(|| "bad cube origin".to_owned())?,
        header
            .get(3)
            .and_then(|value| value.parse::<f64>().ok())
            .ok_or_else(|| "bad cube origin".to_owned())?,
    );
    let bohr = 0.529_177_210_92;
    let mut step = [0.0; 3];
    let mut dimensions = [0usize; 3];
    for axis in 0..3 {
        let fields = lines[3 + axis].split_whitespace().collect::<Vec<_>>();
        dimensions[axis] = fields
            .first()
            .and_then(|value| value.parse::<usize>().ok())
            .ok_or_else(|| "bad cube dimension".to_owned())?;
        step[axis] = fields
            .get(1 + axis)
            .and_then(|value| value.parse::<f64>().ok())
            .ok_or_else(|| "bad cube step".to_owned())?
            * bohr;
        // The grid is axis-aligned: a skewed one would be drawn in the wrong place.
        let skewed = (0..3)
            .filter(|other| *other != axis)
            .any(|other| fields.get(1 + other).and_then(|value| value.parse::<f64>().ok()) != Some(0.0));
        if skewed {
            return Err("only cube grids along x, y, and z are supported".to_owned());
        }
    }
    let mut scene = Mol3dScene::default();
    // A negative count flags orbital data with an extra header line; the atom block is the
    // absolute value either way.
    let orbital_data = atom_count < 0;
    let atom_count = atom_count.unsigned_abs() as usize;
    for index in 0..atom_count {
        let line = lines.get(6 + index).ok_or_else(|| "truncated cube atoms".to_owned())?;
        let fields = line.split_whitespace().collect::<Vec<_>>();
        let atomic_number = fields.first().and_then(|value| value.parse::<u8>().ok()).unwrap_or(0);
        let element = Element::new(atomic_number).unwrap_or(Element::UNKNOWN);
        let coordinate = |index: usize| {
            fields
                .get(2 + index)
                .and_then(|value| value.parse::<f64>().ok())
                .unwrap_or(0.0)
                * bohr
        };
        scene.push_atom(element, [coordinate(0), coordinate(1), coordinate(2)]);
    }
    // The header is untrusted: `100000 x 100000 x 100000` would wrap or reserve exabytes.
    // Every value needs at least two bytes of text, so the file bounds the grid.
    let samples = dimensions
        .iter()
        .try_fold(1usize, |total, dimension| total.checked_mul(*dimension))
        .filter(|samples| *samples <= text.len() / 2)
        .ok_or_else(|| "the cube grid is larger than the file".to_owned())?;
    if samples == 0 {
        return Err("the cube grid is empty".to_owned());
    }
    let mut grid = VolumeGrid::new(
        Vec3::new(origin.x * bohr, origin.y * bohr, origin.z * bohr),
        Vec3::new(step[0], step[1], step[2]),
        dimensions,
    );
    let mut values = lines
        .iter()
        .skip(6 + atom_count)
        .flat_map(|line| line.split_whitespace())
        .filter_map(|value| value.parse::<f64>().ok());
    // Orbital data opens with the number of orbitals and their indices, and stores one
    // value per orbital at each point. The first orbital is the one read.
    let orbitals = if orbital_data {
        let count = values.next().unwrap_or(1.0).max(1.0) as usize;
        values.by_ref().take(count).for_each(drop);
        count
    } else {
        1
    };
    // `z` runs fastest in the file, `x` in the grid.
    let mut values = values.step_by(orbitals);
    for x in 0..dimensions[0] {
        for y in 0..dimensions[1] {
            for z in 0..dimensions[2] {
                let value = values.next().ok_or_else(|| "truncated cube values".to_owned())?;
                grid.set(x, y, z, value);
            }
        }
    }
    scene.infer_bonds();
    Ok((grid, scene))
}
