//! Typed guest API for Crisol WebAssembly extensions.

#![allow(unsafe_code)]

/// The kinds accepted by `workbench.host_register`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Contribution {
    /// A command.
    Command = 0,
    /// A panel.
    Panel = 1,
    /// A viewer/file format.
    Viewer = 2,
    /// A plot layer.
    Plot = 3,
}

/// Register a contribution as JSON.
pub fn register(kind: Contribution, json: &str) -> i32 {
    unsafe { host_register(kind as i32, json.as_ptr(), saturating_len(json.len())) }
}

/// Append a log line.
pub fn log(message: &str) -> i32 {
    unsafe { host_log(message.as_ptr(), saturating_len(message.len())) }
}

/// Read the command id passed to `on_command`.
///
/// # Safety
/// `pointer` and `length` must describe the buffer supplied by the host.
pub unsafe fn read_command(pointer: usize, length: usize) -> String {
    if pointer == 0 || length == 0 {
        return String::new();
    }
    let bytes = unsafe { std::slice::from_raw_parts(pointer as *const u8, length) };
    String::from_utf8_lossy(bytes).into_owned()
}

fn saturating_len(length: usize) -> i32 {
    i32::try_from(length).unwrap_or(i32::MAX)
}

#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "workbench")]
unsafe extern "C" {
    fn host_register(kind: i32, pointer: *const u8, length: i32) -> i32;
    fn host_log(pointer: *const u8, length: i32) -> i32;
}

#[cfg(not(target_arch = "wasm32"))]
unsafe fn host_register(_kind: i32, _pointer: *const u8, _length: i32) -> i32 {
    -1
}

#[cfg(not(target_arch = "wasm32"))]
unsafe fn host_log(_pointer: *const u8, _length: i32) -> i32 {
    -1
}
