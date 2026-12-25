//! R, S, E and Z of molecules whose names are known.
//!
//! The rows of `SUITE` come from the CIP validation suite of Hanson, Musacchio, Mayfield,
//! Vainio, Yerin and Redkin (J. Chem. Inf. Model. 2018, 58, 1755), with its labels.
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

/// The labels of every atom, counted from one, as the validation suite writes them.
fn by_atom(smiles: &str) -> String {
    let molecule = parse_smiles(smiles).unwrap().to_molecule();
    let place = |id| molecule.atoms.iter().position(|atom| atom.id == id).unwrap() + 1;
    let mut found = BTreeMap::new();
    for entry in stereo_descriptors(&molecule) {
        let bond = molecule.bonds.iter().find(|bond| bond.id.slot() == entry.bond).unwrap();
        found.insert(place(bond.a), entry.label.clone());
        if matches!(entry.label.to_uppercase().as_str(), "E" | "Z") {
            found.insert(place(bond.b), entry.label);
        }
    }
    let labels = found.iter().map(|(atom, label)| format!("{atom}{label}"));
    labels.collect::<Vec<_>>().join(" ")
}

/// Rules 3, 4a, 4b, 4c and 5.
const SUITE: [(&str, &str); 45] = [
    (r"C\C=C/1\C/C(/C1)=C\C", "2E 3E 5E 7E"),
    (r"C/C=C/1\CC/C(/CC1)=C\C", "2Z 3Z 6Z 9Z"),
    (r"C/C=C/1\C/C(/C1)=C/2\C\C(\C2)=C\C", "2E 3E 5E 7E 9E 11E"),
    (r"C/C=C(/CCC[C@@H](CCC/C(=C\C)/Cl)O)\Cl", "2Z 3Z 7R 11E 12E"),
    (r"C/C=C(/CCC[C@H](CCC/C(=C\C)/Cl)O)\Cl", "2Z 3Z 7S 11E 12E"),
    (r"C/C=C\CCC[C@@H](CCC/C=C/C)O", "2Z 3Z 7R 11E 12E"),
    (r"C/C=C\C[C@@H](C/C=C/C)O", "2Z 3Z 5R 7E 8E"),
    (r"C/C=C/1\CC[C@H](C)CC1", "2z 3z 6R"),
    (r"O/N=C/1\CC[C@@H](CC1)C", "2z 3z 6R"),
    (r"CCC[C@H]1C/C(/C1)=C/Br", "4S 6z 8z"),
    (
        r"Cl[C@H]1[C@H]([C@H]([C@@H]([C@@H]([C@H]1Cl)Cl)Cl)Cl)Cl",
        "2R 3S 4S 5R 6S 7R",
    ),
    (
        r"Cl[C@H]1[C@@H]([C@H]([C@@H]([C@@H]([C@H]1Cl)Cl)Cl)Cl)Cl",
        "2R 3R 4R 5R 6S 7S",
    ),
    (
        r"O=C([C@H]([C@H]([C@@H]([C@@H]([C@H](C(O)=O)Cl)Cl)Cl)Cl)Cl)O",
        "3R 4R 5R 6R 7S",
    ),
    (
        r"Cl[C@H](C(O)=O)[C@@H]([C@@H]([C@@H]([C@@H](C(O)=O)Cl)Cl)Cl)Cl",
        "2R 6S 7S 8R 9R",
    ),
    (
        r"O=C([C@H]([C@H]([C@@H]([C@H]([C@@H](C(O)=O)Cl)Cl)Cl)Cl)Cl)O",
        "3R 4R 5R 6S 7R",
    ),
    (
        r"C[C@H]1CC[C@H](CC1)[C@@H]2CC[C@H](CC2)[C@@H]3CC[C@@H](CC3)C",
        "2s 5s 8r 11r 14s 17s",
    ),
    (r"C[C@@H]1CC[C@@H](CC1)[C@@H]2CC[C@@H](CC2)C", "2s 5s 8s 11s"),
    (
        r"C[C@H]1CC[C@@H]([C@@]2([C@@H]3CC[C@@H](C)CC3)CC[C@@H](C)CC2)CC1",
        "2s 5s 6r 7r 10r 16r",
    ),
    (
        r"Cl[C@@H]1[C@H]([C@@H]([C@H]([C@@H]([C@H]1Cl)Cl)Cl)Cl)Cl",
        "2r 3r 4r 5r 6r 7r",
    ),
    (
        r"Cl[C@H]1[C@H]([C@H]([C@H]([C@H]([C@H]1Cl)Cl)Cl)Cl)Cl",
        "2s 3s 4s 5s 6s 7s",
    ),
    (r"C1[C@@H]2CCCC[C@@H]2CCC1", "2s 7s"),
    (r"C1[C@@H]2CCCC[C@H]2CCC1", "2r 7r"),
    (r"O[C@H]1CC[C@@](CC1)(Cl)C", "2r 5r"),
    (r"CC[C@@H]1CC/C(/CC1)=C\2/CC[C@H](CC2)CC", "3s 6E 9E 12s"),
    (r"C1=C2[C@@H]3C(C=NC4=CC=CC(=N1)[C@@H]43)=CC=C2", "3s 13s"),
    (r"C1=C2[C@H]3C(C=NC4=CC=CC(=N1)[C@H]43)=CC=C2", "3s 13s"),
    (r"C1=C2[C@H]3C(C=CC4=CC=CC(=C1)[C@H]43)=CC=C2", "3s 13s"),
    (r"O[C@H]1C[C@@H](C1)O", "2r 4r"),
    (r"O[C@@H]1CC[C@H](CC1)O", "2r 5r"),
    (r"O[C@H]1CC[C@H](CC1)O", "2s 5s"),
    (r"C[C@H]1C=2C(=CC=CC2)[C@H](C3=C1C=CC=C3)C", "2s 9s"),
    (r"O=C([C@H]([C@@H]([C@H](C(O)=O)Cl)Cl)Cl)O", "3R 4r 5S"),
    (r"O=C([C@H]([C@H]([C@H](C(O)=O)Cl)Cl)Cl)O", "3R 4s 5S"),
    (r"C/C=C(/[C@H](Cl)C)\[C@H](C)Cl", "2e 3e 4R 7S"),
    (r"S[C@H]1[C@H](C[C@H](C1)S)S", "2R 3S 5r"),
    (r"C[C@@H]([C@H]([C@@H](C)S)S)S", "2S 3r 4R"),
    (r"O=[S@](CC)[C@H](O)[S@](CC)=O", "2R 5r 7S"),
    (r"C[C@H]1[C@H]2CCC[C@@H]1CC2", "2s 3S 7R"),
    (r"O[C@H]1C[C@H]2N[C@@H](C1)CC2", "2s 4S 6R"),
    (r"CO[C@@H]1[C@@H]([C@@H]([C@H]1OC)OC)OC", "3S 4s 5R 6r"),
    (
        r"Cl[C@@H]1[C@@H]([C@@H]([C@H]([C@H]([C@H]1Cl)Cl)Cl)Cl)Cl",
        "2R 3s 4S 5S 6s 7R",
    ),
    (
        r"Cl[C@H]1[C@@H]([C@H]([C@H]([C@@H]([C@H]1Cl)Cl)Cl)Cl)Cl",
        "2S 3r 4R 5S 6r 7R",
    ),
    (r"O1[C@@]2([C@]3([C@]4([C@]25CO5)CO4)CO3)C1", "2S 3s 4R 5r"),
    (r"Cl[C@H]([C@@H]1CC[C@H](CC1)C)C", "2S 3r 6S"),
    (r"Cl[C@@H]([C@@H]1CC[C@H](CC1)C)C", "2R 3r 6R"),
];

#[test]
fn arms_that_differ_in_their_stereochemistry_are_ranked() {
    for (smiles, expected) in SUITE {
        assert_eq!(by_atom(smiles), expected, "{smiles}");
    }
}

#[test]
fn a_mirror_changes_every_centre_but_the_pseudoasymmetric_ones() {
    let swap = |text: &str, pairs: [(char, char); 2]| {
        let other = |letter| {
            let pair = pairs.iter().find(|(a, b)| *a == letter || *b == letter);
            pair.map_or(letter, |(a, b)| if *a == letter { *b } else { *a })
        };
        text.chars().map(other).collect::<String>()
    };
    for (smiles, expected) in SUITE {
        let mirrored = smiles.replace("@@", "#").replace('@', "@@").replace('#', "@");
        // Of a double bond it is the other way round: only `e` and `z` change.
        let expected = swap(expected, [('R', 'S'), ('e', 'z')]);
        assert_eq!(by_atom(&mirrored), expected, "{mirrored}");
    }
}

#[test]
fn a_kekule_drawing_has_the_labels_of_the_aromatic_one() {
    for (aromatic, kekule) in [
        ("C[C@H](c1ccccn1)c1cccnc1", "C[C@H](C1=CC=CC=N1)C1=CC=CN=C1"),
        ("C[C@H](c1ccccn1)c1cccnc1", "C[C@H](C1=NC=CC=C1)C1=CN=CC=C1"),
        (
            "C[C@H](c1cccc2ccccc12)c1ccc2ccccc2c1",
            "C[C@H](C1=C2C=CC=CC2=CC=C1)C1=CC2=CC=CC=C2C=C1",
        ),
    ] {
        assert_eq!(labels(aromatic), labels(kekule), "{kekule}");
    }
    // Both arms are the same ring, whichever way its double bonds are drawn.
    assert_eq!(labels("C[C@H](C1=C(C)C=CC=C1)C1=CC=CC=C1C"), "R/S");
}

#[test]
fn the_double_bond_of_a_phosphate_counts_as_a_single_one() {
    assert_eq!(labels("C[P@@](=O)(OC)SC"), "R");
    assert_eq!(labels("CO[P@](=O)(OCC)O"), "R");
}

#[test]
fn the_middle_of_an_allene_is_neither_e_nor_z() {
    assert_eq!(labels("C1CCCC=C=CCCC1"), "");
}
