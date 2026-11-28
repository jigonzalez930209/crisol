//! A headless Crisol session: spec, patches, a keybinding, a workspace, and a query.
//!
//! ```bash
//! cargo run -p crisol-core --example headless
//! ```
#![allow(clippy::expect_used, clippy::indexing_slicing)]

use crisol_core::commands::{Command, CommandRegistry, Key, KeySequence, Modifiers, WhenContext};
use crisol_core::data::{Column, Dataset, Query};
use crisol_core::spec::{HostSpec, Patch, WidgetSpec};
use crisol_core::state::{SessionPaths, Workspace, WorkspaceDocument};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // A spec is data; patches are the only mutation path.
    let mut spec = HostSpec::default();
    let mut json = serde_json::to_value(&spec)?;
    Patch::Set {
        path: "/window/title".to_owned(),
        value: serde_json::json!("Headless Crisol"),
    }
    .apply(&mut json)?;
    assert_eq!(json["window"]["title"], "Headless Crisol");
    spec.widgets = vec![WidgetSpec::Label {
        text: "Hello".to_owned(),
        size: 13.0,
        tone: "default".to_owned(),
        strong: false,
    }];

    // Commands resolve without a window; the caller supplies the time.
    let mut registry = CommandRegistry::new();
    let save = Command::new("file.save", "Save").shortcut("Ctrl+S");
    registry.register(save);
    let chord = KeySequence::parse("Ctrl+S")
        .ok_or("invalid chord")?
        .chords()
        .first()
        .copied()
        .ok_or("empty sequence")?;
    let outcome = registry.handle_key(chord.key, chord.modifiers, 0.0, &WhenContext::new());
    assert_eq!(outcome.command.map(|id| id.to_string()), Some("file.save".to_owned()));
    assert_eq!(Key::S.name(), "S");
    assert_eq!(Modifiers::COMMAND, chord.modifiers);

    // A workspace is versioned, atomic, and headless.
    let directory = std::env::temp_dir().join(format!("crisol-headless-{}", std::process::id()));
    let paths = SessionPaths::new(&directory);
    paths.create()?;
    let mut workspace = Workspace::new();
    workspace.add_document(WorkspaceDocument::new("one", "One"));
    workspace.save(paths.workspace())?;
    let loaded = Workspace::load(paths.workspace())?;
    assert_eq!(loaded, workspace);
    let _ = std::fs::remove_dir_all(&directory);

    // A query reads rows without a UI.
    let data = Dataset::from_columns([
        Column::floats("voltage", vec![0.1, 0.4, 0.2]),
        Column::ints("cycle", vec![1, 2, 3]),
    ]);
    let rows = Query::parse("voltage > 0.15")?.matching_rows(&data);
    assert_eq!(rows, [1, 2]);
    println!(
        "headless: {} widgets, {} docs, rows {:?}",
        spec.widgets.len(),
        loaded.documents.len(),
        rows
    );
    Ok(())
}
