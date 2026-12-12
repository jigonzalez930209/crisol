use super::*;

use std::sync::Arc;

use crate::data::dataset_to_batch;
use arrow::array::{Float64Array, Int64Array, StringArray};
use arrow::datatypes::{DataType, Field, Schema};

#[test]
fn an_unsigned_value_above_i64_max_is_rejected() {
    use arrow::array::ArrayRef;
    let array: ArrayRef = Arc::new(UInt64Array::from(vec![i64::MAX as u64 + 1]));
    assert!(column_from_array("big", &array).is_err());
}

fn batch() -> RecordBatch {
    let schema = Arc::new(Schema::new(vec![
        Field::new("n", DataType::Int64, false),
        Field::new("v", DataType::Float64, false),
        Field::new("name", DataType::Utf8, false),
    ]));
    RecordBatch::try_new(
        schema,
        vec![
            Arc::new(Int64Array::from(vec![1, 2])),
            Arc::new(Float64Array::from(vec![0.5, 1.5])),
            Arc::new(StringArray::from(vec!["a", "b"])),
        ],
    )
    .expect("batch")
}

#[test]
fn a_dataset_round_trips_through_a_batch() {
    let data = Dataset::from_columns([
        Column::floats("x", vec![1.0, f64::NAN]).with_validity([true, false]),
        Column::ints("n", vec![1, 2]),
        Column::text("label", ["a", "b"]),
    ]);
    let batch = dataset_to_batch(&data).expect("batch");
    let restored = dataset_from_batch(&batch).expect("dataset");
    assert_eq!(restored.row_count(), 2);
    assert_eq!(restored.cell(1, 0), crate::data::CellValue::Null);
    assert_eq!(restored.cell(1, 2), crate::data::CellValue::Text("b"));
}

#[test]
fn arrow_ipc_round_trips_through_a_dataset() {
    let batch = batch();
    let mut bytes = Vec::new();
    {
        let mut writer = arrow::ipc::writer::FileWriter::try_new(&mut bytes, &batch.schema()).expect("writer");
        writer.write(&batch).expect("write");
        writer.finish().expect("finish");
    }
    let dataset = read_arrow_ipc(&bytes).expect("read");
    assert_eq!(dataset.row_count(), 2);
    assert_eq!(dataset.cell(1, 0), crate::data::CellValue::Int(2));
    assert_eq!(dataset.cell(0, 2), crate::data::CellValue::Text("a"));
    let source = ArrowSource::from_bytes("test.arrow", &bytes).expect("source");
    assert_eq!(source.schema().len(), 3);
    assert_eq!(source.read_range(1..2).expect("page").row_count(), 1);
}

#[test]
fn large_view_dictionary_and_date64_columns_are_read() {
    use arrow::array::{Date64Array, DictionaryArray, LargeStringArray, StringViewArray};
    use arrow::datatypes::Int32Type;

    let large: ArrayRef = Arc::new(LargeStringArray::from(vec![Some("a"), None]));
    let view: ArrayRef = Arc::new(StringViewArray::from(vec!["b", "c"]));
    let dictionary: ArrayRef = Arc::new(["x", "x"].into_iter().collect::<DictionaryArray<Int32Type>>());
    let date: ArrayRef = Arc::new(Date64Array::from(vec![86_400_000, -1]));
    let read = |array: &ArrayRef| column_from_array("c", array).expect("column");
    assert_eq!(read(&large), Column::text("c", ["a", ""]).with_validity([true, false]));
    assert_eq!(read(&view), Column::text("c", ["b", "c"]));
    assert_eq!(read(&dictionary), Column::categories("c", ["x", "x"]));
    assert_eq!(read(&date), Column::dates("c", vec![1i64, -1]));
}
