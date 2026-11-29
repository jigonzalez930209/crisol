//! The workbook reader must return `Ok` or `Err` for any file, never panic.
//!
//! `WorkbookSource` reads from a path and picks the format by extension, so each input is
//! written to a per-process scratch file under every supported extension.
#![no_main]

use crisol_core::data::WorkbookSource;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|bytes: &[u8]| {
    let Ok(directory) = tempfile::Builder::new().prefix("crisol-fuzz-").tempdir() else {
        return;
    };
    for extension in ["xlsx", "xls", "ods"] {
        let path = directory.path().join(format!("input.{extension}"));
        if std::fs::write(&path, bytes).is_ok() {
            let _ = WorkbookSource::open(&path);
        }
    }
});
