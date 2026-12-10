//! Interaction and preset parity tests for `CircuitEditorUi`.
#![cfg(feature = "egui")]
#![allow(missing_docs)]

use crisol_circuit::ui::{CircuitEditorUi, EditorPreset, PluginFlags};
use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, Vec2};
use egui_kittest::Harness;

#[path = "interaction/support.rs"]
mod support;
use support::*;

#[test]
fn preset_flags_match_reference() {
    let min = PluginFlags::for_preset(EditorPreset::Minimal);
    assert!(min.pan_zoom && min.selection && min.keyboard);
    assert!(!min.element_picker && !min.context_menu && !min.floating_toolbar && !min.toolbar);
    assert!(!min.has_sidebar());

    let lite = PluginFlags::for_preset(EditorPreset::Lite);
    assert!(lite.element_picker && lite.context_menu && lite.floating_toolbar && lite.param_editor);
    assert!(!lite.toolbar && !lite.grid_view && !lite.has_sidebar());

    let ext = PluginFlags::for_preset(EditorPreset::Extended);
    assert!(ext.toolbar && ext.grid_view && ext.dsl_panel && ext.diagnostics_panel && ext.export_panel);
    assert!(ext.has_sidebar());
}

#[test]
fn minimal_preset_click_selection_pan_zoom_and_keyboard() {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(800.0, 600.0))
        .with_pixels_per_point(1.0)
        .build_ui_state(
            |ui, app: &mut CircuitEditorUi| {
                app.show(ui);
            },
            CircuitEditorUi::new(EditorPreset::Minimal, Some("R0{10}-p(R1{100},C1{1e-5})")),
        );
    harness.run();

    let canvas_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0));
    let Some(r1_pos) = node_screen_center(harness.state(), canvas_rect, "R1") else {
        unreachable!("R1 must exist in layout");
    };

    harness.input_mut().events.push(Event::PointerMoved(r1_pos));
    harness.input_mut().events.push(Event::PointerButton {
        pos: r1_pos,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    harness.input_mut().events.push(Event::PointerButton {
        pos: r1_pos,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    harness.run();
    assert_eq!(harness.state().editor.selected_id(), Some("R1"));

    // Keyboard Delete removes R1, Ctrl+Z restores it, Ctrl+Y redoes deletion.
    harness.input_mut().events.push(Event::Key {
        key: Key::Delete,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    harness.run();
    assert!(!harness.state().editor.element_ids().iter().any(|id| id == "R1"));

    harness.key_press_modifiers(Modifiers::CTRL, Key::Z);
    harness.run();
    assert!(harness.state().editor.element_ids().iter().any(|id| id == "R1"));

    harness.key_press_modifiers(Modifiers::CTRL, Key::Y);
    harness.run();
    assert!(!harness.state().editor.element_ids().iter().any(|id| id == "R1"));
}

#[test]
fn minimal_preset_scroll_zoom_and_pan_drag() {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(800.0, 600.0))
        .with_pixels_per_point(1.0)
        .build_ui_state(
            |ui, app: &mut CircuitEditorUi| {
                app.show(ui);
            },
            CircuitEditorUi::new(EditorPreset::Minimal, Some("R0-C1")),
        );
    harness.run();

    let zoom_before = harness.state().editor.viewport().zoom;
    let center = Pos2::new(400.0, 300.0);
    harness.input_mut().events.push(Event::PointerMoved(center));
    harness.input_mut().events.push(Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: Vec2::new(0.0, 50.0),
        phase: egui::TouchPhase::Move,
        modifiers: Modifiers::NONE,
        source: egui::MouseWheelSource::Wheel,
    });
    harness.run();
    let zoom_after = harness.state().editor.viewport().zoom;
    assert!(
        zoom_after > zoom_before,
        "expected zoom in: {zoom_before} -> {zoom_after}"
    );

    let pan_before = harness.state().editor.viewport().pan_x;
    harness
        .input_mut()
        .events
        .push(Event::PointerMoved(Pos2::new(100.0, 100.0)));
    harness.input_mut().events.push(Event::PointerButton {
        pos: Pos2::new(100.0, 100.0),
        button: PointerButton::Middle,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    harness.run();
    harness
        .input_mut()
        .events
        .push(Event::PointerMoved(Pos2::new(160.0, 120.0)));
    harness.run();
    harness.input_mut().events.push(Event::PointerButton {
        pos: Pos2::new(160.0, 120.0),
        button: PointerButton::Middle,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    harness.run();
    let pan_after = harness.state().editor.viewport().pan_x;
    assert!((pan_after - pan_before).abs() > 1.0, "expected pan delta");
}

#[test]
fn extended_preset_renders_toolbar_and_sidebar() {
    let mut app = CircuitEditorUi::new(EditorPreset::Extended, Some("R0{10}-p(R1{100},C1{1e-5})"));
    let harness = run_ui_frame(&mut app, [1100.0, 700.0]);
    drop(harness);
    assert!(app.sidebar_open);
    assert_eq!(app.editor.element_ids(), vec!["R0", "R1", "C1"]);
}

#[test]
fn lite_preset_inline_param_edit_and_controlled_zoom() {
    use egui_kittest::kittest::Queryable;

    let mut harness = Harness::builder()
        .with_size(egui::vec2(900.0, 650.0))
        .with_pixels_per_point(1.0)
        .build_ui_state(
            |ui, app: &mut CircuitEditorUi| {
                app.show(ui);
            },
            CircuitEditorUi::new(EditorPreset::Lite, Some("R0{10}-C1{1e-5}")),
        );
    harness.run();

    // Verify a single wheel notch zooms by a controlled factor (< 1.2x).
    let zoom_before = harness.state().editor.viewport().zoom;
    let center = Pos2::new(450.0, 325.0);
    harness.input_mut().events.push(Event::PointerMoved(center));
    harness.input_mut().events.push(Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: Vec2::new(0.0, 1.0),
        phase: egui::TouchPhase::Move,
        modifiers: Modifiers::NONE,
        source: egui::MouseWheelSource::Wheel,
    });
    harness.run();
    let zoom_after = harness.state().editor.viewport().zoom;
    let ratio = zoom_after / zoom_before;
    assert!((ratio - 1.08).abs() < 0.01, "expected 1.08x zoom, got {ratio:.4}x");

    // Select R0 and edit its inline parameter R directly in the floating panel.
    harness.state_mut().editor.select("R0");
    harness.run();
    assert_eq!(harness.state().inline_params_target.as_deref(), Some("R0"));

    if let Some(node) = harness.get_all_by_label("R").last() {
        node.click();
    }
    harness.run();
    harness.key_press(Key::End);
    harness.run();
    harness.key_press(Key::Backspace);
    harness.key_press(Key::Backspace);
    harness.run();
    harness.input_mut().events.push(Event::Text("250".to_owned()));
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();

    let elems = harness.state().editor.ast().elements();
    let r0_param = elems
        .first()
        .and_then(|e| e.params.as_ref())
        .and_then(|p| p.first())
        .copied();
    assert_eq!(r0_param, Some(250.0));
}

#[test]
fn element_picker_replace_and_move_left_right() {
    use crisol_circuit::ui::{ElementPickerState, PickerTargetMode};
    use egui_kittest::kittest::Queryable;

    let mut harness = Harness::builder()
        .with_size(egui::vec2(900.0, 650.0))
        .with_pixels_per_point(1.0)
        .build_ui_state(
            |ui, app: &mut CircuitEditorUi| {
                app.show(ui);
            },
            CircuitEditorUi::new(EditorPreset::Lite, Some("R0{10}-C1{1e-5}")),
        );
    harness.run();

    harness.state_mut().editor.select("R0");
    harness.state_mut().element_picker = Some(ElementPickerState {
        anchor: Pos2::new(120.0, 120.0),
        target_id: Some("R0".to_owned()),
        branch_members: Vec::new(),
        mode: PickerTargetMode::Replace,
    });
    harness.run();

    // Pick "L" in the 4-column no-scroll element picker.
    harness.get_by_label("Inductor").click();
    harness.run();

    let ids = harness.state().editor.element_ids();
    assert_eq!(ids, vec!["L0", "C1"]);

    // Move L0 right -> C1, L0.
    harness.state_mut().editor.select("L0");
    harness.run();
    harness.key_press(Key::ArrowRight);
    harness.run();
    assert_eq!(harness.state().editor.element_ids(), vec!["C1", "L0"]);
}

#[test]
fn toolbar_all_buttons_work() {
    use crisol_circuit::domain::ElementKind;
    use crisol_circuit::editor::InsertMode;
    use crisol_circuit::render::{SymbolColorMode, ThemeMode};
    use egui_kittest::kittest::Queryable;

    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 760.0))
        .with_pixels_per_point(1.0)
        .build_ui_state(
            |ui, app: &mut CircuitEditorUi| {
                app.show(ui);
            },
            CircuitEditorUi::new(EditorPreset::Extended, Some("R0{10}")),
        );
    harness.run();

    // Mode buttons: Parallel and Series.
    harness.get_by_label("Parallel").click();
    harness.run();
    assert_eq!(harness.state().editor.insert_mode(), InsertMode::Parallel);

    harness.get_by_label("Series").click();
    harness.run();
    assert_eq!(harness.state().editor.insert_mode(), InsertMode::Series);

    // Every ADD element button inserts that element kind.
    for kind in ElementKind::ALL {
        let count_before = harness.state().editor.element_ids().len();
        if let Some(btn) = harness.get_all_by_label(kind.code()).next() {
            btn.click();
        }
        harness.run();
        let ids = harness.state().editor.element_ids();
        assert_eq!(ids.len(), count_before + 1, "failed adding {}", kind.code());
    }

    // Undo and Redo buttons.
    let count_full = harness.state().editor.element_ids().len();
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(harness.state().editor.element_ids().len(), count_full - 1);

    harness.get_by_label("Redo").click();
    harness.run();
    assert_eq!(harness.state().editor.element_ids().len(), count_full);

    // Zoom -, +, reset (%), and Fit (start by zooming out from MAX_ZOOM=5.0).
    let z0 = harness.state().editor.viewport().zoom;
    harness.get_by_label("−").click();
    harness.run();
    let z_out = harness.state().editor.viewport().zoom;
    assert!(z_out < z0, "expected zoom out from {z0}, got {z_out}");

    harness.get_by_label("+").click();
    harness.run();
    assert!(harness.state().editor.viewport().zoom > z_out);

    harness.get_by_label("Fit").click();
    harness.run();
    let z_fit = harness.state().editor.viewport().zoom;
    assert!(z_fit > 0.0);

    // Toggle buttons: [P] Params, Strict, Grid, Color, Dark/Light, Panel, Catalog.
    harness.get_by_label("[P] Params").click();
    harness.run();
    assert!(harness.state().config.show_params);

    harness.get_by_label("Strict").click();
    harness.run();
    assert!(harness.state().editor.strict());

    harness.get_by_label("Grid").click();
    harness.run();
    assert!(!harness.state().config.show_grid);

    harness.get_by_label("Color").click();
    harness.run();
    assert_eq!(harness.state().config.color_mode, SymbolColorMode::Bicolor);

    harness.get_by_label("Dark").click();
    harness.run();
    assert_eq!(harness.state().config.theme_mode, ThemeMode::Dark);

    harness.get_by_label("Panel").click();
    harness.run();
    assert!(!harness.state().sidebar_open);

    harness.get_by_label("Catalog").click();
    harness.run();
    assert!(harness.state().grid_view_open);
}

#[test]
fn floating_toolbar_all_buttons_work() {
    use crisol_circuit::ui::PickerTargetMode;
    use egui_kittest::kittest::Queryable;

    let mut harness = Harness::builder()
        .with_size(egui::vec2(1000.0, 650.0))
        .with_pixels_per_point(1.0)
        .build_ui_state(
            |ui, app: &mut CircuitEditorUi| {
                app.show(ui);
            },
            CircuitEditorUi::new(EditorPreset::Lite, Some("R0{10}-C1{1e-5}")),
        );
    harness.run();

    harness.state_mut().editor.select("R0");
    harness.run();

    // Move right button `>`
    harness.get_by_label(">").click();
    harness.run();
    assert_eq!(harness.state().editor.element_ids(), vec!["C1", "R0"]);

    // Move left button `<`
    harness.get_by_label("<").click();
    harness.run();
    assert_eq!(harness.state().editor.element_ids(), vec!["R0", "C1"]);

    // Before / After / Parallel / Replace ID badge buttons open the 4-col picker.
    for (btn_label, expected_mode) in [
        ("Before", PickerTargetMode::Before),
        ("After", PickerTargetMode::After),
        ("Parallel", PickerTargetMode::Parallel),
        ("R0", PickerTargetMode::Replace),
    ] {
        harness.state_mut().element_picker = None;
        harness.run();
        harness.get_by_label(btn_label).click();
        harness.run();
        assert_eq!(
            harness.state().element_picker.as_ref().map(|p| p.mode),
            Some(expected_mode),
            "floating toolbar button {btn_label}"
        );
    }

    // Close picker and click Del.
    harness.state_mut().element_picker = None;
    harness.run();
    harness.get_by_label("Del").click();
    harness.run();
    assert_eq!(harness.state().editor.element_ids(), vec!["C1"]);
}
