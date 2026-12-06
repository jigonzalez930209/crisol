//! The editor state machine against the reference: 120 random 30-step scripts, every
//! emitted event and a full state snapshot after each step.

#![allow(clippy::expect_used, clippy::indexing_slicing, clippy::panic)]

mod common;

use common::{Checker, fnv, load, strip_diag_ids, val};
use crisol_circuit::domain::{CircuitGridRow, ViewMode, ViewportState};
use crisol_circuit::editor::{
    CircuitEditor, EditorCommand, EditorEvent, EditorOptions, InsertMode, RelativePosition, SelectionPayload,
    ValidationPayload,
};
use crisol_circuit::parser::{SerializeOptions, StrictOptions, serialize_with};
use crisol_circuit::{ElementKind, js};
use serde_json::{Value, json};

fn kind(v: &Value) -> ElementKind {
    ElementKind::from_code(v.as_str().expect("kind")).expect("known kind")
}

fn s(v: &Value) -> &str {
    v.as_str().expect("string")
}

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or(f64::NAN)
}

fn view_mode(v: &Value) -> ViewMode {
    if s(v) == "grid" {
        ViewMode::Grid
    } else {
        ViewMode::Circuit
    }
}

fn rows(v: &Value) -> Vec<CircuitGridRow> {
    serde_json::from_value(v.clone()).expect("rows")
}

fn apply(editor: &mut CircuitEditor, op: &str, a: &[Value]) {
    match op {
        "setValue" => editor.set_value(s(&a[0])),
        "insertElement" => {
            let mode = match a[1].as_str() {
                Some("series") => Some(InsertMode::Series),
                Some("parallel") => Some(InsertMode::Parallel),
                _ => None,
            };
            editor.insert_element(kind(&a[0]), mode);
        }
        "deleteElement" => editor.delete_element(s(&a[0])),
        "wrapInParallel" => editor.wrap_in_parallel(s(&a[0]), kind(&a[1])),
        "wrapInSeries" => editor.wrap_in_series(s(&a[0]), kind(&a[1]), a[2].as_bool().unwrap_or(true)),
        "insertRelative" => {
            let position = match s(&a[2]) {
                "before" => RelativePosition::Before,
                "after" => RelativePosition::After,
                _ => RelativePosition::Parallel,
            };
            editor.insert_relative(s(&a[0]), kind(&a[1]), position);
        }
        "moveLeft" => editor.move_left(s(&a[0])),
        "moveRight" => editor.move_right(s(&a[0])),
        "changeElementKind" => editor.change_element_kind(s(&a[0]), kind(&a[1])),
        "select" => editor.select(s(&a[0])),
        "deselect" => editor.deselect(),
        "undo" => editor.undo(),
        "redo" => editor.redo(),
        "setShowParams" => editor.set_show_params(a[0].as_bool().expect("bool")),
        "updateParams" => {
            let params: Vec<f64> = a[1].as_array().expect("params").iter().map(num).collect();
            editor.update_params(s(&a[0]), &params);
        }
        "setStrict" => editor.set_strict(a[0].as_bool().expect("bool")),
        "setInsertMode" => editor.set_insert_mode(if s(&a[0]) == "parallel" {
            InsertMode::Parallel
        } else {
            InsertMode::Series
        }),
        "setViewMode" => editor.set_view_mode(view_mode(&a[0])),
        "setGridRows" => editor.set_grid_rows(rows(&a[0])),
        "dispatch" => {
            let c = &a[0];
            let command = match s(&c["type"]) {
                "set-selection" => EditorCommand::SetSelection(
                    c["selectedIds"]
                        .as_array()
                        .expect("ids")
                        .iter()
                        .map(|v| s(v).to_owned())
                        .collect(),
                ),
                "viewport-change" => EditorCommand::ViewportChange(ViewportState {
                    pan_x: num(&c["panX"]),
                    pan_y: num(&c["panY"]),
                    zoom: num(&c["zoom"]),
                    width: num(&c["width"]),
                    height: num(&c["height"]),
                }),
                "insert-element" => EditorCommand::InsertElement {
                    parent_id: c["parentId"].as_str().map(str::to_owned),
                    kind: kind(&c["kind"]),
                    position: c["position"].as_i64().expect("position"),
                    element_id: c["elementId"].as_u64().expect("id"),
                    param_offset: 0,
                },
                "delete-node" => EditorCommand::DeleteNode {
                    node_id: s(&c["nodeId"]).to_owned(),
                },
                "move-node" => EditorCommand::MoveNode {
                    node_id: s(&c["nodeId"]).to_owned(),
                    delta_x: num(&c["deltaX"]),
                    delta_y: num(&c["deltaY"]),
                },
                other => panic!("unknown command {other}"),
            };
            editor.dispatch(command);
        }
        other => panic!("unknown op {other}"),
    }
}

fn mount_options(v: &Value) -> EditorOptions {
    EditorOptions {
        initial_dsl: v["initialDsl"].as_str().map(str::to_owned),
        width: v["width"].as_f64(),
        height: v["height"].as_f64(),
        strict: v["strict"].as_bool(),
        view_mode: v["viewMode"].as_str().map(|m| view_mode(&json!(m))),
        initial_grid_rows: v.get("initialGridRows").filter(|r| !r.is_null()).map(rows),
    }
}

fn event_value(editor: &CircuitEditor, event: &EditorEvent) -> Value {
    let payload = match event {
        EditorEvent::Mount => Value::Null,
        EditorEvent::AstChanged(ast) => val(ast),
        EditorEvent::SelectionChanged(SelectionPayload::Nodes(selection)) => val(selection),
        EditorEvent::SelectionChanged(SelectionPayload::Element(id)) => json!(id),
        EditorEvent::ViewportChanged(viewport) => val(viewport),
        EditorEvent::Render => {
            let svg = if editor.view_mode() == ViewMode::Grid {
                String::new()
            } else {
                editor.render()
            };
            json!(fnv(&svg))
        }
        EditorEvent::Command(command) => json!(command.type_name()),
        EditorEvent::Error(error) => val(error),
        EditorEvent::Validation(ValidationPayload::Result(result)) => val(result),
        EditorEvent::Validation(ValidationPayload::Diagnostics(d)) => strip_diag_ids(val(d)),
    };
    json!({ "type": event.type_name(), "payload": payload })
}

fn snapshot(editor: &CircuitEditor) -> Value {
    let store = editor.store();
    let ids = editor.element_ids();
    let with_params = |ast| serialize_with(ast, SerializeOptions::with_params());
    let mode = |m: ViewMode| if m == ViewMode::Grid { "grid" } else { "circuit" };
    json!({
        "value": editor.value(),
        "valueParams": with_params(editor.ast()),
        "ast": val(editor.ast()),
        "past": store.history.past.len(),
        "future": store.history.future.len(),
        "pastAsts": store.history.past.iter().map(|e| with_params(&e.ast)).collect::<Vec<_>>(),
        "futureAsts": store.history.future.iter().map(|e| with_params(&e.ast)).collect::<Vec<_>>(),
        "selection": val(&store.selection),
        "viewport": val(&store.viewport),
        "selectedId": editor.selected_id(),
        "insertMode": if editor.insert_mode() == InsertMode::Parallel { "parallel" } else { "series" },
        "ids": ids,
        "contexts": ids.iter().map(|id| val(&editor.context(id))).collect::<Vec<_>>(),
        "validation": strip_diag_ids(val(&editor.validation())),
        "strict": editor.strict(),
        "viewMode": mode(editor.view_mode()),
        "showParams": editor.show_params(),
        "gridRows": val(&editor.grid_rows()),
        "render": fnv(&editor.render()),
    })
}

#[test]
fn editor_matches_the_reference() {
    let data = load("editor.json.gz");
    let mut c = Checker::default();
    for (n, script) in data["scripts"].as_array().expect("scripts").iter().enumerate() {
        let strict = StrictOptions {
            strict: script["createdStrict"].as_bool().unwrap_or(false),
            ..StrictOptions::default()
        };
        let mut editor = CircuitEditor::new(strict);
        let mut trail = Vec::new();
        for (k, step) in script["steps"].as_array().expect("steps").iter().enumerate() {
            let op = s(&step["op"]);
            let args = step["args"].as_array().cloned().unwrap_or_default();
            trail.push(format!("{op}{}", js::trim(&Value::Array(args.clone()).to_string())));
            if op == "mount" {
                editor.mount(&mount_options(&args[0]));
            } else {
                apply(&mut editor, op, &args);
            }
            let events: Vec<Value> = editor.drain_events().iter().map(|e| event_value(&editor, e)).collect();
            let label = format!("script {n} step {k}: {}", trail.join(" → "));
            let before = c.failures.len();
            c.value(&label, "events", Value::Array(events), &step["events"]);
            c.value(&label, "state", snapshot(&editor), &step["state"]);
            if c.failures.len() > before {
                break;
            }
        }
    }
    c.finish("editor parity");
}
