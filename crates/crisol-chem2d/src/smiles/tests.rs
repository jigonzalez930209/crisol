use super::*;
use crisol_chem_core::Molecule;

#[test]
fn ethanol_parses_into_three_atoms() {
    let graph = parse_smiles("CCO").expect("parse");
    assert_eq!(graph.atoms.len(), 3);
    assert_eq!(graph.bonds.len(), 2);
}

#[test]
fn benzene_parses_as_one_aromatic_ring() {
    let graph = parse_smiles("c1ccccc1").expect("parse");
    let molecule = graph.to_molecule();
    assert_eq!(molecule.rings().len(), 1);
    assert_eq!(molecule.aromatic_rings().len(), 1);
}

#[test]
fn charges_and_hydrogens_are_read() {
    let graph = parse_smiles("[NH4+]").expect("parse");
    assert_eq!(graph.charges[0], 1);
    assert_eq!(graph.hydrogens[0], 4);
}

#[test]
fn invalid_smiles_is_rejected() {
    assert!(parse_smiles("C1CC").is_err());
    assert!(parse_smiles("C)").is_err());
    assert!(parse_smiles("").is_err());
}

#[test]
fn insertion_offsets_the_graph() {
    let graph = parse_smiles("CCO").expect("parse");
    let mut document = ChemDocument::new(crisol_chem_core::DocumentId::new(1), "test");
    let ids = graph.insert(&mut document, [10.0, 5.0]);
    assert_eq!(ids.len(), 3);
    assert!(document.molecule.atom(ids[0]).expect("atom").position[0] >= 8.0);
}

#[test]
fn written_smiles_parses_back() {
    for source in ["CCO", "c1ccccc1", "C1CCCCC1", "CC(=O)O"] {
        let graph = parse_smiles(source).expect("parse");
        let molecule = graph.to_molecule();
        let written = to_smiles(&molecule);
        let reparsed = parse_smiles(&written).unwrap_or_else(|error| panic!("{source} -> {written}: {error}"));
        assert_eq!(reparsed.atoms.len(), graph.atoms.len(), "{source} -> {written}");
        assert_eq!(reparsed.bonds.len(), graph.bonds.len(), "{source} -> {written}");
    }
}

#[test]
fn the_most_negative_charge_does_not_overflow() {
    let mut molecule = Molecule::new();
    let id = molecule.add_atom(Element::from_symbol("N").expect("N"), [0.0, 0.0, 0.0]);
    molecule.atom_mut(id).expect("atom").charge = i8::MIN;
    let written = to_smiles(&molecule);
    assert!(written.contains("-128"), "{written}");
}

/// A label for each atom that depends on its neighbourhood several bonds deep, so two
/// graphs with different connectivity or bond orders do not compare equal.
fn shape(graph: &SmilesGraph) -> Vec<String> {
    let mut labels: Vec<String> = (0..graph.atoms.len())
        .map(|atom| format!("{}{}", graph.atoms[atom].symbol(), graph.charges[atom]))
        .collect();
    // Bracket hydrogens may come back as atoms of their own: expand them on both sides.
    let mut bonds = graph.bonds.clone();
    for (atom, hydrogens) in graph.hydrogens.iter().enumerate() {
        for _ in 0..*hydrogens {
            bonds.push((atom, labels.len(), BondOrder::Single));
            labels.push("H0".to_owned());
        }
    }
    for _ in 0..4 {
        labels = (0..labels.len())
            .map(|atom| {
                let mut around: Vec<String> = bonds
                    .iter()
                    .filter_map(|(a, b, order)| {
                        let other = if *a == atom {
                            *b
                        } else if *b == atom {
                            *a
                        } else {
                            return None;
                        };
                        Some(format!("{order:?}{}", labels[other]))
                    })
                    .collect();
                around.sort();
                format!("{}({})", labels[atom], around.join(","))
            })
            .collect();
    }
    labels.sort();
    labels
}

#[test]
fn written_smiles_is_the_same_molecule() {
    let spiro = "C12345678C9C%10C1C2C3C4C5C6C7C8C9%10";
    for source in [
        "CC(C)C",
        "CC(=O)O",
        "CC(C)(C)O",
        "C=1CCCCC1",
        "C1=CCCCC1",
        "C1CCCCC1",
        "c1ccccc1",
        "Cc1ccccc1",
        "c1ccccc1-c1ccccc1",
        "c1ccc2ccccc2c1",
        "c1cc[nH]c1",
        "C12C3C4C1C5C4C3C25",
        "N#Cc1ccc(O)cc1",
        "[NH4+].[O-]C(=O)C",
        spiro,
    ] {
        let graph = parse_smiles(source).expect("parse");
        let written = to_smiles(&graph.to_molecule().into_core());
        let reparsed = parse_smiles(&written).unwrap_or_else(|error| panic!("{source} -> {written}: {error}"));
        assert_eq!(shape(&reparsed), shape(&graph), "{source} -> {written}");
    }
}

#[test]
fn a_bond_to_an_aromatic_ring_is_single_unless_said_otherwise() {
    let toluene = parse_smiles("Cc1ccccc1").expect("parse");
    assert_eq!(toluene.bonds[0].2, BondOrder::Single);
    let pyrrole = parse_smiles("c1cc[nH]c1").expect("parse");
    assert!(pyrrole.bonds.iter().all(|bond| bond.2 == BondOrder::Aromatic));
}

#[test]
fn isotopes_survive_reading_writing_and_the_file_formats() {
    let graph = parse_smiles("[13CH4]").expect("parse");
    let molecule = graph.to_molecule();
    let carbon = molecule.atoms[0].id;
    assert_eq!(molecule.isotope(carbon), Some(13));
    assert!(to_smiles(&molecule).starts_with("[13CH4]"), "{}", to_smiles(&molecule));

    let found = |read: &crate::Molecule2D| read.isotope(read.atoms[0].id);
    for read in [
        crate::from_molfile(&crate::to_v2000(&molecule, "x")).expect("v2000"),
        crate::from_molfile(&crate::to_v3000(&molecule, "x")).expect("v3000"),
        crate::from_cdxml(&crate::to_cdxml(&molecule)).expect("cdxml"),
    ] {
        assert_eq!(found(&read), Some(13));
    }
    assert_eq!(found(&molecule.duplicate_topology()), Some(13));

    let heavy = crate::properties(&molecule).molecular_weight;
    let light = crate::properties(&parse_smiles("C").expect("parse").to_molecule()).molecular_weight;
    assert!(
        (heavy - light - (13.003_354_835 - 12.011)).abs() < 0.01,
        "{heavy} {light}"
    );
    assert!(parse_smiles("[1000C]").is_err());
    assert!(parse_smiles("[13]").is_err());
}

#[test]
fn a_drawn_charged_atom_keeps_its_hydrogens_when_written() {
    let mut molecule = crate::Molecule2D::new();
    let nitrogen = molecule.add_atom(crisol_chem_core::Element::from_symbol("N").expect("N"), [0.0; 3]);
    molecule.atom_mut(nitrogen).expect("atom").charge = 1;
    assert_eq!(to_smiles(&molecule), "[NH4+]");
    assert_eq!(crate::interact::atom_label(&molecule, nitrogen), "NH4+");
    molecule.set_isotope(nitrogen, Some(15));
    assert_eq!(crate::interact::atom_label(&molecule, nitrogen), "15NH4+");
    molecule.remove_atom(nitrogen);
    assert_eq!(molecule.isotope(nitrogen), None);
}

#[test]
fn ions_outside_the_organic_subset_gain_no_hydrogens() {
    for source in ["[H+]", "[Li+]", "[Mg+2]", "[Fe+3]", "[Na+]"] {
        let written = to_smiles(&parse_smiles(source).expect("parse").to_molecule());
        assert_eq!(written, source);
    }
}
