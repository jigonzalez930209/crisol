//! What the builder makes, after `crisol-sciform` cleans it up.

use std::sync::Arc;

use crisol_chem_core::{AtomId, BondOrder, Element, Molecule};
use crisol_mol3d::Mol3dBuilder;
use crisol_sciform::SciForm;

fn angle(molecule: &Molecule, center: AtomId, a: AtomId, b: AtomId) -> f64 {
    let at = |id| molecule.atom(id).expect("atom").position;
    let arm = |id| [0, 1, 2].map(|axis| at(id)[axis] - at(center)[axis]);
    let (a, b) = (arm(a), arm(b));
    let dot = |a: [f64; 3], b: [f64; 3]| a.iter().zip(&b).map(|(a, b)| a * b).sum::<f64>();
    (dot(a, b) / (dot(a, a) * dot(b, b)).sqrt())
        .clamp(-1.0, 1.0)
        .acos()
        .to_degrees()
}

#[test]
fn vinyl_alcohol_drawn_by_hand_cleans_up_to_bent_angles() {
    let mut builder = Mol3dBuilder::new(Molecule::new()).with_engine(Arc::new(SciForm::default()));
    let first = builder.add_atom_at([0.0; 3]);
    let second = builder.attach(first, None).expect("carbon");
    builder.element = Element::from_symbol("O").expect("oxygen");
    let oxygen = builder.attach(second, None).expect("oxygen");
    builder.order = BondOrder::Double;
    assert!(builder.connect(first, second));
    builder.clean_up().expect("clean up");
    let molecule = builder.molecule();
    let hydrogen = molecule
        .neighbors(oxygen)
        .into_iter()
        .find(|id| *id != second)
        .expect("hydroxyl hydrogen");
    let ccoh = (
        angle(molecule, second, first, oxygen),
        angle(molecule, oxygen, second, hydrogen),
    );
    assert!((110.0..132.0).contains(&ccoh.0), "C=C-O of {}", ccoh.0);
    assert!((100.0..125.0).contains(&ccoh.1), "C-O-H of {}", ccoh.1);
}
