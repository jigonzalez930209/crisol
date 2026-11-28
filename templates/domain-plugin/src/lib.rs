//! A field-specific Crisol plugin: commands, a panel, and a plot layer.

use crisol_extension_sdk::{Contribution, log, read_command, register};

#[unsafe(no_mangle)]
pub extern "C" fn init() -> i32 {
    register(
        Contribution::Command,
        r#"{"id":"domain.run","title":"Run domain analysis"}"#,
    );
    register(
        Contribution::Panel,
        r#"{"id":"domain.panel","title":"Domain"}"#,
    );
    register(
        Contribution::Plot,
        r#"{"id":"domain.layer","title":"Domain layer"}"#,
    );
    0
}

#[unsafe(no_mangle)]
pub extern "C" fn on_command(pointer: i32, length: i32) -> i32 {
    let id = unsafe { read_command(pointer as usize, length as usize) };
    log(&format!("domain plugin ran {id}"));
    0
}
