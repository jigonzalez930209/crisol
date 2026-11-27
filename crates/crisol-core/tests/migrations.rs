//! Every persisted format loads, migrates, and round-trips (CORE-DET-03).
#![cfg(all(feature = "serde", feature = "state"))]
#![allow(clippy::unwrap_used, clippy::expect_used)]

// spec: CORE-DET-03
use std::path::PathBuf;

use crisol_core::commands::Keybindings;
use crisol_core::state::{CommandJournal, Layout, Stash, Workspace};

fn fixture(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/persist/v1")
        .join(name);
    std::fs::read_to_string(path).expect("fixture")
}

#[test]
fn workspace_v1_loads_and_round_trips() {
    let workspace = Workspace::from_json(&fixture("workspace.json")).expect("workspace");
    assert_eq!(workspace.version, Workspace::VERSION);
    assert_eq!(workspace.documents.len(), 2);
    assert_eq!(workspace.active, 1);
    let again = Workspace::from_json(&workspace.to_json().expect("serialize")).expect("reload");
    assert_eq!(again, workspace);
}

#[test]
fn a_version_zero_workspace_is_migrated() {
    let workspace =
        Workspace::from_json(r#"{"documents":[{"id":"a","title":"A","dirty":true,"path":null}]}"#).expect("migrate");
    assert_eq!(workspace.version, Workspace::VERSION);
    assert!(workspace.panels.sidebar);
    assert_eq!(workspace.active, 0);
}

#[test]
fn stash_journal_keybindings_layout_round_trip() {
    let stash = Stash::from_json(&fixture("stash.json")).expect("stash");
    assert_eq!(stash.version, Stash::VERSION);
    assert_eq!(
        Stash::from_json(&stash.to_json().expect("serialize")).expect("reload"),
        stash
    );

    let journal = CommandJournal::from_json(&fixture("journal.json")).expect("journal");
    assert_eq!(journal.version, CommandJournal::VERSION);
    assert_eq!(journal.len(), 2);
    assert_eq!(
        CommandJournal::from_json(&journal.to_json().expect("serialize")).expect("reload"),
        journal
    );

    let keybindings = Keybindings::from_json(&fixture("keybindings.json")).expect("keybindings");
    assert_eq!(keybindings.version, Keybindings::VERSION);
    assert_eq!(
        Keybindings::from_json(&keybindings.to_json().expect("serialize")).expect("reload"),
        keybindings
    );

    let layout = Layout::from_json(&fixture("layout.json")).expect("layout");
    assert_eq!(layout.version, Layout::VERSION);
    assert_eq!(
        Layout::from_json(&layout.to_json().expect("serialize")).expect("reload"),
        layout
    );
}

#[test]
fn a_newer_version_is_rejected_in_every_format() {
    assert!(Workspace::from_json(r#"{"version": 99}"#).is_err());
    assert!(Stash::from_json(r#"{"version": 99}"#).is_err());
    assert!(CommandJournal::from_json(r#"{"version": 99}"#).is_err());
    assert!(Keybindings::from_json(r#"{"version": 99, "bindings": []}"#).is_err());
    assert!(Layout::from_json(r#"{"version": 99}"#).is_err());
}
