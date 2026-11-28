//! A minimal Crisol extension.

use crisol_extension_sdk::{Contribution, log, read_command, register};

#[unsafe(no_mangle)]
pub extern "C" fn init() -> i32 {
    register(
        Contribution::Command,
        r#"{"id":"__EXTENSION_ID__.run","title":"__EXTENSION_TITLE__"}"#,
    );
    0
}

#[unsafe(no_mangle)]
pub extern "C" fn on_command(pointer: i32, length: i32) -> i32 {
    let id = unsafe { read_command(pointer as usize, length as usize) };
    log(&format!("ran {id}"));
    0
}
