#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

//! The same workspace serializes to the same bytes in every thread (CORE-DET-01).

use std::collections::BTreeMap;

use crisol::ThemeId;
use crisol::app::{EditorGroupId, Layout, SplitDirection, Workspace, WorkspaceDocument, WorkspacePlotView};
use sha2::{Digest, Sha256};

fn workspace() -> Workspace {
    let mut workspace = Workspace::new();
    workspace.theme = ThemeId::OneDarkProDarker;
    workspace.explorer = vec!["src".to_owned(), "tests".to_owned()];
    workspace.sidebar_width = 311.5;
    workspace.bottom_height = 222.0;
    workspace.panels.output = true;
    workspace.add_document(WorkspaceDocument::new("one", "One"));
    let mut second = WorkspaceDocument::new("two", "Two");
    second.dirty = true;
    second.path = Some("src/two.rs".into());
    second.payload = serde_json::json!({"cursor": 7, "scroll": 0.25});
    workspace.add_document(second);
    workspace.set_active(1);
    workspace.layout.split(EditorGroupId(0), SplitDirection::Horizontal);
    workspace
        .plot_views
        .insert("main".to_owned(), WorkspacePlotView::new([0.0, 10.0], [-1.0, 1.0]));
    let mut layouts: BTreeMap<String, Layout> = BTreeMap::new();
    layouts.insert("a".to_owned(), Layout::single());
    layouts.insert("z".to_owned(), Layout::single());
    workspace.named_layouts.extend(layouts);
    workspace
}

fn hash(json: &str) -> String {
    let digest = Sha256::digest(json.as_bytes());
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

// spec: CORE-DET-01
#[test]
fn one_hundred_threaded_serializations_have_the_same_hash() {
    let workspace = workspace();
    let expected = hash(&workspace.to_json().expect("serialize"));
    let mut handles = Vec::new();
    for _ in 0..8 {
        let workspace = workspace.clone();
        handles.push(std::thread::spawn(move || {
            let mut hashes = Vec::with_capacity(100);
            for _ in 0..100 {
                hashes.push(hash(&workspace.to_json().expect("serialize")));
            }
            hashes
        }));
    }
    for handle in handles {
        for hash in handle.join().expect("thread") {
            assert_eq!(hash, expected);
        }
    }
}

#[test]
fn the_serialized_order_is_sorted_not_hashed() {
    let first = workspace().to_json().expect("first");
    let second = workspace().to_json().expect("second");
    assert_eq!(first, second);
    // BTreeMap keys are written in sorted order; a HashMap would vary across processes.
    let a = first.find("\"a\"").expect("named layout a");
    let z = first.find("\"z\"").expect("named layout z");
    assert!(a < z);
}
