//! Interaction parity tests for the toolbar, context menu, popovers, drag and export.
#![cfg(feature = "egui")]
#![allow(missing_docs)]

use crisol_circuit::layout::build_layout;
use crisol_circuit::ui::{CircuitEditorUi, EditorPreset, world_to_screen};
use egui::{Event, Modifiers, PointerButton, Pos2, Rect, Vec2};
use egui_kittest::Harness;

#[path = "interaction/support.rs"]
mod support;
use support::*;

#[test]
fn context_menu_and_sidebar_all_buttons_work() {
    use crisol_circuit::render::ThemeMode;
    use crisol_circuit::ui::{ContextMenuState, PickerTargetMode, SidebarTab};
    use egui_kittest::kittest::Queryable;

    let mut harness = Harness::builder()
        .with_size(egui::vec2(1150.0, 720.0))
        .with_pixels_per_point(1.0)
        .build_ui_state(
            |ui, app: &mut CircuitEditorUi| {
                app.show(ui);
            },
            CircuitEditorUi::new(EditorPreset::Extended, Some("R0{10}-C1{1e-5}")),
        );
    harness.run();

    // Element context menu: Move Right, then Delete.
    harness.state_mut().context_menu = Some(ContextMenuState {
        anchor: Pos2::new(220.0, 220.0),
        target_id: Some("R0".to_owned()),
    });
    harness.run();
    harness.get_by_label(">  Move Right").click();
    harness.run();
    assert_eq!(harness.state().editor.element_ids(), vec!["C1", "R0"]);

    harness.state_mut().context_menu = Some(ContextMenuState {
        anchor: Pos2::new(220.0, 220.0),
        target_id: Some("R0".to_owned()),
    });
    harness.run();
    harness.get_by_label("Delete").click();
    harness.run();
    assert_eq!(harness.state().editor.element_ids(), vec!["C1"]);

    // Canvas context menu: Toggle Theme, then + Add Element…
    harness.state_mut().context_menu = Some(ContextMenuState {
        anchor: Pos2::new(220.0, 220.0),
        target_id: None,
    });
    harness.run();
    harness.get_by_label("Toggle Theme").click();
    harness.run();
    assert_eq!(harness.state().config.theme_mode, ThemeMode::Dark);

    harness.state_mut().context_menu = Some(ContextMenuState {
        anchor: Pos2::new(220.0, 220.0),
        target_id: None,
    });
    harness.run();
    harness.get_by_label("+ Add Element…").click();
    harness.run();
    assert_eq!(
        harness.state().element_picker.as_ref().map(|p| p.mode),
        Some(PickerTargetMode::Append)
    );
    harness.state_mut().element_picker = None;
    harness.run();

    // Sidebar tabs and buttons: Diagnostics, Export, DSL Chips (+ R, + C).
    harness.get_by_label_contains("Diagnostics").click();
    harness.run();
    assert_eq!(harness.state().sidebar_tab, SidebarTab::Diagnostics);

    harness.get_by_label("Export").click();
    harness.run();
    assert_eq!(harness.state().sidebar_tab, SidebarTab::Export);
    harness.get_by_label("Copy DSL").click();
    harness.run();
    assert_eq!(harness.state().status_message.as_deref(), Some("Copied DSL"));

    if let Some(btn) = harness.get_all_by_label("DSL").next() {
        btn.click();
    }
    harness.run();
    harness.get_by_label("Chips").click();
    harness.run();
    let count_before = harness.state().editor.element_ids().len();
    harness.get_by_label("+ R").click();
    harness.run();
    assert_eq!(harness.state().editor.element_ids().len(), count_before + 1);
}

#[test]
fn popover_blocks_canvas_zoom_and_wire_style_toggles() {
    use crisol_circuit::render::ConnectionStyle;
    use crisol_circuit::ui::{ElementPickerState, PickerTargetMode};
    use egui_kittest::kittest::Queryable;

    let mut harness = Harness::builder()
        .with_size(egui::vec2(1100.0, 700.0))
        .with_pixels_per_point(1.0)
        .with_max_steps(16)
        .build_ui_state(
            |ui, app: &mut CircuitEditorUi| {
                app.show(ui);
            },
            CircuitEditorUi::new(EditorPreset::Extended, Some("R0{10}-p(R1{100},C1{1e-5})")),
        );
    harness.run();

    // Open element picker popover over the canvas -> wheel scroll must NOT zoom canvas.
    harness.state_mut().element_picker = Some(ElementPickerState {
        anchor: Pos2::new(250.0, 250.0),
        target_id: None,
        branch_members: Vec::new(),
        mode: PickerTargetMode::Append,
    });
    harness.run();

    let zoom_before = harness.state().editor.viewport().zoom;
    harness
        .input_mut()
        .events
        .push(Event::PointerMoved(Pos2::new(300.0, 300.0)));
    harness.input_mut().events.push(Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: Vec2::new(0.0, 2.0),
        phase: egui::TouchPhase::Move,
        modifiers: Modifiers::NONE,
        source: egui::MouseWheelSource::Wheel,
    });
    harness.run();
    assert!((harness.state().editor.viewport().zoom - zoom_before).abs() < 1e-6);

    harness.state_mut().element_picker = None;
    harness.run();

    // Wire style toggle: Curved -> Straight -> Curved.
    assert_eq!(harness.state().config.connection_style, ConnectionStyle::Curved);
    harness.get_by_label("Wire: Curved").click();
    harness.run();
    assert_eq!(harness.state().config.connection_style, ConnectionStyle::Orthogonal);
    harness.get_by_label("Wire: Straight").click();
    harness.run();
    assert_eq!(harness.state().config.connection_style, ConnectionStyle::Curved);
}

#[test]
fn drag_and_drop_reorders_and_midpoint_click_picks_fewer_connections_side() {
    use crisol_circuit::ui::PickerTargetMode;

    let mut harness = Harness::builder()
        .with_size(egui::vec2(1000.0, 650.0))
        .with_pixels_per_point(1.0)
        .build_ui_state(
            |ui, app: &mut CircuitEditorUi| {
                app.show(ui);
            },
            CircuitEditorUi::new(EditorPreset::Lite, Some("R0{10}-p(R1{100},C1{1e-5})")),
        );
    harness.run();

    let canvas_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 650.0));
    let Some(r0_pos) = node_screen_center(harness.state(), canvas_rect, "R0") else {
        unreachable!("R0 must exist");
    };
    let Some(c1_pos) = node_screen_center(harness.state(), canvas_rect, "C1") else {
        unreachable!("C1 must exist");
    };

    // Drag R0 onto right edge of C1 -> moves R0 after C1.
    harness.input_mut().events.push(Event::PointerMoved(r0_pos));
    harness.input_mut().events.push(Event::PointerButton {
        pos: r0_pos,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    harness.run();

    let drop_after_c1 = Pos2::new(c1_pos.x + 28.0, c1_pos.y);
    harness.input_mut().events.push(Event::PointerMoved(drop_after_c1));
    harness.run();

    harness.input_mut().events.push(Event::PointerButton {
        pos: drop_after_c1,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    harness.run();
    assert_eq!(harness.state().editor.element_ids(), vec!["R1", "C1", "R0"]);

    // Click midpoint of wire between R1 and C1 (if in series) — test with simple R1-C1 series.
    harness.state_mut().editor.set_value("R1{100}-C1{1e-5}");
    harness.state_mut().fit_to_view();
    harness.run();

    let Some(r1_c) = node_screen_center(harness.state(), canvas_rect, "R1") else {
        unreachable!("R1");
    };
    let Some(c1_c) = node_screen_center(harness.state(), canvas_rect, "C1") else {
        unreachable!("C1");
    };
    let wire_mid = Pos2::new((r1_c.x + c1_c.x) * 0.5, r1_c.y);

    harness.input_mut().events.push(Event::PointerMoved(wire_mid));
    harness.input_mut().events.push(Event::PointerButton {
        pos: wire_mid,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    harness.input_mut().events.push(Event::PointerButton {
        pos: wire_mid,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    harness.run();

    let picker = harness.state().element_picker.as_ref();
    assert!(picker.is_some(), "clicking wire midpoint should open element picker");
    assert!(matches!(
        picker.map(|p| p.mode),
        Some(PickerTargetMode::After | PickerTargetMode::Before)
    ));
}

#[test]
fn export_download_svg_and_png_buttons_emit_valid_files() {
    use crisol_circuit::ui::SidebarTab;
    use egui_kittest::kittest::Queryable;
    use std::cell::RefCell;
    use std::rc::Rc;

    type ExportedFiles = Rc<RefCell<Vec<(String, Vec<u8>)>>>;
    let exported: ExportedFiles = Rc::new(RefCell::new(Vec::new()));
    let exported_cb = Rc::clone(&exported);

    let app = CircuitEditorUi::new(EditorPreset::Extended, Some("R0{10}-C1{1e-5}")).with_export_handler(
        move |name, bytes| {
            exported_cb.borrow_mut().push((name.to_owned(), bytes.to_vec()));
        },
    );

    let mut harness = Harness::builder()
        .with_size(egui::vec2(1150.0, 720.0))
        .with_pixels_per_point(1.0)
        .build_ui_state(
            |ui, app: &mut CircuitEditorUi| {
                app.show(ui);
            },
            app,
        );
    harness.state_mut().sidebar_tab = SidebarTab::Export;
    harness.run();

    harness.get_by_label("Download SVG").click();
    harness.run();

    #[cfg(feature = "png")]
    {
        harness.get_by_label("Download PNG").click();
        harness.run();
    }

    let files = exported.borrow();
    assert!(
        files
            .first()
            .is_some_and(|(n, b)| n.ends_with(".svg") && b.starts_with(b"<svg"))
    );
    #[cfg(feature = "png")]
    assert!(
        files
            .get(1)
            .is_some_and(|(n, b)| n.ends_with(".png") && b.starts_with(b"\x89PNG\r\n\x1a\n"))
    );
}

#[test]
fn parallel_junction_dot_inserts_on_fewer_connections_side() {
    use crisol_circuit::ui::PickerTargetMode;
    use egui_kittest::kittest::Queryable;

    // 1. Trailing parallel: `R0-p(C1,R1)` -> right junction has 0 outgoing vs 2 incoming,
    //    so clicking the right junction dot / stub inserts AFTER the parallel group (`R0-p(C1,R1)-L0`).
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1000.0, 650.0))
        .with_pixels_per_point(1.0)
        .build_ui_state(
            |ui, app: &mut CircuitEditorUi| {
                app.show(ui);
            },
            CircuitEditorUi::new(EditorPreset::Lite, Some("R0-p(C1,R1)")),
        );
    harness.run();

    let canvas_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 650.0));
    let right_hub = {
        let graph = build_layout(harness.state().editor.ast());
        let vp = harness.state().editor.viewport();
        graph
            .nodes()
            .iter()
            .filter(|n| n.element_name().is_none())
            .map(|n| {
                let h = graph.junction_hub(n);
                world_to_screen(canvas_rect, vp, h.x, h.y)
            })
            .max_by(|a, b| a.x.total_cmp(&b.x))
    };
    let Some(right_pos) = right_hub else {
        unreachable!("right junction hub must exist");
    };

    harness.input_mut().events.push(Event::PointerMoved(right_pos));
    harness.input_mut().events.push(Event::PointerButton {
        pos: right_pos,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    harness.input_mut().events.push(Event::PointerButton {
        pos: right_pos,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    harness.run();

    assert_eq!(
        harness.state().element_picker.as_ref().map(|p| p.mode),
        Some(PickerTargetMode::AfterParallel)
    );
    harness.get_by_label("Inductor").click();
    harness.run();
    assert_eq!(harness.state().editor.value(), "R0-p(C1,R1)-L0{0.001}");

    // 2. Leading parallel: `p(C1,R1)-R2` -> left junction has 0 incoming vs 2 outgoing,
    //    so clicking the left junction dot / stub inserts BEFORE the parallel group (`L0-p(C1,R1)-R2`).
    harness.state_mut().editor.set_value("p(C1,R1)-R2");
    harness.state_mut().fit_to_view();
    harness.run();

    let left_hub = {
        let graph = build_layout(harness.state().editor.ast());
        let vp = harness.state().editor.viewport();
        graph
            .nodes()
            .iter()
            .filter(|n| n.element_name().is_none())
            .map(|n| {
                let h = graph.junction_hub(n);
                world_to_screen(canvas_rect, vp, h.x, h.y)
            })
            .min_by(|a, b| a.x.total_cmp(&b.x))
    };
    let Some(left_pos) = left_hub else {
        unreachable!("left junction hub must exist");
    };

    harness.input_mut().events.push(Event::PointerMoved(left_pos));
    harness.input_mut().events.push(Event::PointerButton {
        pos: left_pos,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    harness.input_mut().events.push(Event::PointerButton {
        pos: left_pos,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    harness.run();

    assert_eq!(
        harness.state().element_picker.as_ref().map(|p| p.mode),
        Some(PickerTargetMode::BeforeParallel)
    );
    harness.get_by_label("Inductor").click();
    harness.run();
    assert_eq!(harness.state().editor.value(), "L0{0.001}-p(C1,R1)-R2");
}
