//! What a cleaned drawing must keep, and how it must look.
#![allow(missing_docs, clippy::unwrap_used)]

use crisol_chem_core::to_smiles;
use crisol_chem2d::{
    ChemDocument, ChemSelection, Command, DocumentId, Molecule2D, optimize_layout, parse_smiles, stereo_descriptors,
};

fn read(smiles: &str) -> Molecule2D {
    parse_smiles(smiles).unwrap().to_molecule()
}

fn at(molecule: &Molecule2D, index: usize) -> [f64; 2] {
    let atom = &molecule.atoms[index];
    [atom.position[0], atom.position[1]]
}

fn distance(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn angle(molecule: &Molecule2D, a: usize, center: usize, b: usize) -> f64 {
    let [a, center, b] = [a, center, b].map(|index| at(molecule, index));
    let [u, v] = [a, b].map(|end| [end[0] - center[0], end[1] - center[1]]);
    ((u[0] * v[0] + u[1] * v[1]) / (u[0].hypot(u[1]) * v[0].hypot(v[1])))
        .clamp(-1.0, 1.0)
        .acos()
        .to_degrees()
}

/// Bonds of the usual length, no atom on another, and at most `crossings` crossed bonds.
fn check(smiles: &str, molecule: &Molecule2D, crossings: usize) {
    let index = |id| molecule.atoms.iter().position(|atom| atom.id == id).unwrap();
    let bonds = molecule
        .bonds
        .iter()
        .map(|bond| (index(bond.a), index(bond.b)))
        .collect::<Vec<_>>();
    for (a, b) in &bonds {
        let length = distance(at(molecule, *a), at(molecule, *b));
        assert!((1.05..1.75).contains(&length), "{smiles}: bond {a}-{b} is {length:.2}");
    }
    for a in 0..molecule.atoms.len() {
        for b in a + 1..molecule.atoms.len() {
            let apart = distance(at(molecule, a), at(molecule, b));
            assert!(apart > 0.6, "{smiles}: atoms {a} and {b} are {apart:.2} apart");
        }
    }
    let turn = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    let mut crossed = 0;
    for (index, (a, b)) in bonds.iter().enumerate() {
        for (c, d) in &bonds[index + 1..] {
            if [a, b].iter().any(|end| [c, d].contains(end)) {
                continue;
            }
            let [a, b, c, d] = [*a, *b, *c, *d].map(|index| at(molecule, index));
            crossed += usize::from(turn(a, b, c) * turn(a, b, d) < 0.0 && turn(c, d, a) * turn(c, d, b) < 0.0);
        }
    }
    assert!(crossed <= crossings, "{smiles}: {crossed} crossed bonds");
}

#[test]
fn everyday_molecules_are_drawn_without_collisions() {
    for smiles in [
        "CC(=O)Oc1ccccc1C(=O)O",
        "Cn1cnc2c1c(=O)n(C)c(=O)n2C",
        "CC(C)(C)c1ccc(O)c(C(C)(C)C)c1",
        "CC12CCC3C(CCc4cc(O)ccc34)C1CCC2O",
        "CC(C)CCCC(C)C1CCC2C1(CCC3C2CC=C4C3(CCC(C4)O)C)C",
        "CC1(C)SC2C(NC(=O)Cc3ccccc3)C(=O)N2C1C(=O)O",
        "c1cc2ccc3cccc4ccc(c1)c2c34",
        "C1CCC2(CC1)CCCCC2",
        "OCC1OC(OC2(CO)OC(CO)C(O)C2O)C(O)C(O)C1O",
        "CCCCCCCCCCCCCCCCCC(=O)O",
        "O=C(O)c1ccccc1-c1ccccc1C(=O)O",
        "CC(C)(C)C(C(C)(C)C)C(C)(C)C",
        "C1CC1",
        "C1CCCCCCCCCCC1",
        "[Na+].[Cl-]",
    ] {
        check(smiles, &read(smiles), 0);
    }
}

#[test]
fn cages_are_drawn_open() {
    for (smiles, crossings) in [
        ("C1CC2CCC1C2", 1),
        ("C1CC2CCC1CC2", 1),
        ("CC1(C)C2CCC1(C)C(=O)C2", 1),
        ("C1C2CC3CC1CC(C2)C3", 2),
        ("C12C3C4C1C5C2C3C45", 4),
        ("CN1CCC23C4Oc5c3c(CC1C2C=CC4O)ccc5O", 3),
    ] {
        check(smiles, &read(smiles), crossings);
    }
}

#[test]
fn sp_atoms_are_linear() {
    let acetonitrile = read("CC#N");
    assert!((angle(&acetonitrile, 0, 1, 2) - 180.0).abs() < 1.0);
    let allene = read("C=C=C");
    assert!((angle(&allene, 0, 1, 2) - 180.0).abs() < 1.0);
    let alkyne = read("CCC#CCC");
    assert!((angle(&alkyne, 1, 2, 3) - 180.0).abs() < 1.0);
    assert!((angle(&alkyne, 2, 3, 4) - 180.0).abs() < 1.0);
    let ketene = read("CC(=O)C");
    assert!((angle(&ketene, 0, 1, 2) - 120.0).abs() < 1.0);
}

#[test]
fn cleaning_keeps_the_stereochemistry() {
    for smiles in [
        "C/C=C/C",
        "C/C=C\\C",
        "F/C=C/C=C\\Cl",
        "N[C@@H](C)C(=O)O",
        "N[C@H](C)C(=O)O",
        "C[C@H](O)[C@@H](N)C(=O)O",
        "OC[C@H]1O[C@@H](O)[C@H](O)[C@@H](O)[C@@H]1O",
    ] {
        let mut molecule = read(smiles);
        let before = to_smiles(&molecule);
        assert!(before.contains(['@', '/', '\\']), "{smiles} became {before}");
        // Drag it out of shape without changing what it says, then clean.
        for atom in &mut molecule.atoms {
            atom.position[0] = atom.position[0] * 1.7 + 0.2 * atom.position[1];
        }
        assert_eq!(to_smiles(&molecule), before);
        optimize_layout(&mut molecule);
        assert_eq!(to_smiles(&molecule), before, "{smiles}");
    }
}

#[test]
fn mirroring_a_drawing_keeps_the_molecule() {
    let mut document = ChemDocument::new(DocumentId::new(1), "mirror");
    document.molecule = read("C[C@H](O)[C@@H](N)C(=O)O");
    let before = to_smiles(&document.molecule);
    let atoms = document.molecule.atoms.iter().map(|atom| atom.id).collect::<Vec<_>>();
    let first = at(&document.molecule, 0);
    for vertical in [true, false] {
        let command = Command::MirrorFragment {
            atoms: atoms.clone(),
            vertical,
        };
        command.apply(&mut document, &mut ChemSelection::new()).unwrap();
        assert_eq!(to_smiles(&document.molecule), before);
    }
    assert!(distance(first, at(&document.molecule, 0)) > 0.5);
}

#[test]
fn cleaning_leaves_separate_molecules_where_they_are() {
    let mut molecule = read("CCO.CCN");
    for atom in molecule.atoms.iter_mut().skip(3) {
        atom.position[0] += 20.0;
        atom.position[1] -= 7.0;
    }
    let center = |molecule: &Molecule2D, from: usize| {
        let sum = (from..from + 3).fold([0.0; 2], |sum, index| {
            let point = at(molecule, index);
            [sum[0] + point[0], sum[1] + point[1]]
        });
        sum.map(|value| value / 3.0)
    };
    let before = [center(&molecule, 0), center(&molecule, 3)];
    optimize_layout(&mut molecule);
    for (index, center) in [center(&molecule, 0), center(&molecule, 3)].into_iter().enumerate() {
        assert!(distance(before[index], center) < 1e-6);
    }
}

#[test]
fn cleaning_a_mirrored_drawing_does_not_flip_it() {
    let mut molecule = read("CC(=O)Oc1ccccc1C(=O)O");
    for atom in &mut molecule.atoms {
        atom.position[0] = -atom.position[0];
    }
    let before = (0..molecule.atoms.len())
        .map(|index| at(&molecule, index))
        .collect::<Vec<_>>();
    optimize_layout(&mut molecule);
    for (index, before) in before.iter().enumerate() {
        assert!(distance(*before, at(&molecule, index)) < 1e-6, "atom {index}");
    }
}

#[test]
fn double_bonds_inside_a_ring_are_drawn_as_written() {
    for (smiles, expected) in [
        ("C1CCC/C=C/CC1", "E"),
        ("C1CCC/C=C\\CC1", "Z"),
        ("C1CCCC/C=C/CCCCC1", "E"),
        ("C1C/C=C/CC/C=C\\CC/C=C/C1", "E E Z"),
        ("O=C1CCC/C=C/C=C/CCCCCO1", "E E"),
        // Humulene, caryophyllene and zearalenone.
        ("C/C1=C\\CC(C)(C)/C=C/C/C(C)=C/CC1", "E E E"),
        ("C/C1=C\\CCC(=C)[C@H]2CC(C)(C)[C@@H]2CC1", "E R S"),
        ("CC1CCCC(=O)CCC/C=C/c2cc(O)cc(O)c2C(=O)O1", "E"),
    ] {
        let stereo = |molecule: &Molecule2D| {
            let found = stereo_descriptors(molecule).into_iter().map(|entry| entry.label);
            let mut found = found.collect::<Vec<_>>();
            found.sort();
            found.join(" ")
        };
        let mut molecule = read(smiles);
        assert_eq!(stereo(&molecule), expected, "{smiles}");
        check(smiles, &molecule, 0);
        optimize_layout(&mut molecule);
        assert_eq!(stereo(&molecule), expected, "{smiles}, cleaned");
        assert_eq!(stereo(&read(&to_smiles(&molecule))), expected, "{smiles}, written");
    }
}

#[test]
fn a_ring_without_room_for_its_double_bonds_says_nothing_false() {
    let molecule = read("C1/N=C\\C(C/C(=C/C1)CC)=C");
    let labels = stereo_descriptors(&molecule).into_iter().map(|entry| entry.label);
    assert!(labels.filter(|label| label != "E/Z").count() <= 1);
}
