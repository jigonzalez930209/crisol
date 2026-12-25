//! A drawing and a 3D builder kept in step by `StructureLink`.

use std::sync::Arc;

use crisol_chem_core::stereo::{clockwise, has_wedge, same_side};
use crisol_chem_core::{DocumentId, Element, SciFormBridge};
use crisol_chem2d::{Chem2dEditor, ChemDocument, LinkUpdate, StructureLink};
use crisol_mol3d::Mol3dBuilder;
use crisol_sciform::SciForm;

struct Studio {
    editor: Chem2dEditor,
    builder: Mol3dBuilder,
    link: StructureLink,
}

impl Studio {
    fn new() -> Self {
        Self {
            editor: Chem2dEditor::new(ChemDocument::new(DocumentId::new(1), "linked")),
            builder: Mol3dBuilder::new(Default::default()).with_engine(Arc::new(SciForm::default())),
            link: StructureLink::new(),
        }
    }

    /// One turn of an application's frame.
    fn sync(&mut self) -> bool {
        let update = self
            .link
            .sync(
                &mut self.editor,
                self.builder.molecule(),
                self.builder.revision(),
                &SciForm::default() as &dyn SciFormBridge,
            )
            .expect("sync");
        let LinkUpdate::Model(model) = update else {
            return false;
        };
        self.builder.set_molecule(model);
        self.link.model_shown(self.builder.revision());
        true
    }

    fn drawn(&self, symbol: &str) -> usize {
        self.editor
            .document
            .molecule
            .atoms
            .iter()
            .filter(|atom| atom.element.symbol() == symbol)
            .count()
    }
}

#[test]
fn drawing_builds_the_model_and_moving_atoms_leaves_it_alone() {
    let mut studio = Studio::new();
    studio.editor.insert_smiles("CCO", [0.0, 0.0]).expect("smiles");
    assert!(studio.sync());
    assert_eq!(studio.builder.molecule().atoms.len(), 9);
    assert!(!studio.sync(), "nothing changed, so nothing is rebuilt");

    studio.editor.select_all();
    studio.editor.nudge_selection([1.0, 0.0]).expect("nudge");
    let revision = studio.builder.revision();
    assert!(!studio.sync());
    assert_eq!(studio.builder.revision(), revision);
}

#[test]
fn an_edit_in_3d_reaches_the_drawing_and_keeps_its_layout() {
    let mut studio = Studio::new();
    studio.editor.insert_smiles("CCO", [0.0, 0.0]).expect("smiles");
    studio.sync();
    let before = studio.editor.document.molecule.clone();
    let oxygen = before.atoms.iter().find(|a| a.element.symbol() == "O").expect("O").id;

    studio.builder.element = Element::from_symbol("N").expect("N");
    assert!(studio.builder.set_element(oxygen));
    assert!(!studio.sync(), "a change in 3D does not come back as a rebuild");
    assert_eq!((studio.drawn("N"), studio.drawn("O"), studio.drawn("H")), (1, 0, 0));
    for atom in &before.atoms {
        let now = studio.editor.document.molecule.atom(atom.id).expect("same id");
        assert_eq!(now.position, atom.position, "the drawing did not jump");
    }
    studio.editor.undo();
    assert_eq!(studio.drawn("O"), 1, "one undo in the drawing");
    assert!(studio.sync(), "and the model follows the drawing again");

    let carbon = before.atoms[0].id;
    studio.builder.element = Element::from_symbol("C").expect("C");
    studio.builder.attach(carbon, None).expect("methyl");
    studio.sync();
    assert_eq!(studio.drawn("C"), 3);
}

#[test]
fn stereochemistry_drawn_back_from_3d_matches_the_model() {
    for smiles in [
        "C[C@H](N)C(=O)O",
        "C[C@@H](N)C(=O)O",
        "F[C@](Cl)(Br)I",
        "C[C@@H](O)[C@H](O)C",
        "C/C=C\\C",
        "C/C=C/C",
    ] {
        let mut studio = Studio::new();
        studio.editor.insert_smiles(smiles, [0.0, 0.0]).expect("smiles");
        studio.sync();
        // Start again from a blank drawing, so that only the model knows the answer.
        let model = studio.builder.molecule().clone();
        let drawn = crisol_chem2d::flatten(&model, &Default::default());
        let mut checked = 0;
        for atom in drawn.atoms.iter().filter(|atom| has_wedge(&drawn, atom.id)) {
            let neighbours = model.neighbors(atom.id);
            let order = neighbours
                .iter()
                .map(|id| drawn.atom(*id).map(|_| *id))
                .collect::<Vec<_>>();
            let order: [_; 4] = order.try_into().expect("four neighbours");
            assert_eq!(
                clockwise(&drawn, atom.id, &order),
                clockwise(&model, atom.id, &order),
                "{smiles}"
            );
            checked += 1;
        }
        if smiles.contains('@') {
            assert_eq!(
                checked,
                smiles.matches("@H").count() + smiles.matches("@](").count(),
                "{smiles}"
            );
        } else {
            let carbons = drawn.atoms.iter().map(|atom| atom.id).collect::<Vec<_>>();
            let [a, b, c, d] = carbons[..] else { panic!("butene") };
            assert_eq!(same_side(&drawn, b, c, a, d), same_side(&model, b, c, a, d), "{smiles}");
            assert!(same_side(&drawn, b, c, a, d).is_some());
        }
    }
}

#[test]
fn a_double_bond_in_a_ring_is_drawn_back_from_3d_as_it_is() {
    for (smiles, label) in [("C1CCCC/C=C/CCCCC1", "E"), ("C1CCCC/C=C\\CCCCC1", "Z")] {
        let mut studio = Studio::new();
        studio.editor.insert_smiles(smiles, [0.0, 0.0]).expect("smiles");
        studio.sync();
        let drawn = crisol_chem2d::flatten(studio.builder.molecule(), &Default::default());
        let labels = crisol_chem2d::stereo_descriptors(&drawn);
        let labels = labels.iter().map(|entry| entry.label.as_str()).collect::<Vec<_>>();
        assert_eq!(labels, [label], "{smiles}");
    }
}
