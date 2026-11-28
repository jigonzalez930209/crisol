//! The core reproduces the fixtures frozen from Crisol 0.1.3 (SWAP-03, PIX-COL-02,
//! PIX-MET-01, CORE-KEY-04).
//!
//! The fixtures live at the workspace root and are never regenerated from this code.
//! The legacy copies were kept behind `legacy-*` features until the parity suite in
//! `a9660ce` proved both implementations byte-identical, then deleted (SWAP-02).
//! `cargo xtask golden --verify` checks their SHA-256 manifest.

#![cfg(all(feature = "serde", not(miri)))]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use std::path::PathBuf;

use crisol_core::data::{Column, Dataset, Query};
use crisol_core::metrics;
use crisol_core::theme::{Theme, ThemeId};

fn fixture(path: &str) -> serde_json::Value {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let text = std::fs::read_to_string(root.join("tests/fixtures").join(path)).expect("fixture file");
    serde_json::from_str(&text).expect("fixture JSON")
}

// spec: PIX-COL-02, SWAP-02, SWAP-03
#[test]
fn every_theme_token_matches_the_0_1_3_fixture() {
    let fixture = fixture("theme/golden-0.1.3.json");
    let themes = fixture.as_array().expect("array");
    assert_eq!(themes.len(), ThemeId::ALL.len());
    for (entry, id) in themes.iter().zip(ThemeId::ALL) {
        assert_eq!(entry["id"], id.as_setting());
        assert_eq!(entry["mode"], id.mode().as_setting());
        let theme = Theme::for_id(id);
        let tokens = entry["tokens"].as_object().expect("tokens");
        assert_eq!(tokens.len(), 18);
        for (name, color) in theme.tokens() {
            let expected = tokens.get(name).and_then(|value| value.as_str()).expect("token");
            assert_eq!(color.to_hex(), expected, "{id:?} {name}");
        }
    }
}

// spec: PIX-MET-01
#[test]
fn every_metric_matches_the_0_1_3_fixture() {
    let fixture = fixture("metrics/golden-0.1.3.json");
    let metrics = fixture.as_object().expect("object");
    assert_eq!(metrics.len(), 20);
    for (name, value) in metrics::ALL {
        let expected = metrics.get(name).and_then(serde_json::Value::as_f64).expect("metric");
        assert_eq!(f64::from(value), expected, "{name}");
    }
}

#[test]
fn query_results_match_the_0_1_3_fixture() {
    let fixture = fixture("query/golden-0.1.3.json");
    let data = Dataset::from_columns([
        Column::floats("voltage", vec![0.1, 0.4, 0.2, f64::NAN])
            .with_unit("V")
            .with_validity([true, true, true, false]),
        Column::ints("cycle", vec![1, 2, 3, 4]),
        Column::text("name", ["alpha", "beta", "gamma", "delta"]),
        Column::bools("ok", vec![true, false, true, false]),
    ]);
    let cases = fixture["cases"].as_array().expect("cases");
    assert!(!cases.is_empty());
    for case in cases {
        let source = case["query"].as_str().expect("query");
        let expected: Vec<usize> = case["rows"]
            .as_array()
            .expect("rows")
            .iter()
            .map(|row| row.as_u64().expect("row") as usize)
            .collect();
        let query = Query::parse(source).expect("query parses");
        assert_eq!(query.matching_rows(&data), expected, "query {source}");
    }
}
