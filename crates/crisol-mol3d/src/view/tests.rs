//! Unit tests.

use super::*;
use crisol_chem_core::{BondOrder, DocumentId, Element};
use egui::Context;

fn scene() -> Mol3dScene {
    let mut document = crisol_chem_core::ChemDocument::new(DocumentId::new(1), "water");
    let oxygen = document
        .molecule
        .add_atom(Element::from_symbol("O").expect("O"), [0.0, 0.0, 0.0]);
    let hydrogen = document
        .molecule
        .add_atom(Element::from_symbol("H").expect("H"), [0.96, 0.0, 0.0]);
    document
        .molecule
        .add_bond(oxygen, hydrogen, BondOrder::Single)
        .expect("bond");
    Mol3dScene::from_molecule(&document.molecule)
}

#[test]
fn the_viewport_paints_without_a_panic() {
    let mut view = Mol3dView::new(scene());
    let context = Context::default();
    let mut output = context.run_ui(egui::RawInput::default(), |ui| {
        view.show(ui);
    });
    output.textures_delta.clear();
}

#[test]
fn a_click_selects_the_picked_atom() {
    let view = Mol3dView::new(scene());
    let viewport = Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(800.0, 600.0));
    let (screen, _) = view
        .camera
        .project(view.scene.atoms[0].position, viewport)
        .expect("project");
    let atom = view.scene.pick(view.camera, viewport, screen);
    assert_eq!(atom, Some(view.scene.atoms[0].id));
}
#[cfg(feature = "gpu")]
#[test]
fn a_completed_gpu_pick_updates_the_selection() {
    let mut view = Mol3dView::new(scene());
    let atom = view.scene.atoms[0].id;
    let context = Context::default();
    view.gpu_pick.schedule(
        egui::pos2(400.0, 300.0),
        egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0)),
        SelectionMode::Replace,
        &context,
    );
    let request = view.gpu_pick.request().expect("pick request");
    *request.result.lock().expect("lock") = Some(Some(crate::gpu::PickTarget::Atom(atom)));
    let mut output = context.run_ui(egui::RawInput::default(), |ui| {
        view.show(ui);
    });
    output.textures_delta.clear();
    assert!(view.selection.atoms().contains(&atom));
}
