#![allow(clippy::all)]
#![allow(clippy::field_reassign_with_default, clippy::needless_borrow)]
//! Behavioral coverage for command metadata, protocol buffers, manifests, and the
//! accessibility tree.
#![cfg(all(
    feature = "serde",
    feature = "spec",
    feature = "protocol",
    feature = "extensions",
    feature = "agent",
    feature = "state",
    feature = "jobs"
))]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use std::collections::BTreeSet;

use crisol_core::agent::{accessibility_tree, find_node, series_summary, to_json};
use crisol_core::commands::{
    ArgKind, ArgSchema, Command, CommandRegistry, Key, KeyChord, KeySequence, KeybindingEntry, Keybindings, When,
    WhenContext,
};
use crisol_core::data::{Column, Dataset};
use crisol_core::extensions::{ApiRange, Capability, ExtensionManifest, HOST_API_VERSION, ManifestError};
use crisol_core::protocol::{
    BufferColumn, DataBuffer, Message, PROTOCOL_VERSION, Request, Response, dataset_from_columns, read_frame,
    write_frame,
};
use crisol_core::spec::{HostSpec, MenuItemSpec, MenuSpec, Patch, SeriesSpec, TreeSpec, WidgetSpec};

#[test]
fn command_builders_and_validators_cover_the_metadata() {
    let command = Command::new("file.save", "Save")
        .category("File")
        .icon("save")
        .description("Write the file")
        .keywords(["write", "disk"])
        .shortcut("Ctrl+S")
        .when("editorFocus")
        .args(ArgSchema::text("path", "Path").optional().kind(ArgKind::Path));
    assert_eq!(command.category, "File");
    assert_eq!(command.icon.as_deref(), Some("save"));
    assert_eq!(command.description.as_deref(), Some("Write the file"));
    assert_eq!(command.keywords, ["write", "disk"]);
    assert!(command.is_enabled());
    assert!(!command.is_checked());
    assert!(command.applies(&WhenContext::new().with("editorFocus")));
    assert!(!command.applies(&WhenContext::new()));
    assert_eq!(command.args.as_ref().map(|args| args.kind.label()), Some("path"));
    assert!(command.clone().try_shortcut("Ctrl+Shift+S").is_ok());
    assert!(command.clone().try_shortcut("not a chord").is_err());
    assert!(command.clone().try_when("editorFocus && !dialogOpen").is_ok());
    assert!(command.clone().try_when("(").is_err());
    assert_eq!(
        KeyChord::parse("ctrl+shift+p").expect("chord").to_string(),
        "Ctrl+Shift+P"
    );
    assert_eq!("f2".parse::<Key>().expect("key"), Key::F2);
    assert!("nope".parse::<Key>().is_err());
    let sequence: KeySequence = "Ctrl+K Ctrl+S".parse().expect("sequence");
    assert_eq!(sequence.to_string(), "Ctrl+K Ctrl+S");
    let chord: KeyChord = "Alt+F4".parse().expect("chord");
    assert_eq!(KeySequence::from(chord).len(), 1);
    assert!(KeySequence::parse("").is_none());
}

#[test]
fn keybindings_files_report_errors_and_round_trip() {
    let mut registry = CommandRegistry::new();
    registry.register(Command::new("file.save", "Save").shortcut("Ctrl+S"));
    registry.register(Command::new("file.close", "Close"));
    let file = Keybindings::new()
        .with(KeybindingEntry::new("file.save", "Ctrl+S"))
        .with(KeybindingEntry::new("missing.command", "Ctrl+M"))
        .with(KeybindingEntry::new("file.close", "not a chord"));
    let errors = file.apply(&mut registry);
    assert_eq!(errors.len(), 2);
    let saved = Keybindings::from_registry(&registry);
    assert!(saved.bindings.iter().any(|entry| entry.command.as_str() == "file.save"));
    assert!(Keybindings::from_json(r#"{"version": 99, "bindings": []}"#).is_err());
    assert!(Keybindings::from_json("not json").is_err());
    let imported = Keybindings::import_vscode(
        r#"[{"key":"ctrl+s","command":"file.save"},{"key":"ctrl+x","command":"-file.cut"},{"key":"","command":"bad"}]"#,
    )
    .expect("import");
    assert_eq!(imported.bindings.len(), 1);
    assert!(Keybindings::import_vscode("{}").is_err());
    let _ = When::parse("a || (b && !c)");
    assert!(When::parse("a &&").is_err());
}

#[test]
fn every_protocol_frame_round_trips() {
    let messages = vec![
        Message::Hello {
            version: PROTOCOL_VERSION,
            capabilities: vec!["data".to_owned()],
        },
        Message::Request {
            id: 1,
            request: Request::RunCommand {
                id: "file.save".to_owned(),
            },
        },
        Message::Response {
            id: 1,
            response: Response::Ok,
        },
        Message::Error {
            message: "bad".to_owned(),
        },
    ];
    for message in messages {
        let json = message.encode().expect("encode");
        let back = Message::decode(&json).expect("decode");
        assert_eq!(back.encode().expect("encode"), json);
        let mut bytes = Vec::new();
        write_frame(&mut bytes, &message).expect("write");
        let mut cursor = std::io::Cursor::new(bytes);
        let framed = read_frame(&mut cursor).expect("read");
        assert_eq!(framed.encode().expect("encode"), json);
    }
    assert!(Message::decode(r#"{"type":"hello","version":99,"capabilities":[]}"#).is_err());
    let mut cursor = std::io::Cursor::new(vec![0, 0, 0, 1]);
    assert!(read_frame(&mut cursor).is_err());
}

#[test]
fn data_buffers_convert_between_columns_and_datasets() {
    let columns = vec![
        BufferColumn::Float {
            name: "x".to_owned(),
            values: vec![1.0, 2.0],
            validity: Some(vec![true, false]),
        },
        BufferColumn::Int {
            name: "n".to_owned(),
            values: vec![1, 2],
            validity: None,
        },
        BufferColumn::Text {
            name: "s".to_owned(),
            values: vec!["a".to_owned(), "b".to_owned()],
            validity: None,
        },
        BufferColumn::Bool {
            name: "b".to_owned(),
            values: vec![true, false],
            validity: None,
        },
    ];
    let dataset = dataset_from_columns(columns.clone());
    assert_eq!(dataset.row_count(), 2);
    assert_eq!(dataset.width(), 4);
    let buffer = DataBuffer::new("main", dataset);
    assert_eq!(buffer.name, "main");
    assert_eq!(buffer.dataset.width(), 4);
    for column in columns {
        assert_eq!(column.to_column().len(), 2);
    }
    let direct = Dataset::from_columns([Column::ints("n", vec![1])]);
    assert_eq!(DataBuffer::new("x", direct).dataset.row_count(), 1);
}

#[test]
fn extension_ranges_and_capabilities_cover_the_spellings() {
    let range = ApiRange::line("0.15");
    assert_eq!(range.min, "0.15");
    assert_eq!(range.max, "0.16");
    assert!(range.allows(HOST_API_VERSION));
    assert!(!ApiRange::line("0.1").allows("0.15"));
    assert!(!ApiRange::line("0.15").allows("abc"));
    assert!(matches!(
        Capability::parse("filesystem:read:notes"),
        Ok(Capability::FilesystemRead { .. })
    ));
    assert!(matches!(
        Capability::parse("unknown"),
        Err(ManifestError::Capability(_))
    ));
    assert!(matches!(
        Capability::parse("filesystem:read:"),
        Err(ManifestError::Capability(_))
    ));
    let mut manifest = ExtensionManifest::default();
    manifest.id = "com.example.x".to_owned();
    manifest.version = "1.0.0".to_owned();
    manifest.name = "X".to_owned();
    manifest.api = ApiRange::line("0.15");
    manifest.entry = "x.wasm".to_owned();
    manifest.capabilities = BTreeSet::new();
    assert!(manifest.validate().is_ok());
    assert!(manifest.parsed_capabilities().expect("empty").is_empty());
    let mut invalid = manifest.clone();
    invalid.version = "1".to_owned();
    assert!(matches!(invalid.validate(), Err(ManifestError::Version(_))));
    invalid.version = "1.0.0".to_owned();
    invalid.entry = "a/../b.wasm".to_owned();
    assert!(matches!(invalid.validate(), Err(ManifestError::Entry(_))));
    invalid.entry = "x.wasm".to_owned();
    invalid.api = ApiRange::line("9.0");
    assert!(matches!(invalid.validate(), Err(ManifestError::Api { .. })));
}

#[test]
fn the_accessibility_tree_covers_every_widget_family() {
    let mut spec = HostSpec::default();
    let mut menu = MenuSpec::default();
    menu.title = "File".to_owned();
    let mut item = MenuItemSpec::default();
    item.label = "Save".to_owned();
    item.command = Some("file.save".to_owned());
    menu.items = vec![item];
    spec.menus = vec![menu];
    let mut tree = TreeSpec::default();
    tree.key = "root".to_owned();
    tree.label = "Root".to_owned();
    tree.icon = Some("folder".to_owned());
    tree.expanded = true;
    spec.explorer = vec![tree];
    spec.widgets = vec![
        WidgetSpec::Label {
            text: "Label".to_owned(),
            size: 13.0,
            tone: "default".to_owned(),
            strong: false,
        },
        WidgetSpec::TextField {
            id: "input".to_owned(),
            value: "v".to_owned(),
            hint: String::new(),
            label: String::new(),
        },
        WidgetSpec::Checkbox {
            id: "check".to_owned(),
            label: "Check".to_owned(),
            checked: true,
        },
        WidgetSpec::Switch {
            id: "switch".to_owned(),
            label: "Switch".to_owned(),
            on: true,
        },
        WidgetSpec::Separator,
        WidgetSpec::Row {
            children: Vec::new(),
            gap: 4.0,
        },
        WidgetSpec::Column {
            children: Vec::new(),
            gap: 4.0,
        },
        WidgetSpec::Card {
            title: "Card".to_owned(),
            children: Vec::new(),
        },
    ];
    spec.widgets.push(WidgetSpec::Plot {
        id: "plot".to_owned(),
        title: "Plot".to_owned(),
        series: vec![{
            let mut series = SeriesSpec::default();
            series.name = "s".to_owned();
            series.style = "line".to_owned();
            series
        }],
        height: 200.0,
        renderer: "cpu".to_owned(),
    });
    let tree = accessibility_tree(&spec);
    assert!(find_node(&tree, "Label", Some("label")).is_some());
    assert!(find_node(&tree, "input", Some("text_field")).is_some());
    assert!(find_node(&tree, "Plot", Some("image")).is_some());
    assert_eq!(
        series_summary(
            &spec
                .widgets
                .iter()
                .find_map(|widget| match widget {
                    WidgetSpec::Plot { series, .. } => Some(series),
                    _ => None,
                })
                .unwrap()
        )
        .len(),
        1
    );
    assert!(!to_json(&tree).as_array().expect("json").is_empty());
    let mut json = serde_json::to_value(&spec).expect("json");
    Patch::Batch {
        patches: vec![Patch::Set {
            path: "/widgets/0/text".to_owned(),
            value: serde_json::json!("Changed"),
        }],
    }
    .apply(&mut json)
    .expect("batch");
    assert_eq!(json["widgets"][0]["text"], "Changed");
    assert!(
        Patch::Set {
            path: "bad".to_owned(),
            value: serde_json::Value::Null,
        }
        .apply(&mut json)
        .is_err()
    );
}
