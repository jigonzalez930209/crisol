//! Storage edge cases for the native target.

#![cfg(all(not(target_family = "wasm"), not(miri), feature = "threads"))]

//! Extra storage branches: version checks, missing names, and a write that cannot
//! create its temporary file.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;

use crisol_core::storage::{StorageError, atomic_write, check_version, read_to_string};

#[test]
fn version_checks_reject_newer_files() {
    assert!(check_version(1, 2).is_ok());
    assert!(matches!(check_version(2, 1), Err(StorageError::Read(_))));
}

#[test]
fn a_path_without_a_name_is_rejected() {
    assert_eq!(atomic_write(Path::new(""), b"x"), Err(StorageError::NoFileName));
}

#[test]
fn a_write_to_a_directory_fails_and_keeps_the_target() {
    let directory = std::env::temp_dir().join(format!("crisol-storage-{}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("directory");
    assert!(atomic_write(&directory, b"x").is_err());
    let target = directory.join("data.json");
    atomic_write(&target, b"payload").expect("write");
    atomic_write(&target, b"second").expect("replace");
    assert_eq!(read_to_string(&target).expect("read"), "second");
    let _ = std::fs::remove_dir_all(directory);
}

#[test]
fn reading_a_missing_file_is_an_error() {
    let path = std::env::temp_dir().join(format!("crisol-missing-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&path);
    assert!(matches!(read_to_string(&path), Err(StorageError::Read(_))));
}
