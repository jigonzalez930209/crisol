//! R, S, E and Z of molecules whose names are known.
#![allow(missing_docs, clippy::unwrap_used)]

use std::collections::BTreeMap;

use crisol_chem2d::{parse_smiles, stereo_descriptors};

/// The label of every centre and double bond, in the order of the atoms.
fn labels(smiles: &str) -> String {
    let molecule = parse_smiles(smiles).unwrap().to_molecule();
    let mut found = BTreeMap::new();
    for entry in stereo_descriptors(&molecule) {
        let bond = molecule.bonds.iter().find(|bond| bond.id.slot() == entry.bond).unwrap();
        let place = molecule.atoms.iter().position(|atom| atom.id == bond.a);
        // Two wedges of one centre say the same.
        assert!(
            found
                .insert(place, entry.label.clone())
                .is_none_or(|before| before == entry.label)
        );
    }
    found.into_values().collect::<Vec<_>>().join(" ")
}

#[test]
fn centres_have_the_label_of_their_name() {
    for (name, smiles, expected) in [
        ("L-alanine", "C[C@H](N)C(=O)O", "S"),
        ("D-alanine", "C[C@@H](N)C(=O)O", "R"),
        ("L-cysteine", "N[C@@H](CS)C(=O)O", "R"),
        ("D-glyceraldehyde", "C([C@H](C=O)O)O", "R"),
        ("L-threonine", "C[C@H]([C@@H](C(=O)O)N)O", "R S"),
        ("dexibuprofen", "CC(C)CC1=CC=C(C=C1)[C@H](C)C(=O)O", "S"),
        ("dexibuprofen, aromatic", "CC(C)Cc1ccc(cc1)[C@H](C)C(=O)O", "S"),
        (
            "esomeprazole",
            "CC1=CN=C(C(=C1OC)C)C[S@](=O)C2=NC3=C(N2)C=C(C=C3)OC",
            "S",
        ),
    ] {
        assert_eq!(labels(smiles), expected, "{name}");
    }
}

#[test]
fn cholesterol_has_its_eight_centres() {
    // 20R, 17R, 14S, 13R, 9S, 8S, 10R, 3S in the order of the atoms.
    let smiles = "C[C@H](CCCC(C)C)[C@H]1CC[C@@H]2[C@@]1(CC[C@H]3[C@H]2CC=C4[C@@]3(CC[C@@H](C4)O)C)C";
    assert_eq!(labels(smiles), "R R S R S S R S");
}

#[test]
fn a_sulfoxide_keeps_its_chirality_in_a_written_smiles() {
    for smiles in ["CC[S@](=O)C", "CC[S@@](=O)C", "[S@](=O)(C)CC", "C[P@](CC)c1ccccc1"] {
        let label = labels(smiles);
        assert!(label == "R" || label == "S", "{smiles}: {label}");
        let written = crisol_chem_core::to_smiles(&parse_smiles(smiles).unwrap().to_molecule());
        assert_eq!(labels(&written), label, "{smiles} as {written}");
    }
    assert_ne!(labels("CC[S@](=O)C"), labels("CC[S@@](=O)C"));
}

#[test]
fn double_bonds_are_e_or_z() {
    for (smiles, expected) in [
        ("C/C=C/C", "E"),
        ("C/C=C\\C", "Z"),
        ("OC(=O)/C=C/C(=O)O", "E"),
        ("C/C=N/O", "E"),
        ("F/C(Cl)=C(F)/Cl", "Z"),
        ("CC=C(C)C", ""),
        ("C1CCCCC=1", ""),
    ] {
        assert_eq!(labels(smiles), expected, "{smiles}");
    }
}

#[test]
fn an_isotope_makes_a_centre_and_equal_arms_do_not() {
    let (one, other) = (labels("C[C@H]([2H])O"), labels("C[C@@H]([2H])O"));
    assert!(
        [one.as_str(), other.as_str()] == ["R", "S"] || [one.as_str(), other.as_str()] == ["S", "R"],
        "{one} {other}"
    );
    assert_eq!(labels("CC[C@H](O)CC"), "R/S");
}

#[test]
fn a_large_cage_ends() {
    // Fullerene-like paths are cut off instead of running forever.
    let _ = labels("C12C3C4C1C5C2C3C45[C@H](O)C67C8C9C6C%10C7C8C9%10");
}
