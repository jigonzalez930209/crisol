#![allow(clippy::indexing_slicing, clippy::field_reassign_with_default)]
//! The spec, protocol, extension manifest, and agent policy work without a UI (phase 4).
#![cfg(all(
    feature = "serde",
    feature = "spec",
    feature = "protocol",
    feature = "extensions",
    feature = "agent"
))]
#![allow(clippy::unwrap_used, clippy::expect_used)]

// spec: SWAP-05
use std::collections::BTreeSet;

use crisol_core::agent::{Permissions, accessibility_tree, find_node, series_summary, to_json};
use crisol_core::extensions::{ApiRange, Capability, ExtensionManifest, ManifestError};
use crisol_core::protocol::{HostEvent, Message, Request, Response, read_frame, write_frame};
use crisol_core::spec::{HostSpec, Patch, WidgetSpec};

#[test]
fn a_default_spec_round_trips_and_rejects_newer_versions() {
    let spec = HostSpec::default();
    let json = serde_json::to_string(&spec).expect("serialize");
    let back = HostSpec::from_json(&json).expect("parse");
    assert_eq!(back.version, spec.version);
    assert!(HostSpec::from_json(r#"{"version": 99}"#).is_err());
    assert!(HostSpec::from_json("not json").is_err());
}

#[test]
fn patches_update_the_spec_json() {
    let mut json = serde_json::to_value(HostSpec::default()).expect("json");
    Patch::Set {
        path: "/widgets/0/text".to_owned(),
        value: serde_json::json!("Patched"),
    }
    .apply(&mut json)
    .expect("patch");
    assert_eq!(json["widgets"][0]["text"], "Patched");
    assert!(
        Patch::Remove {
            path: "/missing".to_owned()
        }
        .apply(&mut json)
        .is_err()
    );
}

#[test]
fn protocol_messages_and_frames_round_trip() {
    let message = Message::Request {
        id: 9,
        request: Request::GetSpec,
    };
    let mut bytes = Vec::new();
    write_frame(&mut bytes, &message).expect("write");
    let mut cursor = std::io::Cursor::new(bytes);
    let back: Message = read_frame(&mut cursor).expect("read");
    match back {
        Message::Request { id, request } => {
            assert_eq!(id, 9);
            assert!(matches!(request, Request::GetSpec));
        }
        other => panic!("unexpected message: {other:?}"),
    }
    let response = Message::Response {
        id: 9,
        response: Response::Ok,
    };
    let json = response.encode().expect("json");
    assert_eq!(Message::decode(&json).expect("parse").encode().expect("json"), json);
    let _ = HostEvent::Closed;
}

#[test]
fn the_extension_manifest_validates_ids_ranges_and_paths() {
    let mut manifest = ExtensionManifest::default();
    manifest.id = "com.example.plot".to_owned();
    manifest.version = "1.2.3".to_owned();
    manifest.name = "Plot".to_owned();
    manifest.api = ApiRange::line("0.15");
    manifest.entry = "extension.wasm".to_owned();
    manifest.capabilities = BTreeSet::from(["commands".to_owned(), "panels".to_owned()]);
    manifest.author = Some("Example".to_owned());
    manifest.validate().expect("valid");
    assert!(
        manifest
            .parsed_capabilities()
            .expect("capabilities")
            .contains(&Capability::Commands)
    );
    assert!(
        manifest
            .module_path(std::path::Path::new("/tmp"))
            .ends_with("extension.wasm")
    );
    let mut bad = manifest.clone();
    bad.id = "../escape".to_owned();
    assert!(matches!(bad.validate(), Err(ManifestError::Id(_))));
    bad.id = "com.example.plot".to_owned();
    bad.entry = "../escape.wasm".to_owned();
    assert!(matches!(bad.validate(), Err(ManifestError::Entry(_))));
}

#[test]
fn permissions_default_to_read_only_and_opt_in() {
    let read_only = Permissions::default();
    assert!(read_only.read_only);
    let read_write = Permissions::read_write().allow_commands(["file.save"]);
    assert!(!read_write.read_only);
    assert!(read_write.allowed_commands.expect("allowed").contains("file.save"));
    let confirmed = Permissions::read_write().confirm(["file.delete"], "token");
    assert_eq!(confirmed.confirmation_token.as_deref(), Some("token"));
    assert!(confirmed.sensitive_commands.contains("file.delete"));
}

#[test]
fn the_accessibility_tree_names_widgets_and_series() {
    let mut spec = HostSpec::default();
    spec.widgets = vec![
        WidgetSpec::Button {
            id: "save".to_owned(),
            label: "Save".to_owned(),
            variant: "primary".to_owned(),
            enabled: true,
        },
        WidgetSpec::Tree {
            id: "files".to_owned(),
            nodes: Vec::new(),
            selected: None,
        },
    ];
    let tree = accessibility_tree(&spec);
    assert!(find_node(&tree, "Save", Some("button")).is_some());
    assert!(find_node(&tree, "files", Some("tree")).is_some());
    assert!(!to_json(&tree).as_array().expect("json").is_empty());
    assert!(series_summary(&[]).is_empty());
}
