//! Query language tests.

use super::ast::{compare, values_equal};
use super::*;
use crate::data::{Column, DataValue};

fn data() -> Dataset {
    Dataset::from_columns([
        Column::floats("voltage", vec![0.1, 0.4, 0.2, 0.5]),
        Column::ints("cycle", vec![1, 2, 3, 4]),
        Column::text("state", ["idle", "run", "run", "idle"]),
    ])
}

#[test]
fn parses_and_filters_comparisons() {
    let query = Query::parse("voltage > 0.3 && cycle in 2..5").expect("query");
    assert_eq!(query.matching_rows(&data()), [1, 3]);
    let query = Query::parse("state == \"run\" && !(cycle < 3)").expect("query");
    assert_eq!(query.matching_rows(&data()), [2]);
}

#[test]
fn memberships_and_booleans() {
    let query = Query::parse("cycle in [1, 4] || state == 'run'").expect("query");
    assert_eq!(query.matching_rows(&data()), [0, 1, 2, 3]);
    let query = Query::parse("voltage").expect("query");
    assert_eq!(query.matching_rows(&data()), [0, 1, 2, 3]);
    let query = Query::parse("missing == null").expect("query");
    assert_eq!(query.matching_rows(&data()).len(), 4);
}

#[test]
fn errors_have_offsets() {
    let error = Query::parse("voltage >").expect_err("missing value");
    assert!(error.offset() > 0);
    assert!(Query::parse("voltage = 1").is_err());
    assert!(Query::parse("(voltage > 1").is_err());
    assert!(Query::parse("voltage > 1 &&").is_err());
}

#[test]
fn text_and_ranges_compare_by_value() {
    assert!(values_equal(&DataValue::Int(1), &DataValue::Float(1.0)));
    assert!(compare(&DataValue::Text("b".to_owned()), &DataValue::Text("a".to_owned())).is_some());
    let query = Query::parse("state in [\"run\"]").expect("query");
    assert_eq!(query.matching_rows(&data()), [1, 2]);
}

#[test]
fn deeply_nested_or_long_expressions_are_rejected() {
    let brackets = format!("x in {}1{}", "[".repeat(10_000), "]".repeat(10_000));
    assert!(Query::parse(&brackets).is_err());
    let chain = vec!["x == 1"; 10_000].join(" && ");
    assert!(Query::parse(&chain).is_err());
}

#[test]
fn many_operators_in_a_row_are_not_nesting() {
    let query = (0..200)
        .map(|value| format!("x == {value}"))
        .collect::<Vec<_>>()
        .join(" || ");
    let data = Dataset::from_columns([Column::ints("x", vec![150i64, 500])]);
    assert_eq!(Query::parse(&query).expect("query").matching_rows(&data), [0]);
}

#[test]
fn large_integers_compare_exactly() {
    let data = Dataset::from_columns([Column::ints(
        "id",
        vec![9_007_199_254_740_992i64, 9_007_199_254_740_993],
    )]);
    let rows = |text: &str| Query::parse(text).expect("query").matching_rows(&data);
    assert_eq!(rows("id == 9007199254740993"), [1]);
    assert_eq!(rows("id > 9007199254740992"), [1]);
}
