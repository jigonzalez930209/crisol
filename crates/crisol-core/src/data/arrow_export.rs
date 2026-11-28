//! Dataset ↔ Arrow record batch and IPC export.

use std::sync::Arc;

use arrow::array::{
    ArrayRef, BooleanArray, Date32Array, Float64Array, Int64Array, StringArray, TimestampNanosecondArray,
};
use arrow::datatypes::{DataType, Field, Schema};
use arrow::record_batch::RecordBatch;

use super::dataset::Dataset;
use super::source::DataError;

/// Write a dataset as an Arrow IPC file.
///
/// # Errors
/// When Arrow rejects the batch or the writer fails.
/// # Example
///
/// ```
/// use crisol_core::data::{Column, Dataset, write_arrow_ipc};
///
/// let data = Dataset::from_columns([Column::ints("n", vec![1, 2])]);
/// assert!(!write_arrow_ipc(&data).expect("ipc").is_empty());
/// ```
pub fn write_arrow_ipc(data: &Dataset) -> Result<Vec<u8>, DataError> {
    let batch = dataset_to_batch(data)?;
    let mut bytes = Vec::new();
    {
        let mut writer = arrow::ipc::writer::FileWriter::try_new(&mut bytes, &batch.schema())
            .map_err(|error| DataError::Connector(error.to_string()))?;
        writer
            .write(&batch)
            .map_err(|error| DataError::Connector(error.to_string()))?;
        writer
            .finish()
            .map_err(|error| DataError::Connector(error.to_string()))?;
    }
    Ok(bytes)
}

/// Convert a dataset into an Arrow record batch (zero-copy for the column buffers
/// when the dataset was built from Arrow).
///
/// # Errors
/// When Arrow rejects the schema or an array length.
/// # Example
///
/// ```
/// use crisol_core::data::{Column, Dataset, dataset_to_batch};
///
/// let data = Dataset::from_columns([Column::ints("n", vec![1, 2])]);
/// let batch = dataset_to_batch(&data).expect("batch");
/// assert_eq!(batch.num_rows(), 2);
/// ```
pub fn dataset_to_batch(data: &Dataset) -> Result<RecordBatch, DataError> {
    let mut fields = Vec::with_capacity(data.width());
    let mut arrays: Vec<ArrayRef> = Vec::with_capacity(data.width());
    for column in data.columns() {
        let validity = column.validity.as_deref();
        let field = Field::new(
            &column.name,
            match column.kind() {
                super::column::ColumnType::Float => DataType::Float64,
                super::column::ColumnType::Int => DataType::Int64,
                super::column::ColumnType::Bool => DataType::Boolean,
                super::column::ColumnType::Text | super::column::ColumnType::Category => DataType::Utf8,
                super::column::ColumnType::Date => DataType::Date32,
                super::column::ColumnType::Time => DataType::Timestamp(arrow::datatypes::TimeUnit::Nanosecond, None),
            },
            validity.is_some(),
        );
        fields.push(field);
        arrays.push(match &column.values {
            super::column::ColumnValues::Float(values) => Arc::new(Float64Array::from(
                values
                    .iter()
                    .enumerate()
                    .map(|(index, value)| {
                        validity
                            .is_none_or(|valid| valid.get(index).copied().unwrap_or(true))
                            .then_some(*value)
                    })
                    .collect::<Vec<_>>(),
            )) as ArrayRef,
            super::column::ColumnValues::Int(values)
            | super::column::ColumnValues::Date(values)
            | super::column::ColumnValues::Time(values) => {
                let optional = values
                    .iter()
                    .enumerate()
                    .map(|(index, value)| {
                        validity
                            .is_none_or(|valid| valid.get(index).copied().unwrap_or(true))
                            .then_some(*value)
                    })
                    .collect::<Vec<_>>();
                match column.kind() {
                    super::column::ColumnType::Date => Arc::new(Date32Array::from(
                        optional
                            .into_iter()
                            .map(|value| value.map(|value| value as i32))
                            .collect::<Vec<_>>(),
                    )) as ArrayRef,
                    super::column::ColumnType::Time => Arc::new(TimestampNanosecondArray::from(optional)) as ArrayRef,
                    _ => Arc::new(Int64Array::from(optional)) as ArrayRef,
                }
            }
            super::column::ColumnValues::Bool(values) => Arc::new(BooleanArray::from(
                values
                    .iter()
                    .enumerate()
                    .map(|(index, value)| {
                        validity
                            .is_none_or(|valid| valid.get(index).copied().unwrap_or(true))
                            .then_some(*value)
                    })
                    .collect::<Vec<_>>(),
            )) as ArrayRef,
            super::column::ColumnValues::Text(values) | super::column::ColumnValues::Category(values) => {
                Arc::new(StringArray::from(
                    values
                        .iter()
                        .enumerate()
                        .map(|(index, value)| {
                            validity
                                .is_none_or(|valid| valid.get(index).copied().unwrap_or(true))
                                .then_some(value.as_str())
                        })
                        .collect::<Vec<_>>(),
                )) as ArrayRef
            }
        });
    }
    RecordBatch::try_new(Arc::new(Schema::new(fields)), arrays).map_err(|error| DataError::Connector(error.to_string()))
}
