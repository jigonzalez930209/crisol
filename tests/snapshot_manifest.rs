#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

//! Every snapshot has a 1× and a 2× reference, and every theme has its two posters
//! (PIX-03, PIX-04). This test does not rasterize; it checks the committed references.

use std::path::{Path, PathBuf};

use crisol::ThemeId;

fn pngs(directory: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(directory)
        .expect("snapshot directory")
        .map(|entry| entry.expect("entry").path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "png"))
        // egui_kittest leaves these beside a reference that failed or was updated.
        .filter(|path| {
            let name = stem(path);
            ![".new", ".old", ".diff"].iter().any(|suffix| name.ends_with(suffix))
        })
        .collect();
    files.sort();
    files
}

fn stem(path: &Path) -> String {
    path.file_stem()
        .and_then(|stem| stem.to_str())
        .expect("file name")
        .to_owned()
}

/// Width and height from the PNG header.
fn size(path: &Path) -> [u32; 2] {
    let bytes = std::fs::read(path).expect("snapshot");
    let read = |at: usize| u32::from_be_bytes(bytes[at..at + 4].try_into().expect("PNG header"));
    [read(16), read(20)]
}

// spec: PIX-03
#[test]
fn every_snapshot_has_a_hidpi_pair() {
    for directory in [
        "tests/snapshots",
        "tests/snapshots/doc-scenes",
        "crates/crisol-plot/tests/snapshots",
    ] {
        let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join(directory);
        let files = pngs(&directory);
        assert!(!files.is_empty(), "{} has no snapshots", directory.display());
        for file in &files {
            let name = stem(file);
            if name.ends_with("@2x") {
                continue;
            }
            let doubles = file.with_file_name(format!("{name}@2x.png"));
            assert!(doubles.is_file(), "{} has no @2x pair", file.display());
            let bytes = std::fs::metadata(&doubles).expect("metadata").len();
            assert!(bytes > 0, "{} is empty", doubles.display());
            assert_eq!(
                size(&doubles),
                size(file).map(|side| side * 2),
                "{} is not twice the size of its 1x reference",
                doubles.display()
            );
        }
    }
}

// spec: PIX-04
#[test]
fn every_theme_has_the_two_posters() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots");
    for id in ThemeId::ALL {
        for family in ["workbench", "components"] {
            for suffix in ["", "@2x"] {
                let name = format!("{family}-{}{suffix}.png", id.as_setting());
                let path = directory.join(&name);
                assert!(path.is_file(), "missing {}", path.display());
            }
        }
    }
}

#[test]
fn no_snapshot_is_empty() {
    for directory in ["tests/snapshots", "tests/snapshots/doc-scenes"] {
        let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join(directory);
        for file in pngs(&directory) {
            let bytes = std::fs::metadata(&file).expect("metadata").len();
            assert!(bytes > 0, "{} is empty", file.display());
        }
    }
}
