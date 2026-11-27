//! The key and `when` parsers must reject arbitrary text without panicking.
#![no_main]

use crisol_core::commands::{Key, KeySequence, When};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|bytes: &[u8]| {
    if let Ok(text) = std::str::from_utf8(bytes) {
        let _ = Key::from_name(text);
        let _ = KeySequence::parse(text);
        let _ = When::parse(text);
    }
});
