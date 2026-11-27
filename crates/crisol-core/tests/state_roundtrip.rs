//! A headless workspace opens, changes, saves, recovers, and round-trips (phase 3).
#![cfg(all(feature = "serde", feature = "state", feature = "threads"))]
#![allow(clippy::unwrap_used, clippy::expect_used)]

// spec: CORE-DET-03
use std::path::PathBuf;

use crisol_core::state::{
    CommandJournal, HotExit, Layout, Recovery, SessionPaths, Stash, StashDocument, Workspace, WorkspaceDocument,
    WorkspacePlotView, recover,
};

fn directory() -> PathBuf {
    let thread: String = std::thread::current()
        .name()
        .unwrap_or("test")
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character
            } else {
                '_'
            }
        })
        .collect();
    std::env::temp_dir().join(format!("crisol-state-{}-{thread}", std::process::id()))
}

#[test]
fn a_headless_workspace_survives_save_recover_and_round_trip() {
    let root = directory();
    let _ = std::fs::remove_dir_all(&root);
    let paths = SessionPaths::new(&root);
    paths.create().expect("session directory");

    let mut workspace = Workspace::new();
    workspace.add_document(WorkspaceDocument::new("one", "One"));
    let mut second = WorkspaceDocument::new("two", "Two");
    second.dirty = true;
    second.path = Some("src/two.rs".into());
    second.payload = serde_json::json!({"cursor": 4});
    workspace.add_document(second);
    workspace.set_active(1);
    workspace
        .plot_views
        .insert("main".to_owned(), WorkspacePlotView::new([0.0, 1.0], [-1.0, 1.0]));
    workspace.save_layout("Review");
    workspace.layout.split(
        crisol_core::state::EditorGroupId(0),
        crisol_core::state::SplitDirection::Horizontal,
    );

    let stash = Stash::capture(12.5, [StashDocument::new("two", "Two", "unsaved")]);
    let mut journal = CommandJournal::new();
    journal.append_at(1.0, "file.save", None, Some("Saved".to_owned()));
    journal.append("file.close");

    let mut hot_exit = HotExit::new();
    hot_exit
        .save(10.0, &paths, &workspace, &stash, &journal)
        .expect("hot exit");

    let recovery: Recovery = recover(&root);
    assert!(recovery.warnings.is_empty(), "{:?}", recovery.warnings);
    assert_eq!(recovery.workspace.as_ref(), Some(&workspace));
    assert_eq!(recovery.stash.as_ref(), Some(&stash));
    assert_eq!(recovery.journal.as_ref(), Some(&journal));
    assert!(recovery.notice().is_some());

    let loaded = Workspace::load(paths.workspace()).expect("load");
    assert_eq!(loaded, workspace);
    let json = loaded.to_json().expect("serialize");
    assert_eq!(Workspace::from_json(&json).expect("parse"), workspace);
    assert_eq!(
        Layout::from_json(&loaded.layout.to_json().expect("layout")).expect("layout parse"),
        loaded.layout
    );
    let _ = std::fs::remove_dir_all(root);
}
