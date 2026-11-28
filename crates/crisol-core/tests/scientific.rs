//! HDF5, NetCDF, and Zarr readers.

#![allow(clippy::expect_used, clippy::unwrap_used)]

#[allow(dead_code)]
fn directory(name: &str) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!("crisol-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).expect("directory");
    path
}

#[cfg(feature = "hdf5")]
#[test]
fn hdf5_datasets_become_columns() {
    use crisol_core::data::{CellValue, read_hdf5};
    let path = directory("hdf5").join("data.h5");
    let mut builder = hdf5_pure::FileBuilder::new();
    builder.create_dataset("v").with_f64_data(&[1.0, 2.0, 3.0]);
    builder.write(&path).expect("write");
    let data = read_hdf5(&path).expect("read");
    assert_eq!(data.row_count(), 3);
    assert_eq!(data.cell(2, 0), CellValue::Float(3.0));
    let _ = std::fs::remove_dir_all(path.parent().unwrap_or(&path));
}

#[cfg(feature = "netcdf")]
#[test]
fn netcdf_variables_become_columns() {
    use crisol_core::data::{CellValue, read_netcdf};
    let path = directory("netcdf").join("data.nc");
    let mut builder = netcdf_writer::NcFileBuilder::new();
    let n = builder.add_dimension("n", 3).expect("dimension");
    let v = builder.add_variable::<f64>("v", &[n]).expect("variable");
    builder.write_variable(v, &[1.0, 2.0, 3.0]).expect("write variable");
    let (_, bytes) = builder
        .to_vec(netcdf_writer::NcWriteOptions::default())
        .expect("encode");
    std::fs::write(&path, bytes).expect("file");
    let data = read_netcdf(&path).expect("read");
    assert_eq!(data.row_count(), 3);
    assert_eq!(data.cell(2, 0), CellValue::Float(3.0));
    let _ = std::fs::remove_dir_all(path.parent().unwrap_or(&path));
}

#[cfg(feature = "zarr")]
#[test]
fn a_zarr_v2_array_becomes_columns() {
    use crisol_core::data::{CellValue, read_zarr};
    let path = directory("zarr");
    let array = path.join("array.zarr");
    std::fs::create_dir_all(&array).expect("array");
    std::fs::write(
        array.join(".zarray"),
        r#"{"zarr_format":2,"shape":[3],"chunks":[3],"dtype":"<f8","compressor":null,"fill_value":null,"order":"C","filters":null,"dimension_separator":"."}"#,
    )
    .expect("metadata");
    let bytes = [1.0f64, 2.0, 3.0]
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect::<Vec<_>>();
    std::fs::write(array.join("0"), bytes).expect("chunk");
    let data = read_zarr(&array).expect("read");
    assert_eq!(data.row_count(), 3);
    assert_eq!(data.cell(2, 0), CellValue::Float(3.0));
    let _ = std::fs::remove_dir_all(path);
}
