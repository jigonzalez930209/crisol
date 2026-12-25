//! Valence, hydrogens, aromaticity and SMILES on molecules a chemist draws every day.
#![allow(missing_docs, clippy::unwrap_used)]

use crisol_chem_core::{BondOrder, to_smiles};
use crisol_chem2d::properties::valence_issues;
use crisol_chem2d::{Molecule2D, implicit_hydrogens, parse_smiles, properties};

fn read(smiles: &str) -> Molecule2D {
    parse_smiles(smiles).unwrap().to_molecule()
}

fn formula(smiles: &str) -> String {
    properties(&read(smiles)).formula
}

#[test]
fn hypervalent_molecules_are_not_errors() {
    for smiles in [
        "CS(=O)(=O)C",
        "CS(=O)C",
        "OS(=O)(=O)O",
        "OP(=O)(O)O",
        "FS(F)(F)(F)(F)F",
        "OCl(=O)(=O)=O",
        "CN(=O)=O",
        "C[N+](=O)[O-]",
        "F[P-](F)(F)(F)(F)F",
        "ClP(Cl)(Cl)(Cl)Cl",
        "c1ccccc1I(OC(C)=O)OC(C)=O",
    ] {
        assert!(valence_issues(&read(smiles)).is_empty(), "{smiles}");
    }
}

#[test]
fn too_many_bonds_are_still_errors() {
    for smiles in ["C(C)(C)(C)(C)C", "CN(C)(C)C", "CO(C)C", "CClC", "FS(F)(F)(F)(F)(F)F"] {
        assert!(!valence_issues(&read(smiles)).is_empty(), "{smiles}");
    }
}

#[test]
fn hydrogens_fill_the_next_valence() {
    assert_eq!(formula("CS(=O)O"), "CH4O2S");
    assert_eq!(formula("CP(=O)O"), "CH5O2P");
    assert_eq!(formula("OS(=O)(=O)O"), "H2O4S");
    assert_eq!(formula("CS"), "CH4S");
}

#[test]
fn aromatic_heteroatoms_carry_the_right_hydrogens() {
    for (smiles, expected) in [
        ("c1ccncc1", "C5H5N"),
        ("c1cc[nH]c1", "C4H5N"),
        ("c1ccoc1", "C4H4O"),
        ("c1ccsc1", "C4H4S"),
        ("c1cnc[nH]1", "C3H4N2"),
        ("Cn1cnc2c1c(=O)n(C)c(=O)n2C", "C8H10N4O2"),
        ("c1ccc2[nH]ccc2c1", "C8H7N"),
        ("c1ccc2ncccc2c1", "C9H7N"),
    ] {
        assert_eq!(formula(smiles), expected, "{smiles}");
    }
    // Drawn without the hydrogen, the ring still needs it.
    let pyrrole = read("c1ccnc1");
    let nitrogen = pyrrole.atoms.iter().find(|atom| atom.element.symbol() == "N").unwrap();
    assert_eq!(implicit_hydrogens(&pyrrole, nitrogen.id), 1);
    assert_eq!(to_smiles(&pyrrole), "c1cc[nH]c1");
}

#[test]
fn a_kekule_drawing_is_as_aromatic_as_the_lowercase_one() {
    for (smiles, expected) in [
        ("C1=CC=C2C=CC=CC2=C1", 2),
        ("C1=CC=C2C(=C1)C=CN2", 2),
        ("C1=CC=C2C(=C1)C3=CC=CC=C3C=C2", 3),
        ("C1=CNC=N1", 1),
        ("O=C1C=CC(=O)C=C1", 0),
        ("C1=CCC=C1", 0),
        ("C1=CC=C1", 0),
        ("C1CC1", 0),
    ] {
        assert_eq!(read(smiles).aromatic_rings().len(), expected, "{smiles}");
    }
}

#[test]
fn a_cage_has_all_its_rings() {
    for (smiles, expected) in [
        ("C12C3C4C1C5C2C3C45", 5),
        ("C1CC2CCC1CC2", 2),
        ("C1C2CC3CC1CC(C2)C3", 3),
        ("C1CC2CCC1C2", 2),
    ] {
        assert_eq!(read(smiles).rings().len(), expected, "{smiles}");
    }
}

#[test]
fn a_malformed_smiles_is_an_error() {
    for smiles in [
        "C=", "C(=)C", "C()C", "=C", "C==C", "C=1CC#1", "C11", "C12CC12", "C=.C", "C(C)=", "C-(C)",
    ] {
        assert!(parse_smiles(smiles).is_err(), "{smiles}");
    }
}

#[test]
fn a_name_after_the_smiles_is_ignored() {
    assert_eq!(read("CCO ethanol").atoms.len(), 3);
    assert_eq!(read("  CCO\tethanol\n").atoms.len(), 3);
}

#[test]
fn dative_bonds_and_any_atoms_are_read() {
    let molecule = read("N->[Cu]");
    assert_eq!(molecule.bonds[0].order, BondOrder::Dative);
    assert_eq!(molecule.bonds[0].a, molecule.atoms[0].id);
    let molecule = read("[Cu]<-N");
    assert_eq!(molecule.bonds[0].a, molecule.atoms[1].id);
    let molecule = read("*CC");
    assert_eq!(molecule.atoms[0].element.atomic_number(), 0);
    assert_eq!(to_smiles(&molecule), "*CC");
}
