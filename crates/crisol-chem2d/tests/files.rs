//! What the file formats keep of a drawing.
#![allow(missing_docs, clippy::unwrap_used)]

use crisol_chem2d::{
    BondOrder, BondStereo, ChemDocument, DocumentId, Element, Molecule2D, from_cdxml, from_molfile, from_rxn, from_sdf,
    from_v3000, parse_smiles, to_cdxml, to_rxn, to_v2000, to_v3000,
};

/// Butane with one bond of the given order and drawing.
fn drawn(order: BondOrder, stereo: BondStereo) -> Molecule2D {
    let mut document = ChemDocument::new(DocumentId::new(1), "t");
    parse_smiles("CCCC").unwrap().insert(&mut document, [3.0, -2.0]);
    let bond = &mut document.molecule.bonds[1];
    (bond.order, bond.stereo) = (order, stereo);
    document.molecule
}

const DRAWINGS: [(BondOrder, BondStereo); 9] = [
    (BondOrder::Single, BondStereo::None),
    (BondOrder::Single, BondStereo::Wedge),
    (BondOrder::Single, BondStereo::Hash),
    (BondOrder::Single, BondStereo::Wavy),
    (BondOrder::Single, BondStereo::Dotted),
    (BondOrder::Double, BondStereo::Either),
    (BondOrder::Triple, BondStereo::None),
    (BondOrder::Aromatic, BondStereo::None),
    (BondOrder::Dative, BondStereo::None),
];

#[test]
fn every_kind_of_bond_survives_every_format() {
    for (order, stereo) in DRAWINGS {
        let source = drawn(order, stereo);
        for (format, back) in [
            ("V2000", from_molfile(&to_v2000(&source, "t")).unwrap()),
            ("V3000", from_molfile(&to_v3000(&source, "t")).unwrap()),
            ("CDXML", from_cdxml(&to_cdxml(&source)).unwrap()),
        ] {
            let bond = &back.bonds[1];
            assert_eq!((bond.order, bond.stereo), (order, stereo), "{format}");
            let place = |molecule: &Molecule2D, id| molecule.atoms.iter().position(|atom| atom.id == id);
            assert_eq!(place(&back, bond.a), Some(1), "{format} turned the bond around");
        }
    }
}

#[test]
fn cdxml_is_in_points_with_y_down_and_reads_back_the_right_way_up() {
    let source = drawn(BondOrder::Single, BondStereo::Wedge);
    let text = to_cdxml(&source);
    let back = from_cdxml(&text).unwrap();
    let arm = |molecule: &Molecule2D, to: usize| {
        [0, 1].map(|axis| molecule.atoms[to].position[axis] - molecule.atoms[0].position[axis])
    };
    for atom in 1..4 {
        let (before, after) = (arm(&source, atom), arm(&back, atom));
        assert!(
            (before[0] - after[0]).abs() < 0.01 && (before[1] - after[1]).abs() < 0.01,
            "{before:?} {after:?}"
        );
    }
    let document = roxmltree::Document::parse(&text).unwrap();
    let points = document.descendants().filter_map(|node| node.attribute("p"));
    let heights = points
        .map(|p| p.split(' ').nth(1).unwrap().parse::<f64>().unwrap())
        .collect::<Vec<_>>();
    assert!(heights.iter().all(|height| *height > 0.0));
    assert_eq!(
        heights[0] < heights[1],
        source.atoms[0].position[1] > source.atoms[1].position[1]
    );
}

#[test]
fn a_chemdraw_file_is_read_with_its_nicknames() {
    // Anisole as ChemDraw writes it: attributes on their own lines and `OMe` as one node.
    let text = r#"<?xml version="1.0" encoding="UTF-8" ?>
<!DOCTYPE CDXML SYSTEM "http://www.cambridgesoft.com/xml/cdxml.dtd" >
<CDXML
 BondLength="14.40"
><page id="1"><fragment id="2">
<n
 id="3"
 p="100 100"
/><n id="4" p="112.47 107.2" AS="N"/><n id="5" p="112.47 121.6"/><n id="6" p="100 128.8"/><n id="7" p="87.53 121.6"/><n id="8" p="87.53 107.2"/>
<n id="9" p="100 85.6" NodeType="Fragment"><fragment id="10">
<n id="11" p="100 85.6" Element="8" NumHydrogens="0"/><n id="12" p="112.47 78.4"/><n id="13" NodeType="ExternalConnectionPoint"/>
<b id="14" B="11" E="12"/><b id="15" B="13" E="11"/></fragment><t p="96 89"><s font="3">OMe</s></t></n>
<b id="20" B="3" E="4" Order="2" DoublePosition="Right"/><b id="21" B="4" E="5"/><b id="22" B="5" E="6" Order="2"/>
<b id="23" B="6" E="7"/><b id="24" B="7" E="8" Order="2"/><b id="25" B="8" E="3"/><b id="26" B="3" E="9" Display="WedgeEnd"/>
</fragment></page></CDXML>"#;
    let molecule = from_cdxml(text).unwrap();
    assert_eq!((molecule.atoms.len(), molecule.bonds.len()), (8, 8));
    assert_eq!(crisol_chem2d::properties(&molecule).formula, "C7H8O");
    let oxygen = molecule.atoms.iter().find(|atom| atom.element.symbol() == "O").unwrap();
    assert_eq!(molecule.neighbors(oxygen.id).len(), 2);
    assert!(
        oxygen.position[1] > molecule.atoms[0].position[1],
        "the methoxy group is on top"
    );
    let wedge = molecule
        .bonds
        .iter()
        .find(|bond| bond.stereo == BondStereo::Wedge)
        .unwrap();
    assert_eq!(wedge.a, oxygen.id, "a wedge that ends at the second atom starts there");
}

#[test]
fn an_r_group_keeps_its_name() {
    let text = r#"<CDXML><page><fragment><n id="1" p="0 0"/><n id="2" p="14.4 0" NodeType="GenericNickname"><t><s>R1</s></t></n><b B="1" E="2"/></fragment></page></CDXML>"#;
    let molecule = from_cdxml(text).unwrap();
    assert_eq!(molecule.atoms[1].element, Element::UNKNOWN);
    assert_eq!(molecule.atoms[1].label.as_deref(), Some("R1"));
}

const ATOM: &str = "    0.0000    0.0000    0.0000";

#[test]
fn the_atom_block_gives_charges_and_isotopes_when_the_properties_do_not() {
    let text = format!(
        "V3000 test\n  x\n\n  3  0  0  0  0  0  0  0  0  0999 V2000\n{ATOM} N   0  3\n{ATOM} O   0  5\n{ATOM} C   1  0\nM  END\n"
    );
    let molecule = from_molfile(&text).unwrap();
    assert_eq!(
        molecule.atoms.iter().map(|atom| atom.charge).collect::<Vec<_>>(),
        [1, -1, 0]
    );
    assert_eq!(molecule.isotope(molecule.atoms[2].id), Some(13));
    let text = text.replace("M  END", "M  CHG  1   3  -1\nM  END");
    let molecule = from_molfile(&text).unwrap();
    assert_eq!(
        molecule.atoms.iter().map(|atom| atom.charge).collect::<Vec<_>>(),
        [0, 0, -1]
    );
}

#[test]
fn deuterium_and_r_groups_are_read() {
    let text = format!("t\n  x\n\n  2  0  0  0  0  0  0  0  0  0999 V2000\n{ATOM} D   0  0\n{ATOM} R#  0  0\nM  END\n");
    let molecule = from_molfile(&text).unwrap();
    assert_eq!(molecule.atoms[0].element.symbol(), "H");
    assert_eq!(molecule.isotope(molecule.atoms[0].id), Some(2));
    assert_eq!(molecule.atoms[1].element, Element::UNKNOWN);
}

#[test]
fn v3000_atoms_have_any_number_and_lines_continue() {
    let text = "t\n x\n\n  0  0  0     0  0            999 V3000\nM  V30 BEGIN CTAB\nM  V30 COUNTS 2 1 0 0 0\nM  V30 BEGIN ATOM\nM  V30 10 C 0 0 0 0\nM  V30 20 N 1.5 0 0 0 CHG=-\nM  V30 1\nM  V30 END ATOM\nM  V30 BEGIN BOND\nM  V30 1 2 20 10\nM  V30 END BOND\nM  V30 END CTAB\nM  END\n";
    let molecule = from_molfile(text).unwrap();
    assert_eq!(molecule.atoms[1].charge, 1);
    assert_eq!(molecule.bonds[0].a, molecule.atoms[1].id);
    assert!(from_v3000(&text.replace("COUNTS 2 1", "COUNTS 3 1")).is_err());
    assert!(from_v3000(&text.replace("COUNTS 2 1", "COUNTS 2 2")).is_err());
    assert!(from_v3000(&text.replace("1.5 0 0", "NaN 0 0")).is_err());
}

#[test]
fn a_reaction_with_a_two_word_name_and_many_molecules_reads_back() {
    let molecule = drawn(BondOrder::Single, BondStereo::None);
    let many = vec![molecule; 12];
    let text = to_rxn(&many, &many[..1]).replacen("$RXN\n\n", "$RXN\nmy reaction\n", 1);
    let (reactants, products) = from_rxn(&text).unwrap();
    assert_eq!((reactants.len(), products.len()), (12, 1));
}

#[test]
fn a_dollar_run_inside_sdf_data_does_not_split_the_record() {
    let molecule = to_v2000(&drawn(BondOrder::Single, BondStereo::None), "t");
    let text = format!("{molecule}>  <price>\nabout $$$$\n\n$$$$\n{molecule}$$$$\n");
    let records = from_sdf(&text);
    assert_eq!(records.len(), 2);
    assert!(records.iter().all(Result::is_ok));
}
