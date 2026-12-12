//! Copy and paste through real egui events.

use crisol_chem_core::{BondOrder, BondStereo, DocumentId, to_smiles};
use egui::{Event, Pos2, vec2};

use super::Chem2dEditor;
use crate::document::ChemDocument;
use crate::history::Command;

/// Run one frame and return what the editor put on the clipboard.
fn frame(context: &egui::Context, editor: &mut Chem2dEditor, mut events: Vec<Event>) -> Option<String> {
    // The editor takes keys while the pointer is over it.
    events.insert(0, Event::PointerMoved(egui::pos2(400.0, 300.0)));
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
        events,
        ..Default::default()
    };
    let mut output = context.run_ui(input, |ui| {
        editor.show(ui);
    });
    output.textures_delta.clear();
    output
        .platform_output
        .commands
        .into_iter()
        .find_map(|command| match command {
            egui::OutputCommand::CopyText(text) => Some(text),
            _ => None,
        })
}

fn editor_with(smiles: &str) -> (egui::Context, Chem2dEditor) {
    let context = egui::Context::default();
    let mut editor = Chem2dEditor::new(ChemDocument::new(DocumentId::new(5), "clipboard"));
    editor.insert_smiles(smiles, [0.0, 0.0]).expect("smiles");
    editor.select_all();
    frame(&context, &mut editor, Vec::new());
    (context, editor)
}

#[test]
fn a_copy_pastes_back_as_it_was_drawn_beside_the_original() {
    let (context, mut editor) = editor_with("[13CH3][C@H](N)O");
    let original = editor.document.molecule.clone();
    let copied = frame(&context, &mut editor, vec![Event::Copy]).expect("copied");
    assert!(copied.contains("13C") && copied.contains('@'), "{copied}");

    frame(&context, &mut editor, vec![Event::Paste(copied)]);
    let pasted = &editor.document.molecule;
    assert_eq!(pasted.atoms.len(), 2 * original.atoms.len());
    let (old, new) = pasted.atoms.split_at(original.atoms.len());
    let shift = [0, 1].map(|axis| new[0].position[axis] - old[0].position[axis]);
    assert!(shift[0].hypot(shift[1]) > 0.5, "the copy is not on top of the original");
    for (a, b) in old.iter().zip(new) {
        let moved = [0, 1].map(|axis| b.position[axis] - a.position[axis] - shift[axis]);
        assert!(moved[0].hypot(moved[1]) < 1e-9, "the copy kept its shape");
        assert_eq!(pasted.isotope(b.id), pasted.isotope(a.id));
    }
    let wedges = |stereo| pasted.bonds.iter().filter(|bond| bond.stereo == stereo).count();
    assert_eq!((wedges(BondStereo::Wedge) + wedges(BondStereo::Hash)) % 2, 0);
    assert_eq!(
        editor.selection.atoms().len(),
        original.atoms.len(),
        "the copy is selected"
    );

    editor.undo();
    assert_eq!(editor.document.molecule.atoms.len(), original.atoms.len());
}

#[test]
fn cut_empties_the_selection_and_paste_restores_it() {
    let (context, mut editor) = editor_with("C=CO");
    let before = to_smiles(&editor.document.molecule);
    let copied = frame(&context, &mut editor, vec![Event::Cut]).expect("copied");
    assert!(editor.document.molecule.atoms.is_empty());
    frame(&context, &mut editor, vec![Event::Paste(copied)]);
    assert_eq!(to_smiles(&editor.document.molecule), before);
    assert!(
        editor
            .document
            .molecule
            .bonds
            .iter()
            .any(|bond| bond.order == BondOrder::Double)
    );
}

#[test]
fn nothing_selected_copies_nothing() {
    let (context, mut editor) = editor_with("CC");
    editor.selection.clear();
    assert_eq!(frame(&context, &mut editor, vec![Event::Copy]), None);
}

#[test]
fn an_isotope_is_set_and_checked_through_the_history() {
    let (_, mut editor) = editor_with("C");
    let atom = editor.document.molecule.atoms[0].id;
    let element = editor.document.molecule.atoms[0].element;
    let set = |isotope| Command::SetAtomIdentity {
        atom,
        element,
        charge: 0,
        label: None,
        isotope,
    };
    editor.execute(&set(Some(13))).expect("carbon-13");
    assert_eq!(editor.document.molecule.isotope(atom), Some(13));
    assert!(editor.execute(&set(Some(1000))).is_err());
    assert_eq!(editor.document.molecule.isotope(atom), Some(13));
    editor.undo();
    assert_eq!(editor.document.molecule.isotope(atom), None);
}
