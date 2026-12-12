use super::*;
use crisol_core::data::{Column, Dataset};
#[test]
fn an_arrow_dataset_round_trips_through_the_c_abi() {
    let dataset = Dataset::from_columns([Column::ints("n", vec![1, 2, 3])]);
    let batch = dataset_to_batch(&dataset).expect("batch");
    let array = StructArray::new(batch.schema().fields().clone(), batch.columns().to_vec(), None);
    let data = array.into_data();
    let (arrow_array, arrow_schema) = arrow::ffi::to_ffi(&data).expect("ffi");
    let spec = r#"{"version":1,"widgets":[]}"#;
    let host = unsafe { crisol_host_new(std::ffi::CString::new(spec).expect("cstring").as_ptr()) };
    assert!(!host.is_null());
    let name = std::ffi::CString::new("numbers").expect("name");
    let status = unsafe {
        crisol_host_set_dataset_arrow(host, name.as_ptr(), Box::into_raw(Box::new(arrow_array)), &arrow_schema)
    };
    assert_eq!(status, 0, "set_dataset");
    let mut out_array = std::mem::MaybeUninit::<FFI_ArrowArray>::uninit();
    let mut out_schema = std::mem::MaybeUninit::<FFI_ArrowSchema>::uninit();
    let status =
        unsafe { crisol_host_dataset_arrow(host, name.as_ptr(), out_array.as_mut_ptr(), out_schema.as_mut_ptr()) };
    assert_eq!(status, 0, "dataset_arrow");
    unsafe { crisol_host_free(host) };
}

#[test]
fn a_dataset_over_budget_is_an_error_with_a_message() {
    let dataset = Dataset::from_columns([Column::ints("n", vec![1])]);
    let spec = c"{\"version\":1,\"widgets\":[]}";
    let host = unsafe { crisol_host_new(spec.as_ptr()) };
    let set = |name: &str| {
        let batch = dataset_to_batch(&dataset).expect("batch");
        let array = StructArray::new(batch.schema().fields().clone(), batch.columns().to_vec(), None);
        let (array, schema) = arrow::ffi::to_ffi(&array.into_data()).expect("ffi");
        let name = std::ffi::CString::new(name).expect("name");
        let array = Box::into_raw(Box::new(array));
        let status = unsafe { crisol_host_set_dataset_arrow(host, name.as_ptr(), array, &schema) };
        // The call moved the contents out; only the box is left to free.
        drop(unsafe { Box::from_raw(array) });
        status
    };
    let refused = (0..2000).find(|index| set(&format!("d{index}")) != 0);
    assert!(refused.is_some(), "the host accepted more datasets than its budget");
    let error = unsafe { std::ffi::CStr::from_ptr(crisol_last_error()) };
    assert!(error.to_string_lossy().contains("datasets"), "{error:?}");
    unsafe { crisol_host_free(host) };
}
