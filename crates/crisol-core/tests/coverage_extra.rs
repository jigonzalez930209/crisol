#![allow(clippy::all)]
//! More edge coverage for the public helpers.
#![cfg(all(
    feature = "serde",
    feature = "spec",
    feature = "protocol",
    feature = "extensions",
    feature = "agent",
    feature = "state",
    feature = "jobs"
))]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::field_reassign_with_default
)]

use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use crisol_core::commands::{ArgKind, BindingError, Command, CommandId, CommandRegistry, KeyOutcome, WhenContext};
use crisol_core::extensions::{ApiRange, Capability, ExtensionManifest, ManifestError};
use crisol_core::jobs::{CallbackWaker, EventQueue, JobHandle, JobStatus, NoopWaker, Progress};
use crisol_core::protocol::{BufferColumn, Message, Request, Response};
use crisol_core::spec::{HostSpec, Patch};
use crisol_core::state::layout::{EditorGroup, LayoutAction, LayoutError};
use crisol_core::state::{EditorGroupId, Layout, SplitDirection};

#[test]
fn command_ids_arg_kinds_and_errors_display() {
    let id = CommandId::from("file.save");
    assert_eq!(id.as_ref(), "file.save");
    assert_eq!(CommandId::from(id.clone()), id);
    assert_eq!(id.to_string(), "file.save");
    for kind in [
        ArgKind::Text,
        ArgKind::Number,
        ArgKind::Choice(vec!["a".to_owned()]),
        ArgKind::Path,
    ] {
        assert!(!kind.label().is_empty());
    }
    assert!(
        BindingError::UnknownCommand(CommandId::new("x"))
            .to_string()
            .contains("unknown")
    );
    assert!(BindingError::InvalidSequence("x".to_owned()).to_string().contains("x"));
    assert!(BindingError::InvalidWhen("x".to_owned()).to_string().contains("x"));
    let mut outcome = KeyOutcome::default();
    outcome.consumed = true;
    assert!(outcome.consumed);
    let mut registry = CommandRegistry::new();
    registry.register(Command::new("file.save", "Save"));
    let entries = registry.palette_entries(&WhenContext::new());
    assert_eq!(entries[0].label, "Save");
}

#[test]
fn layout_actions_and_error_paths() {
    let mut layout = Layout::with_tabs(vec![crisol_core::state::LayoutTab::new("a", "A")]);
    assert!(layout.apply(LayoutAction::SplitRight));
    assert!(layout.apply(LayoutAction::FocusNext));
    assert!(layout.apply(LayoutAction::FocusPrevious));
    assert!(layout.apply(LayoutAction::ToggleMaximize));
    assert!(layout.apply(LayoutAction::ToggleZen));
    assert!(layout.apply(LayoutAction::CloseGroup));
    let group = EditorGroup::new(EditorGroupId(42));
    assert!(group.tabs.is_empty());
    assert!(LayoutError::Json("x".to_owned()).to_string().contains("x"));
    assert!(LayoutError::UnsupportedVersion(9).to_string().contains('9'));
    let mut layout = Layout::single();
    assert!(!layout.close_group(EditorGroupId(0)));
    assert!(layout.focus(EditorGroupId(0)));
    assert!(!layout.focus(EditorGroupId(9)));
    assert_eq!(layout.split(EditorGroupId(9), SplitDirection::Vertical), None);
    layout.set_zen(true);
    assert!(layout.zen);
}

#[test]
fn extension_manifest_json_and_signature_fields() {
    let mut manifest = ExtensionManifest::default();
    manifest.id = "com.example.x".to_owned();
    manifest.version = "1.0.0".to_owned();
    manifest.name = "X".to_owned();
    manifest.api = ApiRange::line("0.15");
    manifest.entry = "x.wasm".to_owned();
    manifest.checksum = Some(format!("sha256:{}", "0".repeat(64)));
    manifest.signature = Some("sig".to_owned());
    manifest.capabilities = BTreeSet::from(["filesystem:read:notes".to_owned()]);
    manifest.author = Some("A".to_owned());
    manifest.description = Some("D".to_owned());
    let json = serde_json::to_string(&manifest).expect("json");
    let back: ExtensionManifest = serde_json::from_str(&json).expect("parse");
    assert_eq!(back.id, manifest.id);
    assert!(back.validate().is_ok());
    assert!(
        matches!(back.parsed_capabilities(), Ok(caps) if caps.contains(&Capability::FilesystemRead { prefix: "notes".to_owned() }))
    );
    assert!(ManifestError::Id("x".to_owned()).to_string().contains('x'));
    assert!(ManifestError::Version("x".to_owned()).to_string().contains('x'));
    assert!(ManifestError::Entry("x".to_owned()).to_string().contains('x'));
    assert!(ManifestError::Capability("x".to_owned()).to_string().contains('x'));
    assert!(ManifestError::Json("x".to_owned()).to_string().contains('x'));
    assert!(ManifestError::Io("x".to_owned()).to_string().contains('x'));
    assert!(
        ManifestError::Api {
            min: "0.1".to_owned(),
            max: "0.2".to_owned()
        }
        .to_string()
        .contains("0.1")
    );
}

#[test]
fn protocol_requests_responses_and_buffers() {
    let requests = vec![
        Request::ApplyPatch {
            patch: Patch::Remove { path: "/x".to_owned() },
        },
        Request::SetData {
            name: "main".to_owned(),
            columns: vec![BufferColumn::Int {
                name: "n".to_owned(),
                values: vec![1],
                validity: None,
            }],
        },
        Request::Reload,
    ];
    for (id, request) in requests.into_iter().enumerate() {
        let message = Message::Request { id: id as u64, request };
        let json = message.encode().expect("json");
        assert_eq!(Message::decode(&json).expect("decode").encode().expect("json"), json);
    }
    let responses = vec![
        Response::Ok,
        Response::Spec {
            spec: serde_json::json!({}),
        },
        Response::Error {
            message: "x".to_owned(),
        },
    ];
    for response in responses {
        let message = Message::Response { id: 1, response };
        assert!(message.encode().is_ok());
    }
    assert!(Message::decode("not json").is_err());
}

#[test]
fn jobs_progress_handles_and_event_queues() {
    let progress = Progress::new();
    progress.set_total(10);
    progress.set_current(3);
    progress.set_label("work");
    assert_eq!(progress.current(), 3);
    assert_eq!(progress.label(), "work");
    let noop = EventQueue::<u8>::with_waker(NoopWaker);
    noop.push(1);
    assert_eq!(noop.drain(), [1]);
    let default: EventQueue<u8> = EventQueue::default();
    assert!(default.is_empty());
    let wakes = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&wakes);
    let queue = EventQueue::with_waker(CallbackWaker::new(move || {
        counter.fetch_add(1, Ordering::SeqCst);
    }));
    queue.push(2);
    assert_eq!(wakes.load(Ordering::SeqCst), 1);
    assert_eq!(queue.drain(), [2]);
    let _ = JobStatus::Queued;
    let _ = JobStatus::Running;
    let _ = JobStatus::Finished;
    let _ = JobStatus::Cancelled;
    let _ = JobStatus::Failed;
    fn _handle_is_send(_: &JobHandle) {}
}

#[test]
fn a_spec_patch_batch_and_append() {
    let mut json = serde_json::to_value(HostSpec::default()).expect("json");
    Patch::Batch {
        patches: vec![
            Patch::Append {
                path: "/widgets".to_owned(),
                values: vec![serde_json::json!({"kind": "label", "text": "appended"})],
            },
            Patch::Replace {
                path: "/window/title".to_owned(),
                value: serde_json::json!("T"),
            },
        ],
    }
    .apply(&mut json)
    .expect("batch");
    assert_eq!(json["window"]["title"], "T");
    assert!(
        Patch::Append {
            path: "/widgets".to_owned(),
            values: vec![serde_json::json!({})],
        }
        .apply(&mut json)
        .is_ok()
    );
}

#[test]
fn command_metadata_rejects_bad_shortcuts_and_when_expressions() {
    let command = Command::new("x.y", "X").shortcut("not a chord").when("(");
    assert!(command.default_shortcut.is_none());
    assert!(command.when.is_always());
    let arg = crisol_core::commands::ArgSchema::text("p", "P")
        .optional()
        .kind(ArgKind::Choice(vec!["a".to_owned()]));
    assert!(!arg.required);
    assert_eq!(arg.kind, ArgKind::Choice(vec!["a".to_owned()]));
    let state = crisol_core::commands::CommandState::default();
    assert!(state.enabled && !state.checked);
    let id = CommandId::new("file.save");
    let borrowed: &str = std::borrow::Borrow::borrow(&id);
    assert_eq!(borrowed, "file.save");
    assert!(CommandId::new("a.b").is_namespaced());
}

#[test]
fn key_display_errors_and_modifier_bitor() {
    use crisol_core::commands::{Key, Modifiers};
    assert_eq!(Key::A.to_string(), "A");
    assert_eq!(
        "not-a-key".parse::<Key>().expect_err("bad").to_string(),
        "`not-a-key` is not a key name"
    );
    let mut modifiers = Modifiers::NONE;
    modifiers |= Modifiers::CTRL;
    assert!(modifiers.ctrl);
    assert!(Modifiers::NONE.is_none());
}

#[test]
fn every_buffer_column_variant_converts() {
    use crisol_core::protocol::{BufferColumn, dataset_from_columns};
    let columns = [
        BufferColumn::Float {
            name: "f".to_owned(),
            values: vec![1.0],
            validity: Some(vec![false]),
        },
        BufferColumn::Int {
            name: "i".to_owned(),
            values: vec![1],
            validity: Some(vec![false]),
        },
        BufferColumn::Bool {
            name: "b".to_owned(),
            values: vec![true],
            validity: Some(vec![false]),
        },
        BufferColumn::Text {
            name: "s".to_owned(),
            values: vec!["x".to_owned()],
            validity: Some(vec![false]),
        },
    ];
    let dataset = dataset_from_columns(columns.clone());
    for column in &columns {
        let converted = column.to_column();
        assert_eq!(converted.len(), 1);
        assert!(!converted.is_valid(0));
    }
    assert_eq!(dataset.row_count(), 1);
}

#[test]
fn every_extension_capability_spelling_parses() {
    for text in [
        "commands",
        "panels",
        "viewers",
        "themes",
        "keybindings",
        "settings",
        "chart-layers",
        "data",
        "selection",
        "filesystem:read:notes",
    ] {
        assert!(crisol_core::extensions::Capability::parse(text).is_ok(), "{text}");
    }
    let error = ManifestError::Json("x".to_owned());
    assert_eq!(error.clone(), ManifestError::Json("x".to_owned()));
    assert!(format!("{error:?}").contains("Json"));
}

#[test]
fn layout_remaining_actions_and_normalization() {
    let tabs = vec![
        crisol_core::state::LayoutTab::new("a", "A"),
        crisol_core::state::LayoutTab::new("b", "B"),
    ];
    let mut layout = Layout::with_tabs(tabs);
    assert!(!layout.apply(LayoutAction::MoveTabToNextGroup));
    assert!(!layout.apply(LayoutAction::ReopenClosed));
    let second = layout.split(EditorGroupId(0), SplitDirection::Vertical).expect("split");
    let _ = second;
    assert!(layout.focus(EditorGroupId(0)));
    assert!(layout.apply(LayoutAction::MoveTabToNextGroup));
    assert!(layout.apply(LayoutAction::CloseGroup));
    layout.active = EditorGroupId(99);
    layout.maximized = Some(EditorGroupId(99));
    layout.normalize();
    assert!(layout.active_group().is_some());
    assert_eq!(layout.maximized, None);
    let mut group = EditorGroup::new(EditorGroupId(0));
    group.tabs = vec![crisol_core::state::LayoutTab::new("x", "X")];
    group.active = 99;
    group.normalize();
    assert_eq!(group.active, 0);
    assert_eq!(group.active_tab().map(|tab| tab.id.as_str()), Some("x"));
    let closed = layout.close_tab(EditorGroupId(0), 0);
    assert!(closed.is_some());
    assert!(layout.reopen_closed().is_some());
}

#[test]
fn agent_access_covers_tree_grid_tabs_and_custom() {
    use crisol_core::agent::{accessibility_tree, find_node, series_summary};
    use crisol_core::spec::{SeriesSpec, TreeSpec, WidgetSpec};
    let mut spec = HostSpec::default();
    let mut child = TreeSpec::default();
    child.key = "child".to_owned();
    child.label = "Child".to_owned();
    let mut root = TreeSpec::default();
    root.key = "root".to_owned();
    root.label = "Root".to_owned();
    root.expanded = true;
    root.children = vec![child];
    spec.explorer = vec![root];
    spec.widgets = vec![
        WidgetSpec::Tree {
            id: "tree".to_owned(),
            nodes: vec![{
                let mut node = TreeSpec::default();
                node.key = "n".to_owned();
                node.label = "N".to_owned();
                node.expanded = true;
                node
            }],
            selected: Some("n".to_owned()),
        },
        WidgetSpec::DataGrid {
            id: "grid".to_owned(),
            dataset: "main".to_owned(),
            height: 240.0,
        },
        WidgetSpec::Tabs {
            id: "tabs".to_owned(),
            tabs: vec!["One".to_owned()],
            active: 0,
            children: vec![Vec::new()],
        },
        WidgetSpec::Custom {
            widget: "plot3d".to_owned(),
            props: serde_json::json!({}),
        },
        WidgetSpec::Spacer { height: 8.0 },
        WidgetSpec::Row {
            children: vec![WidgetSpec::Spacer { height: 2.0 }],
            gap: 2.0,
        },
        WidgetSpec::Column {
            children: vec![WidgetSpec::Spacer { height: 2.0 }],
            gap: 2.0,
        },
        WidgetSpec::Card {
            title: "Card".to_owned(),
            children: vec![WidgetSpec::Label {
                text: "Inside".to_owned(),
                size: 12.0,
                tone: "default".to_owned(),
                strong: false,
            }],
        },
    ];
    let tree = accessibility_tree(&spec);
    assert!(find_node(&tree, "tree", Some("tree")).is_some());
    assert!(find_node(&tree, "main", Some("table")).is_some());
    assert!(find_node(&tree, "One", Some("tab")).is_some());
    assert!(find_node(&tree, "plot3d", Some("group")).is_some());
    assert!(find_node(&tree, "Inside", Some("label")).is_some());
    let series = vec![{
        let mut series = SeriesSpec::default();
        series.name = "s".to_owned();
        series.style = "line".to_owned();
        series
    }];
    assert_eq!(series_summary(&series).len(), 1);
}
