//! Drawing with the mouse and the keyboard.
#![allow(missing_docs, clippy::unwrap_used)]

use crisol_chem2d::properties::valence_issues;
use crisol_chem2d::{BondOrder, BondStereo, Chem2dEditor, ChemDocument, DocumentId, EditorTool, RingTemplate};
use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2, vec2};

struct Desk {
    context: egui::Context,
    editor: Chem2dEditor,
}

impl Desk {
    fn with(smiles: &str) -> Self {
        let mut editor = Chem2dEditor::new(ChemDocument::new(DocumentId::new(1), "desk"));
        if !smiles.is_empty() {
            editor.insert_smiles(smiles, [0.0, 0.0]).unwrap();
        }
        editor.selection.clear();
        let mut desk = Self {
            context: egui::Context::default(),
            editor,
        };
        desk.frame(Vec::new());
        desk
    }

    fn frame(&mut self, events: Vec<Event>) {
        let input = RawInput {
            screen_rect: Some(self.screen()),
            events,
            ..Default::default()
        };
        let editor = &mut self.editor;
        let mut output = self.context.run_ui(input, |ui| {
            editor.show(ui);
        });
        // Nothing here uploads the font texture.
        output.textures_delta.clear();
    }

    fn screen(&self) -> Rect {
        Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))
    }

    fn click(&mut self, at: Pos2) {
        self.frame(vec![Event::PointerMoved(at)]);
        for pressed in [true, false] {
            self.frame(vec![Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::default(),
            }]);
        }
    }

    fn key(&mut self, key: Key, text: Option<&str>) {
        let mut events = vec![Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::default(),
        }];
        events.extend(text.map(|text| Event::Text(text.to_owned())));
        self.frame(events);
    }

    /// The middle of the bond between two atoms, on screen.
    fn bond(&self, a: usize, b: usize) -> Pos2 {
        let atoms = &self.editor.document.molecule.atoms;
        let middle = [0, 1].map(|axis| f64::midpoint(atoms[a].position[axis], atoms[b].position[axis]));
        self.editor.camera.world_to_screen(middle, self.screen())
    }
}

#[test]
fn a_ring_on_a_bond_is_fused_to_it() {
    let mut desk = Desk::with("c1ccccc1");
    desk.editor.tool = EditorTool::AddRing(RingTemplate::Benzene);
    let bond = desk.bond(0, 1);
    desk.click(bond);
    let molecule = &desk.editor.document.molecule;
    assert_eq!((molecule.atoms.len(), molecule.bonds.len()), (10, 11));
    assert_eq!(molecule.aromatic_rings().len(), 2);
    assert_eq!(desk.editor.properties().formula, "C10H8");
    desk.editor.undo();
    assert_eq!(desk.editor.document.molecule.atoms.len(), 6);
}

#[test]
fn a_ring_closes_the_bay_between_two_others() {
    // Phenanthrene and a benzene in its bay make pyrene.
    let mut desk = Desk::with("c1ccc2c(c1)ccc1ccccc12");
    let molecule = &desk.editor.document.molecule;
    let at = |id| molecule.position_2d(id).unwrap();
    // The bond between the two outer rings that has the bay on one side.
    let bay = molecule
        .bonds
        .iter()
        .find(|bond| {
            molecule.neighbors(bond.a).len() == 3 && molecule.neighbors(bond.b).len() == 3 && {
                let rings = molecule.rings();
                rings.iter().filter(|ring| ring.bonds.contains(&bond.id)).count() == 1
            }
        })
        .unwrap();
    let (a, b) = (at(bay.a), at(bay.b));
    let middle = [0, 1].map(|axis| f64::midpoint(a[axis], b[axis]));
    let screen = desk.editor.camera.world_to_screen(middle, desk.screen());
    desk.editor.tool = EditorTool::AddRing(RingTemplate::Benzene);
    desk.click(screen);
    assert_eq!(desk.editor.document.molecule.atoms.len(), 16);
    assert_eq!(desk.editor.properties().formula, "C16H10");
}

#[test]
fn every_ring_fuses_to_every_kind_of_bond_without_breaking_a_valence() {
    for smiles in ["CC", "C=C", "C1=CC=CC=C1", "c1ccccc1", "C1CCCCC1"] {
        for template in RingTemplate::ALL {
            let mut desk = Desk::with(smiles);
            desk.editor.tool = EditorTool::AddRing(template);
            let bond = desk.bond(0, 1);
            desk.click(bond);
            let molecule = &desk.editor.document.molecule;
            assert!(molecule.rings().len() > Desk::with(smiles).editor.document.molecule.rings().len());
            assert!(valence_issues(molecule).is_empty(), "{template:?} on {smiles}");
        }
    }
}

#[test]
fn typing_an_element_does_not_change_the_bond_tool() {
    let mut desk = Desk::with("");
    desk.editor.tool = EditorTool::AddBond;
    desk.frame(vec![Event::PointerMoved(pos2(400.0, 300.0))]);
    desk.key(Key::H, Some("h"));
    assert_eq!(desk.editor.bond_stereo, BondStereo::None);
    assert_eq!(desk.editor.draw_element.symbol(), "H");
}

#[test]
fn the_wedge_tool_wedges_a_drawn_bond_and_turns_it_around() {
    let mut desk = Desk::with("CC");
    desk.editor.tool = EditorTool::AddBond;
    desk.editor.bond_stereo = BondStereo::Wedge;
    let middle = desk.bond(0, 1);
    desk.click(middle);
    let bond = desk.editor.document.molecule.bonds[0].clone();
    assert_eq!((bond.order, bond.stereo), (BondOrder::Single, BondStereo::Wedge));
    desk.click(middle);
    let turned = desk.editor.document.molecule.bonds[0].clone();
    assert_eq!((turned.stereo, turned.a, turned.b), (BondStereo::Wedge, bond.b, bond.a));
    // A double bond has no wedge.
    desk.editor.bond_stereo = BondStereo::None;
    desk.editor.bond_order = BondOrder::Double;
    desk.click(middle);
    let double = &desk.editor.document.molecule.bonds[0];
    assert_eq!((double.order, double.stereo), (BondOrder::Double, BondStereo::None));
}

#[test]
fn space_turns_the_selection_and_draws_nothing() {
    let mut desk = Desk::with("CC");
    desk.editor.tool = EditorTool::AddAtom(crisol_chem2d::Element::from_symbol("O").unwrap());
    desk.click(pos2(100.0, 100.0));
    assert_eq!(desk.editor.document.molecule.atoms.len(), 3);
    desk.frame(vec![Event::PointerMoved(pos2(200.0, 100.0))]);
    desk.key(Key::Space, Some(" "));
    desk.key(Key::Enter, None);
    assert_eq!(desk.editor.document.molecule.atoms.len(), 3);
}
