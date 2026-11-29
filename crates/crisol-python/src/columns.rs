use crisol::data::Column;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

pub(crate) fn column_from_object(name: &str, value: &Bound<'_, PyAny>) -> PyResult<Column> {
    if let Ok((dtype, bytes)) = value.extract::<(String, Bound<'_, PyBytes>)>() {
        return encoded_column(name, &dtype, bytes.as_bytes());
    }
    if let Ok(values) = value.extract::<Vec<Option<bool>>>() {
        return Ok(optional_column(values, |values| Column::bools(name, values)));
    }
    if let Ok(values) = value.extract::<Vec<Option<i64>>>() {
        return Ok(optional_column(values, |values| Column::ints(name, values)));
    }
    if let Ok(values) = value.extract::<Vec<Option<f64>>>() {
        return Ok(optional_column(values, |values| Column::floats(name, values)));
    }
    if let Ok(values) = value.extract::<Vec<Option<String>>>() {
        return Ok(optional_column(values, |values| Column::text(name, values)));
    }
    Err(PyValueError::new_err(format!(
        "column `{name}` is not an encoded array, a numeric sequence, a boolean sequence, or a string sequence"
    )))
}

/// Decode the little-endian NumPy dtype string and the raw bytes from `tobytes()`.
pub(crate) fn encoded_column(name: &str, dtype: &str, bytes: &[u8]) -> PyResult<Column> {
    let dtype = dtype.trim_start_matches(['<', '=', '|']);
    if let Some(dtype) = dtype.strip_prefix('>') {
        return Err(PyValueError::new_err(format!(
            "big-endian dtype `>{dtype}` is not supported; call `astype` with a native dtype first"
        )));
    }
    let width = match dtype {
        "f8" | "i8" | "u8" => 8,
        "f4" | "i4" | "u4" => 4,
        "i2" | "u2" => 2,
        _ => 1,
    };
    // `chunks_exact` would silently drop a trailing partial value.
    if !bytes.len().is_multiple_of(width) {
        return Err(PyValueError::new_err(format!(
            "column `{name}` has {} bytes, which is not a multiple of the {width}-byte `{dtype}` width",
            bytes.len()
        )));
    }
    let column = match dtype {
        "f8" => Column::floats(name, chunks::<8>(bytes).map(f64::from_le_bytes).collect::<Vec<_>>()),
        "f4" => Column::floats(
            name,
            chunks::<4>(bytes)
                .map(|chunk| f64::from(f32::from_le_bytes(chunk)))
                .collect::<Vec<_>>(),
        ),
        "i8" => Column::ints(name, chunks::<8>(bytes).map(i64::from_le_bytes).collect::<Vec<_>>()),
        "i4" => Column::ints(
            name,
            chunks::<4>(bytes)
                .map(|chunk| i64::from(i32::from_le_bytes(chunk)))
                .collect::<Vec<_>>(),
        ),
        "i2" => Column::ints(
            name,
            chunks::<2>(bytes)
                .map(|chunk| i64::from(i16::from_le_bytes(chunk)))
                .collect::<Vec<_>>(),
        ),
        "i1" => Column::ints(
            name,
            bytes.iter().map(|byte| i64::from(*byte as i8)).collect::<Vec<_>>(),
        ),
        "u8" => Column::ints(
            name,
            chunks::<8>(bytes)
                .map(|chunk| {
                    i64::try_from(u64::from_le_bytes(chunk)).map_err(|_| {
                        PyValueError::new_err(format!(
                            "column `{name}` has a value above i64::MAX; cast it to a signed dtype first"
                        ))
                    })
                })
                .collect::<PyResult<Vec<_>>>()?,
        ),
        "u4" => Column::ints(
            name,
            chunks::<4>(bytes)
                .map(|chunk| i64::from(u32::from_le_bytes(chunk)))
                .collect::<Vec<_>>(),
        ),
        "u2" => Column::ints(
            name,
            chunks::<2>(bytes)
                .map(|chunk| i64::from(u16::from_le_bytes(chunk)))
                .collect::<Vec<_>>(),
        ),
        "u1" => Column::ints(name, bytes.iter().map(|byte| i64::from(*byte)).collect::<Vec<_>>()),
        "b1" | "?" => Column::bools(name, bytes.iter().map(|byte| *byte != 0).collect::<Vec<_>>()),
        other => {
            return Err(PyValueError::new_err(format!(
                "unsupported dtype `{other}`; expected f8, f4, i8, i4, i2, i1, u8, u4, u2, u1, or b1"
            )));
        }
    };
    Ok(column)
}

pub(crate) fn chunks<const N: usize>(bytes: &[u8]) -> impl Iterator<Item = [u8; N]> + '_ {
    bytes.chunks_exact(N).map(move |chunk| {
        let mut buffer = [0u8; N];
        buffer.copy_from_slice(chunk);
        buffer
    })
}

pub(crate) fn optional_column<T: Default>(values: Vec<Option<T>>, make: impl FnOnce(Vec<T>) -> Column) -> Column {
    let validity: Vec<bool> = values.iter().map(Option::is_some).collect();
    let has_nulls = validity.iter().any(|valid| !valid);
    let values: Vec<T> = values.into_iter().map(Option::unwrap_or_default).collect();
    let column = make(values);
    if has_nulls {
        column.with_validity(validity)
    } else {
        column
    }
}
