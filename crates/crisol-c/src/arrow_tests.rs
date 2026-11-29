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
