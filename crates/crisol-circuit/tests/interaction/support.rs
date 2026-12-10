//! Helpers shared by the interaction parity tests.
#![allow(dead_code)]

use crisol_circuit::layout::build_layout;
use crisol_circuit::ui::{CircuitEditorUi, world_to_screen};
use egui::{Pos2, Rect};
use egui_kittest::Harness;

pub fn run_ui_frame<'a>(app: &'a mut CircuitEditorUi, size: [f32; 2]) -> Harness<'a, ()> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(size[0], size[1]))
        .with_pixels_per_point(1.0)
        .build_ui(move |ui| {
            app.show(ui);
        });
    harness.run();
    harness
}

pub fn node_screen_center(app: &CircuitEditorUi, canvas_rect: Rect, element_id: &str) -> Option<Pos2> {
    let graph = build_layout(app.editor.ast());
    let node = graph
        .nodes()
        .iter()
        .find(|n| n.element_name().as_deref() == Some(element_id))?;
    Some(world_to_screen(
        canvas_rect,
        app.editor.viewport(),
        node.visual_x + node.width * 0.5,
        node.visual_y + node.height * 0.5,
    ))
}
