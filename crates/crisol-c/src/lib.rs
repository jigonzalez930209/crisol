//! The C ABI.
//!
//! Every returned string is allocated with `CString::into_raw` and must be released with
//! [`crisol_string_free`]. Errors are stored per thread and read with [`crisol_last_error`].
//!
//! Every entry point catches Rust panics: a failure returns `-1` or `NULL` and records
//! the panic message instead of aborting the C, Go, or Python process.

use std::cell::RefCell;
use std::ffi::{CStr, CString, c_char, c_int};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;

use arrow::array::{Array, StructArray};
use arrow::ffi::{FFI_ArrowArray, FFI_ArrowSchema};
use arrow::record_batch::RecordBatch;
use crisol_core::data::{dataset_from_batch, dataset_to_batch};
use crisol_host::{Host, HostSpec, Patch};

/// The opaque C host handle.
pub struct CrisolHost {
    host: Mutex<Option<Host>>,
}

thread_local! {
    static LAST_ERROR: RefCell<CString> = RefCell::new(CString::default());
}

fn set_error(message: impl Into<String>) {
    // An interior NUL would make `CString::new` fail and drop the whole message.
    let text = message.into().replace('\0', "\u{FFFD}");
    // A destructor may call this after the Rust TLS has been destroyed; never panic
    // across the C boundary in that case.
    let _ = LAST_ERROR.try_with(|slot| {
        if let Ok(mut slot) = slot.try_borrow_mut() {
            *slot = CString::new(text).unwrap_or_default();
        }
    });
}

fn text(value: &str) -> *mut c_char {
    match CString::new(value) {
        Ok(value) => value.into_raw(),
        Err(_) => {
            set_error("the result contains an interior NUL");
            std::ptr::null_mut()
        }
    }
}

fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(message) = payload.downcast_ref::<&str>() {
        (*message).to_owned()
    } else if let Some(message) = payload.downcast_ref::<String>() {
        message.clone()
    } else {
        "panic".to_owned()
    }
}

/// Run `body`, turning a panic into `fallback` plus `crisol_last_error`.
fn guarded<T>(fallback: T, body: impl FnOnce() -> T) -> T {
    match catch_unwind(AssertUnwindSafe(body)) {
        Ok(value) => value,
        Err(payload) => {
            set_error(format!("panic: {}", panic_message(&*payload)));
            fallback
        }
    }
}

/// Read a null-terminated UTF-8 argument.
///
/// # Safety
/// `pointer` must be null or point to a valid null-terminated string.
unsafe fn utf8<'a>(pointer: *const c_char, name: &str) -> Option<&'a str> {
    if pointer.is_null() {
        set_error(format!("{name} is null"));
        return None;
    }
    match unsafe { CStr::from_ptr(pointer) }.to_str() {
        Ok(value) => Some(value),
        Err(error) => {
            set_error(format!("{name} is not valid UTF-8: {error}"));
            None
        }
    }
}

/// Create a host from a spec.
///
/// # Safety
/// `spec_json` must be a valid, null-terminated UTF-8 string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn crisol_host_new(spec_json: *const c_char) -> *mut CrisolHost {
    guarded(std::ptr::null_mut(), || {
        let Some(json) = (unsafe { utf8(spec_json, "spec_json") }) else {
            return std::ptr::null_mut();
        };
        let spec = match HostSpec::from_json(json) {
            Ok(spec) => spec,
            Err(error) => {
                set_error(error);
                return std::ptr::null_mut();
            }
        };
        match Host::new(spec) {
            Ok(host) => Box::into_raw(Box::new(CrisolHost {
                host: Mutex::new(Some(host)),
            })),
            Err(error) => {
                set_error(error.to_string());
                std::ptr::null_mut()
            }
        }
    })
}

/// Free a host.
///
/// # Safety
/// `host` must come from [`crisol_host_new`] and not be used afterwards.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn crisol_host_free(host: *mut CrisolHost) {
    guarded((), || {
        if !host.is_null() {
            drop(unsafe { Box::from_raw(host) });
        }
    });
}

/// Apply a patch.
///
/// # Safety
/// `host` must be a live handle and `patch_json` a null-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn crisol_host_apply_patch(host: *mut CrisolHost, patch_json: *const c_char) -> c_int {
    guarded(-1, || {
        let Some(host) = (unsafe { host.as_ref() }) else {
            set_error("host is null");
            return -1;
        };
        let Some(json) = (unsafe { utf8(patch_json, "patch_json") }) else {
            return -1;
        };
        let patch: Patch = match serde_json::from_str(json) {
            Ok(patch) => patch,
            Err(error) => {
                set_error(error.to_string());
                return -1;
            }
        };
        let mut guard = host.host.lock().unwrap_or_else(|error| error.into_inner());
        let Some(host) = guard.as_mut() else {
            set_error("the host was consumed by crisol_host_run");
            return -1;
        };
        match host.apply(&patch) {
            Ok(()) => 0,
            Err(error) => {
                set_error(error.to_string());
                -1
            }
        }
    })
}

/// Register a dataset from the Arrow C Data Interface.
///
/// # Safety
/// `host` must be a live handle, `name` a valid C string, and `array`/`schema` must
/// follow the Arrow C Data Interface. The call consumes `array`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn crisol_host_set_dataset_arrow(
    host: *mut CrisolHost,
    name: *const c_char,
    array: *mut FFI_ArrowArray,
    schema: *const FFI_ArrowSchema,
) -> c_int {
    guarded(-1, || {
        let Some(host) = (unsafe { host.as_ref() }) else {
            set_error("host is null");
            return -1;
        };
        let Some(name) = (unsafe { utf8(name, "name") }) else {
            return -1;
        };
        if array.is_null() || schema.is_null() {
            set_error("Arrow array and schema are required");
            return -1;
        }
        if !(array as usize).is_multiple_of(std::mem::align_of::<FFI_ArrowArray>())
            || !(schema as usize).is_multiple_of(std::mem::align_of::<FFI_ArrowSchema>())
        {
            set_error("Arrow array or schema is not aligned");
            return -1;
        }
        let array = unsafe { std::ptr::replace(array, FFI_ArrowArray::empty()) };
        if array.release().is_none() {
            set_error("Arrow array has no release callback");
            return -1;
        }
        let schema = unsafe { &*schema };
        if schema.release().is_none() {
            set_error("Arrow schema has no release callback");
            return -1;
        }
        let data = match unsafe { arrow::ffi::from_ffi(array, schema) } {
            Ok(data) => data,
            Err(error) => {
                set_error(error.to_string());
                return -1;
            }
        };
        let batch = RecordBatch::from(StructArray::from(data));
        let dataset = match dataset_from_batch(&batch) {
            Ok(dataset) => dataset,
            Err(error) => {
                set_error(error.to_string());
                return -1;
            }
        };
        let mut guard = host.host.lock().unwrap_or_else(|error| error.into_inner());
        let Some(host) = guard.as_mut() else {
            set_error("the host was consumed by crisol_host_run");
            return -1;
        };
        if let Err(error) = host.try_set_dataset(name, dataset) {
            set_error(error.to_string());
            return -1;
        }
        0
    })
}

/// Export a registered dataset through the Arrow C Data Interface.
///
/// # Safety
/// `host` must be live, `name` valid, and the output pointers writable. The caller owns
/// the returned structs and must release them with the Arrow release callback.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn crisol_host_dataset_arrow(
    host: *mut CrisolHost,
    name: *const c_char,
    array: *mut FFI_ArrowArray,
    schema: *mut FFI_ArrowSchema,
) -> c_int {
    guarded(-1, || {
        let Some(host) = (unsafe { host.as_ref() }) else {
            set_error("host is null");
            return -1;
        };
        let Some(name) = (unsafe { utf8(name, "name") }) else {
            return -1;
        };
        if array.is_null() || schema.is_null() {
            set_error("Arrow output pointers are required");
            return -1;
        }
        if !(array as usize).is_multiple_of(std::mem::align_of::<FFI_ArrowArray>())
            || !(schema as usize).is_multiple_of(std::mem::align_of::<FFI_ArrowSchema>())
        {
            set_error("Arrow output pointers are not aligned");
            return -1;
        }
        let guard = host.host.lock().unwrap_or_else(|error| error.into_inner());
        let Some(host) = guard.as_ref() else {
            set_error("the host was consumed by crisol_host_run");
            return -1;
        };
        let Some(dataset) = host.dataset(name) else {
            set_error(format!("dataset `{name}` is not registered"));
            return -1;
        };
        let batch = match dataset_to_batch(dataset) {
            Ok(batch) => batch,
            Err(error) => {
                set_error(error.to_string());
                return -1;
            }
        };
        let struct_array = StructArray::new(batch.schema().fields().clone(), batch.columns().to_vec(), None);
        let data = struct_array.into_data();
        let (arrow_array, arrow_schema) = match arrow::ffi::to_ffi(&data) {
            Ok(value) => value,
            Err(error) => {
                set_error(error.to_string());
                return -1;
            }
        };
        unsafe {
            std::ptr::write(array, arrow_array);
            std::ptr::write(schema, arrow_schema);
        }
        0
    })
}

/// The current spec.
///
/// # Safety
/// `host` must be a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn crisol_host_spec(host: *mut CrisolHost) -> *mut c_char {
    guarded(std::ptr::null_mut(), || {
        let Some(host) = (unsafe { host.as_ref() }) else {
            set_error("host is null");
            return std::ptr::null_mut();
        };
        let guard = host.host.lock().unwrap_or_else(|error| error.into_inner());
        let Some(host) = guard.as_ref() else {
            set_error("the host was consumed by crisol_host_run");
            return std::ptr::null_mut();
        };
        match serde_json::to_string(host.json()) {
            Ok(json) => text(&json),
            Err(error) => {
                set_error(error.to_string());
                std::ptr::null_mut()
            }
        }
    })
}

/// Drain events as a JSON array.
///
/// # Safety
/// `host` must be a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn crisol_host_poll_events(host: *mut CrisolHost) -> *mut c_char {
    guarded(std::ptr::null_mut(), || {
        let Some(host) = (unsafe { host.as_ref() }) else {
            set_error("host is null");
            return std::ptr::null_mut();
        };
        let mut guard = host.host.lock().unwrap_or_else(|error| error.into_inner());
        let Some(host) = guard.as_mut() else {
            set_error("the host was consumed by crisol_host_run");
            return std::ptr::null_mut();
        };
        match serde_json::to_string(&host.poll_events()) {
            Ok(json) => text(&json),
            Err(error) => {
                set_error(error.to_string());
                std::ptr::null_mut()
            }
        }
    })
}

/// Run one headless frame.
///
/// # Safety
/// `host` must be a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn crisol_host_frame(host: *mut CrisolHost) -> *mut c_char {
    guarded(std::ptr::null_mut(), || {
        let Some(host) = (unsafe { host.as_ref() }) else {
            set_error("host is null");
            return std::ptr::null_mut();
        };
        let mut guard = host.host.lock().unwrap_or_else(|error| error.into_inner());
        let Some(host) = guard.as_mut() else {
            set_error("the host was consumed by crisol_host_run");
            return std::ptr::null_mut();
        };
        match serde_json::to_string(&host.frame()) {
            Ok(json) => text(&json),
            Err(error) => {
                set_error(error.to_string());
                std::ptr::null_mut()
            }
        }
    })
}

/// Run the native window. Consumes the host state.
///
/// # Safety
/// `host` must be a live handle; it can only be run once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn crisol_host_run(host: *mut CrisolHost) -> c_int {
    guarded(-1, || {
        let Some(host) = (unsafe { host.as_ref() }) else {
            set_error("host is null");
            return -1;
        };
        let mut guard = host.host.lock().unwrap_or_else(|error| error.into_inner());
        let Some(host) = guard.take() else {
            set_error("the host was already run");
            return -1;
        };
        drop(guard);
        match host.run() {
            Ok(()) => 0,
            Err(error) => {
                set_error(error.to_string());
                -1
            }
        }
    })
}

/// The HostSpec JSON Schema.
#[unsafe(no_mangle)]
pub extern "C" fn crisol_host_schema() -> *mut c_char {
    guarded(std::ptr::null_mut(), || {
        match serde_json::to_string_pretty(&HostSpec::schema()) {
            Ok(json) => text(&json),
            Err(error) => {
                set_error(error.to_string());
                std::ptr::null_mut()
            }
        }
    })
}

/// The ABI version.
#[unsafe(no_mangle)]
pub extern "C" fn crisol_host_version() -> *const c_char {
    concat!(env!("CARGO_PKG_VERSION"), "\0").as_ptr().cast()
}

/// Free a string returned by this library.
///
/// # Safety
/// `text` must come from one of the `crisol_*` functions that returns a string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn crisol_string_free(text: *mut c_char) {
    guarded((), || {
        if !text.is_null() {
            drop(unsafe { CString::from_raw(text) });
        }
    });
}

/// The last error for this thread.
#[unsafe(no_mangle)]
pub extern "C" fn crisol_last_error() -> *const c_char {
    LAST_ERROR
        .try_with(|slot| slot.try_borrow().map_or(std::ptr::null(), |slot| slot.as_ptr()))
        .unwrap_or_else(|_| c"".as_ptr())
        .cast_mut()
}

/// Trigger a panic through the C boundary. Test-only.
#[cfg(test)]
#[unsafe(no_mangle)]
pub extern "C" fn crisol_test_panic() -> c_int {
    guarded(-1, || panic!("test panic across the C ABI"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_across_the_c_boundary_returns_an_error() {
        assert_eq!(crisol_test_panic(), -1);
        let message = unsafe { CStr::from_ptr(crisol_last_error()) }
            .to_str()
            .expect("utf-8 error");
        assert!(message.contains("test panic across the C ABI"), "{message}");
    }

    #[test]
    fn invalid_utf8_is_rejected() {
        let pointer = unsafe { crisol_host_new(c"\xff".as_ptr()) };
        assert!(pointer.is_null());
        let message = unsafe { CStr::from_ptr(crisol_last_error()) }
            .to_str()
            .expect("utf-8 error");
        assert!(message.contains("not valid UTF-8"), "{message}");
    }
}

#[cfg(test)]
mod arrow_tests;
