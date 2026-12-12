//! Arrow IPC connector.

use arrow::array::{
    Array, ArrayRef, BooleanArray, Date32Array, Float32Array, Float64Array, Int8Array, Int16Array, Int32Array,
    Int64Array, StringArray, TimestampNanosecondArray, UInt8Array, UInt16Array, UInt32Array, UInt64Array,
};
use arrow::datatypes::DataType;
use arrow::record_batch::RecordBatch;
use std::path::Path;

use super::column::Column;
use super::dataset::Dataset;
use super::source::{ColumnSchema, DataError, DataSource};

/// Read an Arrow IPC file (the `.arrow`/`.feather` file format) into a dataset.
///
/// # Errors
/// When the file is not a valid Arrow IPC file or a column type is unsupported.
/// # Example
///
/// ```
/// use crisol_core::data::read_arrow_ipc;
/// ```
pub fn read_arrow_ipc(bytes: &[u8]) -> Result<Dataset, DataError> {
    let reader = arrow::ipc::reader::FileReader::try_new(std::io::Cursor::new(bytes), None)
        .map_err(|error| DataError::Connector(error.to_string()))?;
    let schema = reader.schema();
    let batches: Vec<RecordBatch> = reader
        .map(|batch| batch.map_err(|error| DataError::Connector(error.to_string())))
        .collect::<Result<_, _>>()?;
    if batches.is_empty() {
        return Ok(Dataset::new());
    }
    let batch =
        arrow::compute::concat_batches(&schema, &batches).map_err(|error| DataError::Connector(error.to_string()))?;
    dataset_from_batch(&batch)
}

/// Convert an Arrow record batch into a typed dataset.
///
/// # Errors
/// When a column type has no dataset representation.
/// # Example
///
/// ```
/// use crisol_core::data::dataset_from_batch;
/// ```
pub fn dataset_from_batch(batch: &RecordBatch) -> Result<Dataset, DataError> {
    let mut columns = Vec::with_capacity(batch.num_columns());
    for (index, field) in batch.schema().fields().iter().enumerate() {
        let array = batch.column(index);
        columns.push(column_from_array(field.name(), array)?);
    }
    Ok(Dataset::from_columns(columns))
}

pub(crate) fn column_from_array(name: &str, array: &ArrayRef) -> Result<Column, DataError> {
    macro_rules! primitive {
        ($array_ty:ty, $variant:ident) => {{
            let values = array
                .as_any()
                .downcast_ref::<$array_ty>()
                .ok_or_else(|| DataError::Unsupported(format!("column `{name}` is not {}", stringify!($array_ty))))?;
            let data: Vec<_> = (0..values.len())
                .map(|row| {
                    if values.is_null(row) {
                        None
                    } else {
                        Some(values.value(row))
                    }
                })
                .collect();
            let valid: Vec<bool> = data.iter().map(Option::is_some).collect();
            let values: Vec<_> = data.into_iter().map(Option::unwrap_or_default).collect();
            let column = Column::$variant(name, values);
            Some(if valid.iter().all(|value| *value) {
                column
            } else {
                column.with_validity(valid)
            })
        }};
    }
    let column = match array.data_type() {
        DataType::Float64 => primitive!(Float64Array, floats),
        DataType::Float32 => {
            let values = array
                .as_any()
                .downcast_ref::<Float32Array>()
                .ok_or_else(|| DataError::Unsupported(format!("column `{name}` is not Float32")))?;
            Some(with_validity(
                Column::floats(
                    name,
                    values
                        .values()
                        .iter()
                        .map(|value| f64::from(*value))
                        .collect::<Vec<_>>(),
                ),
                values,
            ))
        }
        DataType::Int64 => primitive!(Int64Array, ints),
        DataType::Int32 => {
            let values = array
                .as_any()
                .downcast_ref::<Int32Array>()
                .ok_or_else(|| DataError::Unsupported(format!("column `{name}` is not Int32")))?;
            Some(with_validity(
                Column::ints(
                    name,
                    values
                        .values()
                        .iter()
                        .map(|value| i64::from(*value))
                        .collect::<Vec<_>>(),
                ),
                values,
            ))
        }
        DataType::Int16 => {
            let values = array
                .as_any()
                .downcast_ref::<Int16Array>()
                .ok_or_else(|| DataError::Unsupported(format!("column `{name}` is not Int16")))?;
            Some(with_validity(
                Column::ints(
                    name,
                    values
                        .values()
                        .iter()
                        .map(|value| i64::from(*value))
                        .collect::<Vec<_>>(),
                ),
                values,
            ))
        }
        DataType::Int8 => {
            let values = array
                .as_any()
                .downcast_ref::<Int8Array>()
                .ok_or_else(|| DataError::Unsupported(format!("column `{name}` is not Int8")))?;
            Some(with_validity(
                Column::ints(
                    name,
                    values
                        .values()
                        .iter()
                        .map(|value| i64::from(*value))
                        .collect::<Vec<_>>(),
                ),
                values,
            ))
        }
        DataType::UInt64 => {
            let array_values = array
                .as_any()
                .downcast_ref::<UInt64Array>()
                .ok_or_else(|| DataError::Unsupported(format!("column `{name}` is not UInt64")))?;
            let values = array_values
                .values()
                .iter()
                .map(|value| {
                    i64::try_from(*value).map_err(|_| {
                        DataError::Unsupported(format!(
                            "column `{name}` has a value above i64::MAX; cast it to a signed type first"
                        ))
                    })
                })
                .collect::<Result<Vec<_>, _>>()?;
            Some(with_validity(Column::ints(name, values), array_values))
        }
        DataType::UInt32 => {
            let values = array
                .as_any()
                .downcast_ref::<UInt32Array>()
                .ok_or_else(|| DataError::Unsupported(format!("column `{name}` is not UInt32")))?;
            Some(with_validity(
                Column::ints(
                    name,
                    values
                        .values()
                        .iter()
                        .map(|value| i64::from(*value))
                        .collect::<Vec<_>>(),
                ),
                values,
            ))
        }
        DataType::UInt16 => {
            let values = array
                .as_any()
                .downcast_ref::<UInt16Array>()
                .ok_or_else(|| DataError::Unsupported(format!("column `{name}` is not UInt16")))?;
            Some(with_validity(
                Column::ints(
                    name,
                    values
                        .values()
                        .iter()
                        .map(|value| i64::from(*value))
                        .collect::<Vec<_>>(),
                ),
                values,
            ))
        }
        DataType::UInt8 => {
            let values = array
                .as_any()
                .downcast_ref::<UInt8Array>()
                .ok_or_else(|| DataError::Unsupported(format!("column `{name}` is not UInt8")))?;
            Some(with_validity(
                Column::ints(
                    name,
                    values
                        .values()
                        .iter()
                        .map(|value| i64::from(*value))
                        .collect::<Vec<_>>(),
                ),
                values,
            ))
        }
        DataType::Boolean => primitive!(BooleanArray, bools),
        DataType::Utf8 => {
            let values = array
                .as_any()
                .downcast_ref::<StringArray>()
                .ok_or_else(|| DataError::Unsupported(format!("column `{name}` is not Utf8")))?;
            Some(with_validity(
                Column::text(
                    name,
                    values
                        .iter()
                        .map(|value| value.unwrap_or_default().to_owned())
                        .collect::<Vec<_>>(),
                ),
                values,
            ))
        }
        // The string layouts Polars and DuckDB export.
        DataType::LargeUtf8 | DataType::Utf8View => {
            return column_from_array(name, &cast(name, array, &DataType::Utf8)?);
        }
        DataType::Dictionary(_, value) => {
            if matches!(**value, DataType::Utf8 | DataType::LargeUtf8 | DataType::Utf8View) {
                let text = cast(name, array, &DataType::Utf8)?;
                let text = text
                    .as_any()
                    .downcast_ref::<StringArray>()
                    .ok_or_else(|| DataError::Unsupported(format!("column `{name}` is not Utf8")))?;
                let values = text.iter().map(|value| value.unwrap_or_default().to_owned());
                Some(with_validity(
                    Column::categories(name, values.collect::<Vec<_>>()),
                    text,
                ))
            } else {
                return column_from_array(name, &cast(name, array, value)?);
            }
        }
        DataType::Date64 => {
            let values = array
                .as_any()
                .downcast_ref::<arrow::array::Date64Array>()
                .ok_or_else(|| DataError::Unsupported(format!("column `{name}` is not Date64")))?;
            // Milliseconds since the epoch; datasets count days.
            let days = values.values().iter().map(|value| value.div_euclid(86_400_000));
            Some(with_validity(Column::dates(name, days.collect::<Vec<_>>()), values))
        }
        DataType::Date32 => {
            let values = array
                .as_any()
                .downcast_ref::<Date32Array>()
                .ok_or_else(|| DataError::Unsupported(format!("column `{name}` is not Date32")))?;
            Some(with_validity(
                Column::dates(
                    name,
                    values
                        .values()
                        .iter()
                        .map(|value| i64::from(*value))
                        .collect::<Vec<_>>(),
                ),
                values,
            ))
        }
        DataType::Timestamp(unit, _) => {
            use arrow::array::{TimestampMicrosecondArray, TimestampMillisecondArray, TimestampSecondArray};
            use arrow::datatypes::TimeUnit;
            let unsupported = || DataError::Unsupported(format!("column `{name}` is not a timestamp"));
            // Datasets store nanoseconds; scale the other units, saturating on overflow.
            let (raw, factor): (Vec<i64>, i64) = match unit {
                TimeUnit::Second => (
                    array
                        .as_any()
                        .downcast_ref::<TimestampSecondArray>()
                        .ok_or_else(unsupported)?
                        .values()
                        .to_vec(),
                    1_000_000_000,
                ),
                TimeUnit::Millisecond => (
                    array
                        .as_any()
                        .downcast_ref::<TimestampMillisecondArray>()
                        .ok_or_else(unsupported)?
                        .values()
                        .to_vec(),
                    1_000_000,
                ),
                TimeUnit::Microsecond => (
                    array
                        .as_any()
                        .downcast_ref::<TimestampMicrosecondArray>()
                        .ok_or_else(unsupported)?
                        .values()
                        .to_vec(),
                    1_000,
                ),
                TimeUnit::Nanosecond => (
                    array
                        .as_any()
                        .downcast_ref::<TimestampNanosecondArray>()
                        .ok_or_else(unsupported)?
                        .values()
                        .to_vec(),
                    1,
                ),
            };
            let nanoseconds = raw
                .into_iter()
                .map(|value| value.saturating_mul(factor))
                .collect::<Vec<_>>();
            let validity: Vec<bool> = (0..array.len()).map(|row| !array.is_null(row)).collect();
            let column = Column::times(name, nanoseconds);
            Some(if validity.iter().all(|valid| *valid) {
                column
            } else {
                column.with_validity(validity)
            })
        }
        other => return Err(DataError::Unsupported(format!("unsupported Arrow type {other:?}"))),
    };
    column.ok_or_else(|| DataError::Unsupported(format!("column `{name}`")))
}

fn cast(name: &str, array: &ArrayRef, to: &DataType) -> Result<ArrayRef, DataError> {
    arrow::compute::cast(array, to).map_err(|error| DataError::Unsupported(format!("column `{name}`: {error}")))
}

fn with_validity<A: Array>(column: Column, array: &A) -> Column {
    let valid: Vec<bool> = (0..array.len()).map(|row| !array.is_null(row)).collect();
    if valid.iter().all(|value| *value) {
        column
    } else {
        column.with_validity(valid)
    }
}

/// An Arrow IPC file exposed as a paged data source.
/// # Example
///
/// ```
/// use crisol_core::data::ArrowSource;
/// ```
pub struct ArrowSource {
    name: String,
    data: Dataset,
    schema: Vec<ColumnSchema>,
}

impl ArrowSource {
    /// Read an Arrow IPC file from disk.
    ///
    /// # Errors
    /// When the file cannot be read or parsed.
    #[cfg(feature = "threads")]
    pub fn open(path: impl AsRef<Path>) -> Result<Self, DataError> {
        let path = path.as_ref();
        let bytes = super::source::read_limited(path)?;
        Self::from_bytes(
            path.file_name().and_then(|name| name.to_str()).unwrap_or("data.arrow"),
            &bytes,
        )
    }

    /// Read Arrow IPC bytes.
    ///
    /// # Errors
    /// When the bytes are not a valid Arrow IPC file.
    pub fn from_bytes(name: impl Into<String>, bytes: &[u8]) -> Result<Self, DataError> {
        let data = read_arrow_ipc(bytes)?;
        let schema = data.columns().iter().map(ColumnSchema::from_column).collect();
        Ok(Self {
            name: name.into(),
            data,
            schema,
        })
    }

    /// The file name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The parsed data.
    pub fn data(&self) -> &Dataset {
        &self.data
    }
}

impl DataSource for ArrowSource {
    fn schema(&self) -> &[ColumnSchema] {
        &self.schema
    }

    fn row_count(&self) -> usize {
        self.data.row_count()
    }

    fn read_range(&self, range: std::ops::Range<usize>) -> Result<Dataset, DataError> {
        super::source::check_range(&range, self.row_count())?;
        Ok(self.data.slice(range))
    }
}

#[cfg(test)]
mod tests;
