//! What the readers must get right in files written by real programs.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use crisol_chem_core::BondOrder;
use crisol_mol3d::{
    Mol3dScene, Vec3, parse_cif, parse_cube, parse_extended_xyz, parse_mmcif, parse_pdb, parse_poscar, parse_xyz,
};

const CELL: &str = "_cell_length_a 4.0\n_cell_length_b 4.0\n_cell_length_c 4.0\n";
const SITES: &str =
    "loop_\n_atom_site_label\n_atom_site_type_symbol\n_atom_site_fract_x\n_atom_site_fract_y\n_atom_site_fract_z\n";

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1.0e-6
}

fn distance(scene: &Mol3dScene, a: usize, b: usize) -> f64 {
    (scene.atoms[a].position - scene.atoms[b].position).length()
}

fn symbols(scene: &Mol3dScene) -> Vec<&'static str> {
    scene.atoms.iter().map(|atom| atom.element.symbol()).collect()
}

/// `x` is the outer loop of a cube file and `z` the inner one.
#[test]
fn a_cube_file_runs_fastest_along_z() {
    let mut text = String::from("t\nt\n 1 0 0 0\n 2 1 0 0\n 3 0 1 0\n 4 0 0 1\n 6 0 0 0 0\n");
    for x in 0..2 {
        for y in 0..3 {
            for z in 0..4 {
                text.push_str(&format!("{} ", 100 * x + 10 * y + z));
            }
            text.push('\n');
        }
    }
    let (grid, _) = parse_cube(&text).expect("cube");
    assert_eq!(grid.dimensions, [2, 3, 4]);
    for (x, y, z) in [(0, 0, 1), (0, 2, 0), (1, 0, 0), (1, 2, 3)] {
        assert_eq!(grid.at(x, y, z), (100 * x + 10 * y + z) as f64, "({x}, {y}, {z})");
    }
}

/// Orbital cubes name their orbitals before the values and store them interleaved.
#[test]
fn an_orbital_cube_reads_its_first_orbital() {
    let text = "t\nt\n -1 0 0 0\n 1 1 0 0\n 1 0 1 0\n 2 0 0 1\n 1 0 0 0 0\n 2 7 8\n 0.25 9.0 0.5 9.0\n";
    let (grid, scene) = parse_cube(text).expect("cube");
    assert_eq!(scene.atoms.len(), 1);
    assert_eq!(grid.values, vec![0.25, 0.5]);
}

#[test]
fn a_skewed_cube_grid_is_refused_instead_of_drawn_straight() {
    let text = "t\nt\n 0 0 0 0\n 1 1 0 0\n 1 0.5 1 0\n 1 0 0 1\n 1.0\n";
    assert!(parse_cube(text).is_err());
}

/// Primitive fcc silicon: the lattice vectors do not lie along x and in the xy plane.
#[test]
fn poscar_atoms_stay_inside_the_cell_that_is_drawn() {
    let text = "Si\n5.43\n0.0 0.5 0.5\n0.5 0.0 0.5\n0.5 0.5 0.0\nSi\n2\nDirect\n0 0 0\n0.25 0.25 0.25\n";
    let scene = parse_poscar(text).expect("poscar");
    let expected = scene.cell.expect("cell").fractional_to_cartesian([0.25; 3]);
    let second = scene.atoms[1].position;
    assert!(close(second.x, expected[0]) && close(second.y, expected[1]) && close(second.z, expected[2]));
    assert!(close(distance(&scene, 0, 1), 5.43 * 3.0_f64.sqrt() / 4.0));
    let cartesian = "Si\n5.43\n0.0 0.5 0.5\n0.5 0.0 0.5\n0.5 0.5 0.0\nSi\n2\nCartesian\n0 0 0\n0.25 0.25 0.25\n";
    let moved = parse_poscar(cartesian).expect("poscar").atoms[1].position;
    assert!((moved - second).length() < 1.0e-6);
}

/// The volume of `(b - a) x (c - a) . (d - a)` changes sign in a mirror image.
#[test]
fn a_left_handed_lattice_does_not_mirror_the_structure() {
    let atoms = "H C N O\n1 1 1 1\nCartesian\n1 1 1\n2 1 1\n1 2 1\n1 1 2\n";
    let hand = |lattice: &str| {
        let scene = parse_poscar(&format!("t\n1.0\n{lattice}{atoms}")).expect("poscar");
        let [a, b, c, d] = [0, 1, 2, 3].map(|index| scene.atoms[index].position);
        (b - a).cross(c - a).dot(d - a)
    };
    assert!(close(hand("9 0 0\n0 9 0\n0 0 9\n"), 1.0));
    assert!(close(hand("0 9 0\n9 0 0\n0 0 9\n"), 1.0));
}

#[test]
fn poscar_headers_follow_vasp() {
    let body = "1\nDirect\n0.5 0 0\n";
    // A negative scale is the volume of the cell.
    let volume = parse_poscar(&format!("t\n-64.0\n1 0 0\n0 1 0\n0 0 1\nSi\n{body}")).expect("volume");
    assert!(close(volume.cell.expect("cell").a, 4.0));
    // VASP 4 files name the species only in the comment.
    let old = parse_poscar("Si O\n1.0\n4 0 0\n0 4 0\n0 0 4\n1 2\nDirect\n0 0 0\n0.5 0 0\n0 0.5 0\n").expect("vasp 4");
    assert_eq!(symbols(&old), ["Si", "O", "O"]);
    let suffix = parse_poscar(&format!("t\n1.0\n4 0 0\n0 4 0\n0 0 4\nFe_pv\n{body}")).expect("suffix");
    assert_eq!(symbols(&suffix), ["Fe"]);
    // A coordinate that is not a number is an error, not an atom at the origin.
    assert!(parse_poscar("t\n1.0\n4 0 0\n0 4 0\n0 0 4\nSi\n1\nDirect\n0.5 oops 0\n").is_err());
}

#[test]
fn extended_xyz_frames_keep_their_own_lattice() {
    let text = "1\nno cell here\nSi 0 0 0\n1\nLattice=\"0 2 2 2 0 2 2 2 0\" Properties=species:S:1:pos:R:3\nSi 1 1 1\n";
    let frames = parse_extended_xyz(text).expect("xyz");
    assert!(frames[0].cell.is_none());
    let cell = frames[1].cell.expect("cell");
    let expected = cell.fractional_to_cartesian([0.25; 3]);
    let atom = frames[1].atoms[0].position;
    assert!((atom - Vec3::new(expected[0], expected[1], expected[2])).length() < 1.0e-6);
}

#[test]
fn xyz_accepts_atomic_numbers_and_numbered_labels() {
    let frame = parse_xyz("3\n\n6 0 0 0\nCl1 3 0 0\nO2 6 0 0\n").expect("xyz").remove(0);
    assert_eq!(symbols(&frame), ["C", "Cl", "O"]);
    assert!(parse_xyz("1\n\nC nan 0 0\n").is_err());
}

fn pdb_atom(serial: &str, name: &str, alternate: char, residue: &str, number: u32, x: f64, element: &str) -> String {
    format!(
        "ATOM  {serial:>5} {name:<4}{alternate}{residue:>3} A{number:>4}    {x:>8.3}{:>8.3}{:>8.3}{:>6.2}{:>6.2}          {element:>2}\n",
        0.0, 0.0, 1.0, 0.0
    )
}

#[test]
fn only_the_first_pdb_model_is_shown() {
    let model = |number: u32, x: f64| {
        format!(
            "MODEL     {number:>4}\n{}ENDMDL\n",
            pdb_atom("1", " CA", ' ', "ALA", 1, x, "C")
        )
    };
    let scene = parse_pdb(&format!("{}{}END\n", model(1, 0.0), model(2, 0.4))).expect("pdb");
    assert_eq!(scene.atoms.len(), 1);
}

#[test]
fn alternate_locations_of_one_atom_are_not_drawn_together() {
    let text = [
        pdb_atom("1", " N", ' ', "SER", 1, 0.0, "N"),
        pdb_atom("2", " CA", 'A', "SER", 1, 1.45, "C"),
        pdb_atom("3", " CA", 'B', "SER", 1, 1.60, "C"),
        pdb_atom("4", " CA", 'B', "GLY", 2, 5.0, "C"),
    ]
    .concat();
    let scene = parse_pdb(&text).expect("pdb");
    assert_eq!(scene.atoms.len(), 3);
    assert_eq!(scene.bonds.len(), 1);
}

#[test]
fn pdb_elements_come_from_the_name_columns_when_the_field_is_blank() {
    let text = [
        pdb_atom("1", " CA", ' ', "ALA", 1, 0.0, ""),
        pdb_atom("2", "CA", ' ', " CA", 2, 10.0, ""),
        pdb_atom("3", "HG11", ' ', "VAL", 3, 20.0, ""),
        pdb_atom("4", "1HB", ' ', "ALA", 4, 30.0, ""),
        pdb_atom("5", "FE", ' ', "HEM", 5, 40.0, ""),
    ]
    .concat();
    assert_eq!(symbols(&parse_pdb(&text).expect("pdb")), ["C", "Ca", "H", "H", "Fe"]);
}

#[test]
fn large_pdb_files_keep_atoms_whose_serial_overflowed() {
    let text = [
        pdb_atom("*****", " C", ' ', "LIG", 1, 0.0, "C"),
        pdb_atom("A0000", " O", ' ', "LIG", 1, 1.4, "O"),
    ]
    .concat();
    assert_eq!(parse_pdb(&text).expect("pdb").atoms.len(), 2);
}

#[test]
fn conect_records_use_columns_and_repeat_multiple_bonds() {
    let atoms = [
        pdb_atom("10001", " C", ' ', "LIG", 1, 0.0, "C"),
        pdb_atom("10002", " O", ' ', "LIG", 1, 1.2, "O"),
    ]
    .concat();
    let text = format!("{atoms}CONECT100011000210002\nCONECT100021000110001\n");
    let scene = parse_pdb(&text).expect("pdb");
    assert_eq!(scene.bonds.len(), 1);
    assert_eq!(scene.bonds[0].order, BondOrder::Double);
}

const MMCIF: &str = "data_x\nloop_\n_atom_site.group_PDB\n_atom_site.id\n_atom_site.type_symbol\n_atom_site.label_atom_id\n_atom_site.label_alt_id\n_atom_site.label_comp_id\n_atom_site.label_asym_id\n_atom_site.label_seq_id\n_atom_site.Cartn_x\n_atom_site.Cartn_y\n_atom_site.Cartn_z\n_atom_site.occupancy\n_atom_site.B_iso_or_equiv\n_atom_site.pdbx_PDB_model_num\n";

#[test]
fn mmcif_atoms_know_their_residue_so_ribbons_work() {
    let mut text = MMCIF.to_owned();
    for index in 0..6 {
        let angle = f64::from(index) * 1.75;
        text.push_str(&format!(
            "ATOM {} C CA . ALA B {} {:.3} {:.3} {:.3} 0.5 17.5 1\n",
            index + 1,
            index + 1,
            2.3 * angle.cos(),
            2.3 * angle.sin(),
            f64::from(index) * 1.5
        ));
    }
    text.push_str("ATOM 7 C CA B ALA B 6 9 9 9 0.5 17.5 1\nHETATM 8 O \"O5'\" . LIG C . 9 9 9 1 1 1\nATOM 9 C CA . ALA B 1 0 0 0 1 1 2\n#\n");
    let scene = parse_mmcif(&text).expect("mmcif");
    let residue = scene.atoms[2].residue.as_ref().expect("residue");
    assert_eq!(
        (residue.name.as_str(), residue.chain.as_str(), residue.number),
        ("ALA", "B", 3)
    );
    assert!(close(scene.atoms[2].b_factor, 17.5) && close(scene.atoms[2].occupancy, 0.5));
    assert_eq!(scene.atoms[7].label.as_deref(), Some("O5'"));
    assert_eq!(scene.atoms.len(), 8, "the second model must be left out");
    assert_eq!(crisol_mol3d::ribbon_meshes(&scene).len(), 1);
}

#[test]
fn numbered_symmetry_operations_are_applied() {
    for rows in [
        "1 'x, y, z'\n2 '-x, -y, -z'\n",
        "1 x,y,z\n2 -x,-y,-z\n",
        "1 \"x,y,z\"\n2 \"-x,-y,-z\"\n",
    ] {
        let text = format!(
            "data_a\n{CELL}loop_\n_space_group_symop_id\n_space_group_symop_operation_xyz\n{rows}{SITES}C1 C 0.1 0.2 0.3\n"
        );
        let scene = parse_cif(&text).expect("cif");
        assert_eq!(scene.atoms.len(), 2, "{rows}");
        let image = scene.atoms[1].position;
        assert!(
            close(image.x, 3.6) && close(image.y, 3.2) && close(image.z, 2.8),
            "{rows}: {image:?}"
        );
    }
}

#[test]
fn a_special_position_with_rounded_coordinates_is_one_atom() {
    // One third written with four digits: its images land 0.0001 apart, and one of them
    // falls on the far side of the cell.
    let text = format!(
        "{CELL}loop_\n_symmetry_equiv_pos_as_xyz\n'x,y,z'\n'-y,x-y,z'\n'-x+y,-x,z'\n'-x,-y,-z'\n{SITES}C1 C 0.3333 0.6667 0\nO1 O 0.00001 0 0\n"
    );
    let scene = parse_cif(&text).expect("cif");
    assert_eq!(symbols(&scene), ["C", "C", "O"]);
}

#[test]
fn cif_sites_accept_oxidation_states_quotes_and_missing_values() {
    let text = format!(
        "{CELL}loop_\n_atom_site_label\n_atom_site_type_symbol\n_atom_site_occupancy\n_atom_site_fract_x\n_atom_site_fract_y\n_atom_site_fract_z\nM1 Fe3+ 0.5 0 0 0 # iron\n\n'O 1' O2- 1 0.5 0 0\nH1 D 1 0.5 0.5 0\nC9 C 1 ? ? ?\n"
    );
    let scene = parse_cif(&text).expect("cif");
    assert_eq!(symbols(&scene), ["Fe", "O", "H"]);
    assert!(close(scene.atoms[0].occupancy, 0.5));
    assert_eq!(scene.atoms[1].label.as_deref(), Some("O 1"));
}

#[test]
fn atoms_on_the_same_site_are_not_bonded_to_each_other() {
    let text = format!("{CELL}{SITES}Fe1 Fe 0 0 0\nMn1 Mn 0 0 0\n");
    assert!(parse_cif(&text).expect("cif").bonds.is_empty());
}
