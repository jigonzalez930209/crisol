//! A JSON round-trip for every public data and theme type (CORE-API-05).
#![cfg(feature = "serde")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

// spec: CORE-API-05
use crisol_core::color::Rgba;
use crisol_core::data::{
    Bounds, Column, ColumnSchema, ColumnType, ColumnValues, DataValue, Dataset, LinkHub, LinkMode, LinkSelection,
    StreamMode, StreamingSeries, Trigger,
};
use crisol_core::theme::{Theme, ThemeId, ThemeMode};

fn json_round_trip<T>(value: &T)
where
    T: serde::Serialize + serde::de::DeserializeOwned,
{
    let json = serde_json::to_string(value).expect("serialize");
    let back: T = serde_json::from_str(&json).expect("deserialize");
    let again = serde_json::to_string(&back).expect("serialize again");
    assert_eq!(json, again);
}

fn round_trip<T>(value: &T)
where
    T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
{
    let json = serde_json::to_string(value).expect("serialize");
    let back: T = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(&back, value, "{json}");
}

#[test]
fn colors_and_themes_round_trip() {
    for color in [
        Rgba::TRANSPARENT,
        Rgba::BLACK,
        Rgba::WHITE,
        Rgba::from_rgb(0x1f, 0x23, 0x28),
        Rgba::from_rgba_unmultiplied(0xff, 0x00, 0x00, 0x80),
    ] {
        round_trip(&color);
    }
    for id in ThemeId::ALL {
        round_trip(&id);
        round_trip(&Theme::for_id(id));
    }
    for mode in [ThemeMode::Light, ThemeMode::Dark] {
        round_trip(&mode);
    }
}

#[test]
fn every_column_kind_round_trips() {
    for column in [
        Column::floats("f", vec![1.0, 2.0]).with_unit("V"),
        Column::ints("i", vec![1, 2]),
        Column::bools("b", vec![true, false]),
        Column::text("t", ["a", "b"]),
        Column::dates("d", vec![1, 2]),
        Column::times("time", vec![3, 4]),
        Column::categories("c", ["x", "y"]),
    ] {
        round_trip(&column);
        round_trip(&column.kind());
        round_trip(&column.values);
    }
    for value in [
        DataValue::Null,
        DataValue::Float(1.5),
        DataValue::Int(2),
        DataValue::Bool(true),
        DataValue::Text("x".to_owned()),
        DataValue::Date(3),
        DataValue::Time(4),
    ] {
        round_trip(&value);
    }
}

#[test]
fn datasets_and_schemas_round_trip() {
    let mut data = Dataset::from_columns([
        Column::floats("x", vec![1.0, 2.0]).with_validity([true, false]),
        Column::ints("n", vec![3, 4]),
    ]);
    data.set_metadata("source", "test");
    round_trip(&data);
    let schema: Vec<ColumnSchema> = data.columns().iter().map(ColumnSchema::from_column).collect();
    round_trip(&schema);
    round_trip(&ColumnType::Category);
    round_trip(&ColumnValues::Int(std::sync::Arc::from([1_i64, 2])));
}

#[test]
fn streaming_and_linking_round_trip() {
    for mode in [StreamMode::Live, StreamMode::Frozen] {
        round_trip(&mode);
    }
    round_trip(&Trigger::rising(1.5));
    round_trip(&Trigger::falling(2.0));
    let mut series = StreamingSeries::new(4);
    series.push([1.0, 2.0]);
    series.push([2.0, 3.0]);
    json_round_trip(&series);
    round_trip(&LinkMode::Highlight);
    round_trip(&LinkMode::Filter);
    round_trip(&LinkMode::Isolate);
    let mut selection = LinkSelection::default();
    selection.rows.insert(3);
    selection.source = Some("table".to_owned());
    round_trip(&selection);
    json_round_trip(&LinkHub::new("main"));
    round_trip(&Bounds::from_corners([0.0, 0.0], [1.0, 1.0]));
}
