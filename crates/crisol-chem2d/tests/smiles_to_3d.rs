//! SMILES read by the editor, shaped in 3D by `crisol-sciform`.

use crisol_chem_core::stereo::{clockwise, has_wedge, same_side};
use crisol_chem_core::{AtomId, Molecule};
use crisol_chem2d::parse_smiles;
use crisol_sciform::SciForm;

/// `(name, SMILES, atoms with hydrogens)`.
const CORPUS: [(&str, &str, usize); 20] = [
    ("methane", "C", 5),
    ("water", "O", 3),
    ("ethene", "C=C", 6),
    ("ethyne", "C#C", 4),
    ("acetate", "CC(=O)[O-]", 7),
    ("ammonium", "[NH4+]", 5),
    ("nitromethane", "C[N+](=O)[O-]", 7),
    ("dimethyl sulfoxide", "CS(=O)C", 10),
    ("sulfuric acid", "OS(=O)(=O)O", 7),
    ("phosphate", "OP(=O)(O)O", 8),
    ("cyclohexane", "C1CCCCC1", 18),
    ("benzene", "c1ccccc1", 12),
    ("pyridine", "c1ccncc1", 11),
    ("pyrrole", "c1cc[nH]c1", 10),
    ("furan", "c1ccoc1", 9),
    ("thiophene", "c1ccsc1", 9),
    ("naphthalene", "c1ccc2ccccc2c1", 18),
    ("caffeine", "Cn1cnc2c1c(=O)n(C)c(=O)n2C", 24),
    ("aspirin", "CC(=O)Oc1ccccc1C(=O)O", 21),
    ("glycine zwitterion", "[NH3+]CC(=O)[O-]", 10),
];

#[test]
fn every_molecule_of_the_corpus_gets_a_sound_shape() {
    let mut problems = Vec::new();
    for (name, smiles, atoms) in CORPUS {
        let drawn = parse_smiles(smiles).expect("parse").to_molecule().into_core();
        match SciForm::default().embed(&drawn) {
            Err(error) => problems.push(format!("{name}: {error}")),
            Ok(shaped) => {
                if shaped.atoms.len() != atoms {
                    problems.push(format!("{name}: {} atoms, not {atoms}", shaped.atoms.len()));
                }
                for bond in &shaped.bonds {
                    let a = shaped.atom(bond.a).expect("atom").position;
                    let b = shaped.atom(bond.b).expect("atom").position;
                    let length = (0..3).map(|axis| (a[axis] - b[axis]).powi(2)).sum::<f64>().sqrt();
                    if !(0.85..1.95).contains(&length) {
                        problems.push(format!("{name}: a bond of {length:.2} Å"));
                        break;
                    }
                }
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// The chirality at `center`, with its neighbours taken in the order of the drawing.
fn chirality(molecule: &Molecule, center: AtomId, order: &[Option<AtomId>; 4]) -> bool {
    clockwise(molecule, center, order).expect("a chiral centre")
}

#[test]
fn every_wedge_keeps_its_chirality_in_3d() {
    for smiles in [
        "C[C@H](N)C(=O)O",
        "C[C@@H](N)C(=O)O",
        "F[C@](Cl)(Br)I",
        "F[C@@](Cl)(Br)I",
        "C[C@@H](O)[C@H](O)C",
        "C[C@H](Cl)CC",
        "O[C@H]1CCC[C@@H]1C",
    ] {
        let drawn = parse_smiles(smiles).expect("parse").to_molecule().into_core();
        let shaped = SciForm::default().embed(&drawn).expect("embed");
        let mut centers = 0;
        for atom in drawn.atoms.iter().filter(|atom| has_wedge(&drawn, atom.id)) {
            let mut order: Vec<_> = drawn.neighbors(atom.id).into_iter().map(Some).collect();
            // The hydrogen of the brackets is implied.
            order.resize(4, None);
            let order: [_; 4] = order.try_into().expect("four neighbours");
            let flat = chirality(&drawn, atom.id, &order);
            assert_eq!(flat, chirality(&shaped, atom.id, &order), "{smiles}");
            centers += 1;
        }
        assert!(centers > 0, "{smiles} drew no wedge");
    }
}

#[test]
fn cis_and_trans_stay_apart_in_3d() {
    for (smiles, together) in [("C/C=C\\C", true), ("C/C=C/C", false)] {
        let drawn = parse_smiles(smiles).expect("parse").to_molecule().into_core();
        let shaped = SciForm::default().embed(&drawn).expect("embed");
        let carbons = drawn
            .atoms
            .iter()
            .filter(|atom| atom.element.symbol() == "C")
            .map(|atom| atom.id)
            .collect::<Vec<_>>();
        let [first, second, third, fourth] = carbons[..] else {
            panic!("butene has four carbons");
        };
        assert_eq!(
            same_side(&shaped, second, third, first, fourth),
            Some(together),
            "{smiles}"
        );
    }
}
