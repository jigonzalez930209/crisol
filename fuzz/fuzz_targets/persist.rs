//! Every versioned persisted format must reject or accept arbitrary text, never panic.
#![no_main]

use crisol_core::commands::Keybindings;
use crisol_core::state::{CommandJournal, Layout, Stash, Workspace};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|bytes: &[u8]| {
    if let Ok(text) = std::str::from_utf8(bytes) {
        let _ = Workspace::from_json(text);
        let _ = Stash::from_json(text);
        let _ = CommandJournal::from_json(text);
        let _ = Layout::from_json(text);
        let _ = Keybindings::from_json(text);
    }
});
