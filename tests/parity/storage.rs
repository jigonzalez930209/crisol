//! Atomic storage parity: the same bytes and the same failure behavior (SWAP-02,
//! CORE-DET-04).
#![cfg(feature = "legacy-storage")]

// spec: SWAP-02
use std::path::PathBuf;

use crisol::core::storage;
use crisol::legacy::storage as old;

fn directory(name: &str) -> PathBuf {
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
    std::env::temp_dir().join(format!("crisol-parity-{name}-{}-{thread}", std::process::id()))
}

#[test]
fn both_writers_produce_the_same_files() {
    let root = directory("storage");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("create");
    let old_path = root.join("old.json");
    let core_path = root.join("core.json");
    for (old_bytes, core_bytes) in [(b"one".as_slice(), b"one".as_slice()), (b"two", b"two")] {
        old::atomic_write(&old_path, old_bytes).expect("old write");
        storage::atomic_write(&core_path, core_bytes).expect("core write");
        assert_eq!(
            std::fs::read(&old_path).expect("old"),
            std::fs::read(&core_path).expect("core")
        );
    }
    assert_eq!(std::fs::read_dir(&root).expect("dir").count(), 2);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn both_writers_reject_a_path_without_a_name() {
    let old = old::atomic_write(std::path::Path::new("/"), b"x").expect_err("old");
    let core = storage::atomic_write(std::path::Path::new("/"), b"x").expect_err("core");
    assert_eq!(old, "the path has no file name");
    assert_eq!(core.to_string(), "the path has no file name");
}
