//! Things a person does with the editor: typing values, inserting on a wire, exporting.
#![cfg(feature = "egui")]
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use crisol_circuit::layout::build_layout;
use crisol_circuit::ui::{CircuitEditorUi, EditorPreset, PickerTargetMode, world_to_screen};
use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

fn harness(preset: EditorPreset, dsl: &str, width: f32) -> Harness<'static, CircuitEditorUi> {
    let mut harness = Harness::builder()
        .with_size(vec2(width, 700.0))
        .with_pixels_per_point(1.0)
        .build_ui_state(
            |ui, app: &mut CircuitEditorUi| app.show(ui),
            CircuitEditorUi::new(preset, Some(dsl)),
        );
    harness.run();
    harness
}

fn click(harness: &mut Harness<'_, CircuitEditorUi>, position: Pos2) {
    harness.event(Event::PointerMoved(position));
    harness.run();
    for pressed in [true, false] {
        harness.event(Event::PointerButton {
            pos: position,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        harness.run();
    }
}

fn resistance(app: &CircuitEditorUi) -> f64 {
    app.editor.ast().elements()[0].params.as_ref().unwrap()[0]
}

/// The value was parsed and printed again after every key, so `1.5` became `15`.
#[test]
fn a_parameter_can_be_typed_with_decimals_and_exponents() {
    for (text, expected) in [("1.5", 1.5), ("2.05", 2.05), ("4e-3", 4.0e-3), ("1500", 1500.0)] {
        let mut harness = harness(EditorPreset::Extended, "R1{10}", 1200.0);
        let field = harness
            .get_all_by_role(egui::accesskit::Role::TextInput)
            .find(|node| node.accesskit_node().value().as_deref() == Some("10"))
            .expect("the resistance field")
            .rect()
            .center();
        click(&mut harness, field);
        harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
        harness.run();
        for character in text.chars() {
            harness.event(Event::Text(character.to_string()));
            harness.run();
        }
        harness.key_press(Key::Enter);
        harness.run();
        assert!(
            (resistance(harness.state()) - expected).abs() < 1.0e-12,
            "{text}: {}",
            resistance(harness.state())
        );
        harness.state_mut().editor.undo();
        assert_eq!(resistance(harness.state()), 10.0, "one undo takes back the whole value");
    }
}

/// The wire that joins two parallel groups belongs to the second one, not to the end of
/// the circuit.
#[test]
fn an_element_dropped_on_a_wire_goes_there() {
    let mut harness = harness(EditorPreset::Lite, "p(R1,C1)-p(R2,C2)-R3", 1200.0);
    let wire = {
        let app = harness.state();
        let graph = build_layout(app.editor.ast());
        let wire = graph
            .connections
            .iter()
            .find(|wire| {
                [&wire.from_node_id, &wire.to_node_id]
                    .iter()
                    .all(|id| graph.node(id).unwrap().element_name().is_none())
            })
            .expect("a wire between two junctions");
        let hub = |id: &str| graph.junction_hub(graph.node(id).unwrap());
        let (from, to) = (hub(&wire.from_node_id), hub(&wire.to_node_id));
        ((from.x + to.x) * 0.5, from.y)
    };
    let rect = Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 700.0));
    let position = world_to_screen(rect, harness.state().editor.viewport(), wire.0, wire.1);
    click(&mut harness, position);
    let picker = harness.state().element_picker.clone().expect("picker");
    assert_eq!(picker.mode, PickerTargetMode::BeforeParallel);
    harness.state_mut().editor.insert_adjacent_to_parallel(
        &picker.branch_members,
        crisol_circuit::domain::ElementKind::Inductor,
        false,
    );
    assert_eq!(harness.state().editor.value(), "p(R1,C1)-L0{0.001}-p(R2,C2)-R3");
}

/// Two editors, or an editor beside a list: a key acts on the one last clicked.
#[test]
fn keys_do_not_reach_an_editor_that_is_not_in_use() {
    let mut harness = Harness::builder().with_size(vec2(800.0, 300.0)).build_ui_state(
        |ui, apps: &mut [CircuitEditorUi; 2]| {
            ui.columns(2, |columns| {
                for (index, (ui, app)) in columns.iter_mut().zip(apps).enumerate() {
                    ui.push_id(index, |ui| app.show(ui));
                }
            });
        },
        ["R1-C1", "R2-C2"].map(|dsl| CircuitEditorUi::new(EditorPreset::Minimal, Some(dsl))),
    );
    harness.run();
    for app in harness.state_mut() {
        let id = app.editor.element_ids().first().cloned().unwrap();
        app.editor.select(&id);
    }
    for pressed in [true, false] {
        harness.event(Event::PointerMoved(pos2(790.0, 290.0)));
        harness.event(Event::PointerButton {
            pos: pos2(790.0, 290.0),
            button: PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        harness.run();
    }
    harness.key_press(Key::Delete);
    harness.run();
    assert_eq!(harness.state()[0].editor.value(), "R1-C1");
    assert_eq!(harness.state()[1].editor.value(), "C2");
}

/// The page behind the canvas must not scroll while the circuit zooms.
#[test]
fn the_wheel_zooms_the_canvas_and_not_the_page() {
    let mut harness = Harness::builder().with_size(vec2(500.0, 400.0)).build_ui_state(
        |ui, state: &mut (CircuitEditorUi, f32)| {
            let output = egui::ScrollArea::vertical().show(ui, |ui| {
                ui.allocate_ui(vec2(480.0, 300.0), |ui| state.0.show(ui));
                ui.add_space(2000.0);
            });
            state.1 = output.state.clamped_offset().y;
        },
        (CircuitEditorUi::new(EditorPreset::Minimal, Some("R1-C1")), 0.0),
    );
    harness.run();
    let zoom = harness.state().0.editor.viewport().zoom;
    harness.event(Event::PointerMoved(pos2(200.0, 150.0)));
    harness.run();
    harness.event(Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: vec2(0.0, -2.0),
        phase: egui::TouchPhase::Move,
        modifiers: Modifiers::NONE,
        source: egui::MouseWheelSource::Wheel,
    });
    for _ in 0..20 {
        harness.step();
    }
    assert!(harness.state().0.editor.viewport().zoom < zoom);
    assert_eq!(harness.state().1, 0.0);
    let zoom = harness.state().0.editor.viewport().zoom;
    harness.event(Event::Zoom(1.5));
    harness.run();
    assert!(
        harness.state().0.editor.viewport().zoom > zoom * 1.2,
        "a pinch zooms too"
    );
}

/// Every panel control was laid out in one row that ran out of the window.
#[test]
fn the_side_panel_fits_in_the_window() {
    use crisol_circuit::ui::SidebarTab;
    for tab in [SidebarTab::Dsl, SidebarTab::Export] {
        let mut harness = harness(EditorPreset::Extended, "R0{10}-p(R1{100},C1{1e-5})", 1200.0);
        harness.state_mut().sidebar_tab = tab;
        harness.run();
        for role in [egui::accesskit::Role::Button, egui::accesskit::Role::MultilineTextInput] {
            for node in harness.get_all_by_role(role) {
                assert!(node.rect().right() <= 1200.0, "{node:?}");
            }
        }
    }
}

/// The value on screen was the one from before the undo, and leaving the field put it back.
#[test]
fn the_floating_toolbar_follows_an_undo() {
    let mut harness = harness(EditorPreset::Lite, "R1{10}", 900.0);
    harness.state_mut().editor.select("R1");
    harness.run();
    harness.state_mut().editor.edit_params("R1", &[25.0], false);
    harness.run();
    assert_eq!(harness.state().inline_params_drafts, ["25"]);
    harness.state_mut().editor.undo();
    harness.run();
    assert_eq!(harness.state().inline_params_drafts, ["10"]);
}
