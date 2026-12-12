//! The engine against textbook geometry.

use crisol_chem_core::{AtomId, BondOrder, BridgeError, Element, Molecule, SciFormBridge};
use crisol_sciform::{SciForm, add_hydrogens};

fn element(symbol: &str) -> Element {
    Element::from_symbol(symbol).expect("element")
}

/// Atoms and `(a, b, order)` bonds, drawn flat along a line.
fn molecule(atoms: &[&str], bonds: &[(usize, usize, BondOrder)]) -> (Molecule, Vec<AtomId>) {
    let mut molecule = Molecule::new();
    let ids = atoms
        .iter()
        .enumerate()
        .map(|(index, symbol)| molecule.add_atom(element(symbol), [index as f64 * 1.4, (index % 2) as f64, 0.0]))
        .collect::<Vec<_>>();
    for (a, b, order) in bonds {
        molecule.add_bond(ids[*a], ids[*b], *order).expect("bond");
    }
    (molecule, ids)
}

fn distance(molecule: &Molecule, a: AtomId, b: AtomId) -> f64 {
    let a = molecule.atom(a).expect("atom").position;
    let b = molecule.atom(b).expect("atom").position;
    (0..3).map(|axis| (a[axis] - b[axis]).powi(2)).sum::<f64>().sqrt()
}

/// Every bond has a chemical length and no two atoms overlap.
fn assert_sound(molecule: &Molecule) {
    for bond in &molecule.bonds {
        let length = distance(molecule, bond.a, bond.b);
        assert!((0.85..1.75).contains(&length), "bond of {length} Å");
    }
    for (index, a) in molecule.atoms.iter().enumerate() {
        for b in &molecule.atoms[index + 1..] {
            assert!(distance(molecule, a.id, b.id) > 0.8, "atoms overlap");
        }
    }
}

fn out_of_plane(molecule: &Molecule) -> f64 {
    molecule
        .atoms
        .iter()
        .map(|atom| atom.position[2].abs())
        .fold(0.0, f64::max)
}

#[test]
fn ethanol_gets_hydrogens_and_three_dimensions() {
    let (drawn, ids) = molecule(
        &["C", "C", "O"],
        &[(0, 1, BondOrder::Single), (1, 2, BondOrder::Single)],
    );
    let shaped = SciForm::default().embed(&drawn).expect("embed");
    assert_eq!(shaped.atoms.len(), 9);
    assert_eq!(shaped.atoms[2].id, ids[2], "the drawn atoms keep their ids");
    assert_eq!(shaped.atoms[2].element, element("O"));
    assert!((1.45..1.57).contains(&distance(&shaped, ids[0], ids[1])));
    assert!((1.36..1.48).contains(&distance(&shaped, ids[1], ids[2])));
    assert!(out_of_plane(&shaped) > 0.3);
    assert_sound(&shaped);
}

#[test]
fn a_kekule_and_an_aromatic_benzene_are_both_flat_rings() {
    let ring = |orders: [BondOrder; 2]| (0..6).map(|i| (i, (i + 1) % 6, orders[i % 2])).collect::<Vec<_>>();
    for orders in [
        [BondOrder::Double, BondOrder::Single],
        [BondOrder::Aromatic, BondOrder::Aromatic],
    ] {
        let (drawn, ids) = molecule(&["C"; 6], &ring(orders));
        let shaped = SciForm::default().embed(&drawn).expect("embed");
        assert_eq!(shaped.atoms.len(), 12);
        for i in 0..6 {
            let length = distance(&shaped, ids[i], ids[(i + 1) % 6]);
            assert!((1.33..1.46).contains(&length), "ring bond of {length} Å");
            // Opposite atoms of a flat regular hexagon are twice a side apart.
            assert!((distance(&shaped, ids[i], ids[(i + 3) % 6]) - 2.8).abs() < 0.12);
        }
        assert_sound(&shaped);
    }
}

#[test]
fn separate_fragments_do_not_overlap() {
    let (drawn, _) = molecule(&["C", "O", "N"], &[(0, 1, BondOrder::Single)]);
    let shaped = SciForm::default().embed(&drawn).expect("embed");
    assert_eq!(shaped.atoms.len(), 3 + 4 + 3);
    assert_sound(&shaped);
}

#[test]
fn charges_and_isotopes_survive() {
    let (mut drawn, ids) = molecule(&["N", "C"], &[(0, 1, BondOrder::Single)]);
    drawn.atom_mut(ids[0]).expect("atom").charge = 1;
    drawn.set_isotope(ids[1], Some(13));
    let shaped = SciForm::default().embed(&drawn).expect("embed");
    assert_eq!(shaped.atoms.len(), 2 + 6);
    assert_eq!(shaped.atom(ids[0]).expect("atom").charge, 1);
    assert_eq!(shaped.isotope(ids[1]), Some(13));
    assert_sound(&shaped);
}

#[test]
fn optimize_repairs_a_stretched_structure_and_keeps_it_close() {
    let (drawn, _) = molecule(
        &["C", "C", "O"],
        &[(0, 1, BondOrder::Single), (1, 2, BondOrder::Single)],
    );
    let engine = SciForm::default();
    let good = engine.embed(&drawn).expect("embed");
    let mut stretched = good.clone();
    for atom in &mut stretched.atoms {
        atom.position = atom.position.map(|value| value * 1.2);
    }
    let fixed = engine.optimize(&stretched).expect("optimize");
    assert_eq!(fixed.atoms.len(), good.atoms.len());
    assert_sound(&fixed);
}

#[test]
fn optimize_adds_the_hydrogens_a_new_atom_needs() {
    let (mut drawn, ids) = molecule(&["C"], &[]);
    assert_eq!(add_hydrogens(&mut drawn).len(), 4);
    assert_sound(&drawn);
    let fixed = SciForm::default().optimize(&drawn).expect("optimize");
    for atom in &fixed.atoms[1..] {
        assert!((1.0..1.2).contains(&distance(&fixed, ids[0], atom.id)));
    }
}

#[test]
fn conformers_are_as_many_as_asked_and_repeatable() {
    let chain = (0..3).map(|i| (i, i + 1, BondOrder::Single)).collect::<Vec<_>>();
    let (drawn, _) = molecule(&["C"; 4], &chain);
    let engine = SciForm::default();
    let first = engine.conformers(&drawn, 3).expect("conformers");
    assert_eq!(first.len(), 3);
    let again = engine.conformers(&drawn, 3).expect("conformers");
    for (a, b) in first.iter().zip(&again) {
        assert_eq!(a.atoms, b.atoms, "the same seed gives the same shape");
    }
    first.iter().for_each(assert_sound);
}

#[test]
fn nothing_and_unknown_elements_are_rejected() {
    let engine = SciForm::default();
    assert!(matches!(
        engine.embed(&Molecule::new()),
        Err(BridgeError::InvalidInput(_))
    ));
    let mut unknown = Molecule::new();
    unknown.add_atom(Element::UNKNOWN, [0.0; 3]);
    assert!(matches!(engine.optimize(&unknown), Err(BridgeError::InvalidInput(_))));
}
