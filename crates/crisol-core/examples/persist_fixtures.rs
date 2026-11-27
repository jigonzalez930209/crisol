//! Write the version-1 persistence fixtures used by `tests/migrations.rs`.
#![allow(clippy::expect_used)]

use std::fs;
use std::path::PathBuf;

use crisol_core::commands::{KeybindingEntry, Keybindings};
use crisol_core::state::{
    CommandJournal, Layout, LayoutTab, Stash, StashDocument, Workspace, WorkspaceDocument, WorkspacePlotView,
};

fn main() {
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/persist/v1");
    fs::create_dir_all(&directory).expect("directory");

    let mut workspace = Workspace::new();
    workspace.add_document(WorkspaceDocument::new("one", "One"));
    let mut second = WorkspaceDocument::new("two", "Two");
    second.dirty = true;
    second.path = Some("src/two.rs".into());
    second.payload = serde_json::json!({"cursor": 7});
    workspace.add_document(second);
    workspace.set_active(1);
    workspace
        .plot_views
        .insert("main".to_owned(), WorkspacePlotView::new([0.0, 1.0], [-1.0, 1.0]));
    workspace.save_layout("Review");
    fs::write(
        directory.join("workspace.json"),
        workspace.to_json().expect("workspace"),
    )
    .expect("workspace file");

    let stash = Stash::capture(12.5, [StashDocument::new("two", "Two", "unsaved text")]);
    fs::write(directory.join("stash.json"), stash.to_json().expect("stash")).expect("stash file");

    let mut journal = CommandJournal::new();
    journal.append_at(1.0, "file.save", None, Some("Saved".to_owned()));
    journal.append_with("file.rename", serde_json::json!({"name": "Two"}), "Renamed");
    fs::write(directory.join("journal.json"), journal.to_json().expect("journal")).expect("journal file");

    let keybindings = Keybindings::new()
        .with(KeybindingEntry::new("file.save", "Ctrl+S"))
        .with(KeybindingEntry::new("workbench.palette", "Ctrl+Shift+P").when("editorFocus"));
    fs::write(
        directory.join("keybindings.json"),
        keybindings.to_json().expect("keybindings"),
    )
    .expect("keybindings file");

    let layout = Layout::with_tabs(vec![LayoutTab::new("one", "One"), LayoutTab::new("two", "Two")]);
    fs::write(directory.join("layout.json"), layout.to_json().expect("layout")).expect("layout file");
    println!("persist fixtures written to {}", directory.display());
}
