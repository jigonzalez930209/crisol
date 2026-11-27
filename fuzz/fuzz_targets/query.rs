//! The query parser must return `Ok` or `Err` for any UTF-8 input, never panic.
#![no_main]

use crisol_core::data::Query;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|bytes: &[u8]| {
    if let Ok(text) = std::str::from_utf8(bytes) {
        let _ = Query::parse(text);
    }
});
