//! Crystallographic CIF reading with space-group expansion.

use crisol_chem_core::{Element, UnitCell};

use crate::crystal::CellAxes;
use crate::formats::star::{self, Block, Table, is_missing};
use crate::formats::{FormatError, error, loose_element};
use crate::math::Vec3;
use crate::scene::Mol3dScene;

/// Most symmetry operators expanded for one structure.
const MAX_SYMMETRY_OPERATIONS: usize = 192;
/// Most atom-site rows read from one file.
const MAX_CIF_ROWS: usize = 100_000;
/// Most atoms one expanded structure may contain.
const MAX_CIF_ATOMS: usize = 200_000;
/// Images of one atom closer than this, in Angstrom, are the same atom.
const SAME_SITE: f64 = 0.05;

/// Read a CIF, expanding the asymmetric unit through its symmetry operations.
///
/// Supports the `_atom_site` loop with fractional or Cartesian coordinates and
/// `_symmetry_equiv_pos_as_xyz` / `_space_group_symop_operation_xyz` operators, numbered
/// or not. A file that only names its space group is shown as its asymmetric unit.
///
/// # Errors
/// When the cell or the atom-site loop is missing or malformed.
pub fn parse_cif(text: &str) -> Result<Mol3dScene, FormatError> {
    let blocks = star::parse(text);
    let block = blocks
        .iter()
        .find(|block| atom_table(block).is_some())
        .ok_or_else(|| error("no CIF atom_site loop"))?;
    let cell = read_cell(block)?;
    let mut operations = read_operations(block, text);
    operations.truncate(MAX_SYMMETRY_OPERATIONS);
    if operations.is_empty() {
        operations.push(SymmetryOperation {
            coefficients: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            translation: [0.0; 3],
        });
    }
    let rows = atom_rows(block, cell)?;
    if rows.len() > MAX_CIF_ROWS {
        return Err(error("the CIF has too many atom rows"));
    }
    if rows.len().saturating_mul(operations.len()) > MAX_CIF_ATOMS {
        return Err(error("the CIF expands to too many atoms"));
    }
    let mut scene = Mol3dScene::default().with_cell(cell);
    // The same site listed twice; quantized, so that finding it does not scan the scene.
    let mut seen = std::collections::HashSet::new();
    for row in rows {
        let mut images = Vec::<[f64; 3]>::new();
        for operation in &operations {
            let fractional = operation.apply(row.position).map(wrap);
            // An atom on a symmetry element is its own image, up to the digits of the file.
            if !fractional.iter().all(|value| value.is_finite())
                || images
                    .iter()
                    .any(|image| periodic_distance(cell, *image, fractional) < SAME_SITE)
            {
                continue;
            }
            images.push(fractional);
            let cartesian = cell.fractional_to_cartesian(fractional);
            let [x, y, z] = cartesian.map(|value| (value * 1000.0).round() as i64);
            if !seen.insert((x, y, z, row.element.atomic_number())) {
                continue;
            }
            scene.push_atom(row.element, cartesian);
            if let Some(atom) = scene.atoms.last_mut() {
                atom.label = Some(row.label.clone()).filter(|label| !label.is_empty());
                atom.occupancy = row.occupancy;
            }
        }
    }
    if scene.atoms.is_empty() {
        return Err(error("no CIF atoms"));
    }
    scene.infer_bonds();
    Ok(scene)
}

/// A parsed symmetry operation `x' = a x + b y + c z + d`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SymmetryOperation {
    /// Linear coefficients for x, y, and z.
    pub coefficients: [[f64; 3]; 3],
    /// Translation for each output axis.
    pub translation: [f64; 3],
}

impl SymmetryOperation {
    /// Apply the operation to fractional coordinates.
    pub fn apply(&self, point: [f64; 3]) -> [f64; 3] {
        [0, 1, 2].map(|axis| {
            self.coefficients[axis][0] * point[0]
                + self.coefficients[axis][1] * point[1]
                + self.coefficients[axis][2] * point[2]
                + self.translation[axis]
        })
    }
}

/// Parse `x,y,z`-style symmetry expressions.
///
/// # Errors
/// When an expression has the wrong number of components or an unknown token.
pub fn parse_operation(expression: &str) -> Result<SymmetryOperation, FormatError> {
    let parts = expression.split(',').collect::<Vec<_>>();
    if parts.len() != 3 {
        return Err(error("symmetry operation needs three components"));
    }
    let mut operation = SymmetryOperation {
        coefficients: [[0.0; 3]; 3],
        translation: [0.0; 3],
    };
    for (axis, part) in parts.iter().enumerate() {
        parse_component(
            part,
            &mut operation.coefficients[axis],
            &mut operation.translation[axis],
        )?;
    }
    Ok(operation)
}

fn parse_component(text: &str, coefficients: &mut [f64; 3], translation: &mut f64) -> Result<(), FormatError> {
    let normalized = text.trim().replace(' ', "").replace('-', "+-");
    for term in normalized.split('+') {
        if term.is_empty() {
            continue;
        }
        let sign = if let Some(rest) = term.strip_prefix('-') {
            if rest.is_empty() {
                continue;
            }
            -1.0
        } else {
            1.0
        };
        let body = term.trim_start_matches('-');
        let variable = body
            .chars()
            .rev()
            .find(|character| matches!(character.to_ascii_lowercase(), 'x' | 'y' | 'z'));
        match variable {
            Some(character) => {
                let axis = match character.to_ascii_lowercase() {
                    'x' => 0,
                    'y' => 1,
                    _ => 2,
                };
                let factor = body.trim_end_matches(|value: char| value.is_ascii_alphabetic());
                let factor = if factor.is_empty() { 1.0 } else { parse_number(factor)? };
                coefficients[axis] += sign * factor;
            }
            None => *translation += sign * parse_number(body)?,
        }
    }
    Ok(())
}

fn parse_number(text: &str) -> Result<f64, FormatError> {
    if let Some((numerator, denominator)) = text.split_once('/') {
        let numerator = numerator.parse::<f64>().map_err(|_| error("bad fraction"))?;
        let denominator = denominator.parse::<f64>().map_err(|_| error("bad fraction"))?;
        if denominator == 0.0 || !numerator.is_finite() || !denominator.is_finite() {
            return Err(error("bad fraction"));
        }
        Ok(numerator / denominator)
    } else {
        text.parse::<f64>().map_err(|_| error("bad symmetry number"))
    }
}

fn read_cell(block: &Block) -> Result<UnitCell, FormatError> {
    let value = |tag: &str| {
        block
            .value(tag)
            .and_then(|value| strip_uncertainty(value).parse::<f64>().ok())
    };
    let a = value("_cell_length_a").ok_or_else(|| error("missing CIF cell length a"))?;
    let b = value("_cell_length_b").ok_or_else(|| error("missing CIF cell length b"))?;
    let c = value("_cell_length_c").ok_or_else(|| error("missing CIF cell length c"))?;
    let alpha = value("_cell_angle_alpha").unwrap_or(90.0);
    let beta = value("_cell_angle_beta").unwrap_or(90.0);
    let gamma = value("_cell_angle_gamma").unwrap_or(90.0);
    UnitCell::new(a, b, c, alpha, beta, gamma).map_err(|error| FormatError {
        message: format!("invalid CIF cell: {error}"),
    })
}

fn strip_uncertainty(value: &str) -> &str {
    value.split('(').next().unwrap_or(value)
}

/// The tags that list symmetry operations, in the old and new dictionaries.
const OPERATION_TAGS: [&str; 2] = ["_space_group_symop_operation_xyz", "_symmetry_equiv_pos_as_xyz"];

fn read_operations(block: &Block, text: &str) -> Vec<SymmetryOperation> {
    let mut operations = Vec::new();
    let mut add = |expression: &str| {
        let Ok(operation) = parse_operation(expression) else {
            return false;
        };
        if !operations.contains(&operation) {
            operations.push(operation);
        }
        true
    };
    let single = block
        .items
        .iter()
        .filter(|(tag, _)| OPERATION_TAGS.contains(&tag.as_str()))
        .map(|(_, value)| value);
    let looped = block
        .loops
        .iter()
        .filter_map(|table| Some((table, table.column(&OPERATION_TAGS)?)))
        .flat_map(|(table, column)| table.rows().map(move |row| &row[column]));
    let mut complete = true;
    for expression in single.chain(looped) {
        complete &= add(expression);
    }
    if !complete {
        // Unquoted expressions with blanks, as in `x, y, z`, break the columns of the
        // loop. Each one still has a line of its own.
        for line in text.lines() {
            let line = line.trim().trim_matches(['\'', '"']);
            if line.contains(',')
                && line
                    .chars()
                    .all(|character| "xyzXYZ+-*/,0123456789. ".contains(character))
            {
                add(line);
            }
        }
    }
    operations
}

struct AtomRow {
    label: String,
    element: Element,
    position: [f64; 3],
    occupancy: f64,
}

/// The loop that lists atoms with all three coordinates, and its columns.
fn atom_table(block: &Block) -> Option<(&Table, [usize; 3], bool)> {
    block.loops.iter().find_map(|table| {
        // All three axes of one coordinate system, not just the first.
        let axes = |x, y, z| Some([table.column(&[x])?, table.column(&[y])?, table.column(&[z])?]);
        let fractional = axes("_atom_site_fract_x", "_atom_site_fract_y", "_atom_site_fract_z");
        let cartesian = || axes("_atom_site_cartn_x", "_atom_site_cartn_y", "_atom_site_cartn_z");
        fractional
            .map(|columns| (table, columns, true))
            .or_else(|| cartesian().map(|columns| (table, columns, false)))
    })
}

fn atom_rows(block: &Block, cell: UnitCell) -> Result<Vec<AtomRow>, FormatError> {
    let (table, columns, fractional) = atom_table(block).ok_or_else(|| error("no CIF atom_site loop"))?;
    let label_column = table.column(&["_atom_site_label", "_atom_site_label_atom_id"]);
    let element_column = table.column(&["_atom_site_type_symbol"]);
    let occupancy_column = table.column(&["_atom_site_occupancy"]);
    let reciprocal = CellAxes::new(cell).reciprocal;
    let mut rows = Vec::new();
    for row in table.rows() {
        // Sites whose position was never determined are listed with `?` or `.`.
        if columns.iter().any(|column| is_missing(&row[*column])) {
            continue;
        }
        let text = |column: Option<usize>| {
            column
                .map(|column| row[column].as_str())
                .filter(|value| !is_missing(value))
        };
        let label = text(label_column).or(text(element_column)).unwrap_or_default();
        let element = text(element_column)
            .and_then(loose_element)
            .or_else(|| loose_element(label))
            .ok_or_else(|| error("unknown CIF element"))?;
        let mut position = [0.0; 3];
        for (value, column) in position.iter_mut().zip(columns) {
            // Coordinates carry a standard uncertainty, as in `0.1234(5)`.
            *value = strip_uncertainty(&row[column])
                .parse::<f64>()
                .ok()
                .filter(|value| value.is_finite())
                .ok_or_else(|| error("bad CIF coordinate"))?;
        }
        if !fractional {
            let [x, y, z] = position;
            position = reciprocal.map(|vector| vector.dot(Vec3::new(x, y, z)));
        }
        rows.push(AtomRow {
            label: label.to_owned(),
            element,
            position,
            occupancy: text(occupancy_column)
                .and_then(|value| strip_uncertainty(value).parse().ok())
                .unwrap_or(1.0),
        });
    }
    if rows.is_empty() {
        return Err(error("no CIF atoms"));
    }
    Ok(rows)
}

/// A fractional coordinate moved into the cell. One within rounding of the far face
/// belongs on the near one, where its images are.
fn wrap(value: f64) -> f64 {
    const ROUNDING: f64 = 1.0e-3;
    let wrapped = value.rem_euclid(1.0);
    if wrapped > 1.0 - ROUNDING {
        wrapped - 1.0
    } else {
        wrapped
    }
}

/// The distance between two fractional positions, through the nearest cell face.
fn periodic_distance(cell: UnitCell, a: [f64; 3], b: [f64; 3]) -> f64 {
    let delta = [0, 1, 2].map(|axis| {
        let delta = a[axis] - b[axis];
        delta - delta.round()
    });
    let [x, y, z] = cell.fractional_to_cartesian(delta);
    Vec3::new(x, y, z).length()
}

#[cfg(test)]
mod tests {
    use super::*;

    const CIF: &str = "_cell_length_a 10.0\n_cell_length_b 10.0\n_cell_length_c 10.0\n_cell_angle_alpha 90\n_cell_angle_beta 90\n_cell_angle_gamma 90\n_symmetry_equiv_pos_as_xyz 'x,y,z'\n_symmetry_equiv_pos_as_xyz '-x,-y,-z'\nloop_\n_atom_site_label\n_atom_site_type_symbol\n_atom_site_fract_x\n_atom_site_fract_y\n_atom_site_fract_z\n_atom_site.occupancy\nNa1 Na 0.0 0.0 0.0 1.0\nCl1 Cl 0.5 0.5 0.5 1.0\n";

    #[test]
    fn cif_expands_symmetry_and_reads_the_cell() {
        let scene = parse_cif(CIF).expect("cif");
        assert_eq!(scene.atoms.len(), 2);
        assert_eq!(scene.cell.expect("cell").a, 10.0);
    }

    #[test]
    fn a_symmetry_loop_with_quoted_expressions_parses() {
        let text = "_cell_length_a 5\n_cell_length_b 5\n_cell_length_c 5\n_cell_angle_alpha 90\n_cell_angle_beta 90\n_cell_angle_gamma 90\nloop_\n_symmetry_equiv_pos_as_xyz\n  'x, y, z'\n  '-x, -y, -z'\nloop_\n_atom_site_label\n_atom_site_type_symbol\n_atom_site_fract_x\n_atom_site_fract_y\n_atom_site_fract_z\nC1 C 0.25 0.25 0.25\n";
        let scene = parse_cif(text).expect("cif loop");
        assert_eq!(scene.atoms.len(), 2);
    }

    #[test]
    fn a_small_file_cannot_expand_to_unbounded_atoms() {
        let mut text = String::from(
            "_cell_length_a 10\n_cell_length_b 10\n_cell_length_c 10\n_cell_angle_alpha 90\n_cell_angle_beta 90\n_cell_angle_gamma 90\nloop_\n_symmetry_equiv_pos_as_xyz\n",
        );
        for index in 0..1000 {
            text.push_str(&format!("  'x+{index}/2000,y,z'\n"));
        }
        text.push_str("loop_\n_atom_site_label\n_atom_site_type_symbol\n_atom_site_fract_x\n_atom_site_fract_y\n_atom_site_fract_z\n");
        for index in 0..1100 {
            text.push_str(&format!("C{index} C 0.1 0.1 0.1\n"));
        }
        assert!(parse_cif(&text).is_err());
    }

    #[test]
    fn symmetry_expressions_parse_fractions() {
        let operation = parse_operation("-x+1/2,y+1/2,-z").expect("operation");
        let point = operation.apply([0.25, 0.25, 0.25]);
        assert_eq!(point, [0.25, 0.75, -0.25]);
    }
}
