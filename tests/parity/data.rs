//! Data parity: the legacy 0.1.3 module and the core produce the same bytes (SWAP-02).
#![cfg(feature = "legacy-data")]

// spec: SWAP-02
use crisol::core::data as core;
use crisol::core::data::DataSource as _;
use crisol::legacy::data as old;
use crisol::legacy::data::DataSource as _;

fn old_data() -> old::Dataset {
    old::Dataset::from_columns([
        old::Column::floats("voltage", vec![0.1, 0.4, 0.2, f64::NAN])
            .with_unit("V")
            .with_validity([true, true, true, false]),
        old::Column::ints("cycle", vec![1, 2, 3, 4]),
        old::Column::text("name", ["alpha", "beta", "gamma", "delta"]),
        old::Column::bools("ok", vec![true, false, true, false]),
    ])
}

fn core_data() -> core::Dataset {
    core::Dataset::from_columns([
        core::Column::floats("voltage", vec![0.1, 0.4, 0.2, f64::NAN])
            .with_unit("V")
            .with_validity([true, true, true, false]),
        core::Column::ints("cycle", vec![1, 2, 3, 4]),
        core::Column::text("name", ["alpha", "beta", "gamma", "delta"]),
        core::Column::bools("ok", vec![true, false, true, false]),
    ])
}

fn json<T: serde::Serialize>(value: &T) -> serde_json::Value {
    serde_json::to_value(value).expect("serialize")
}

#[test]
fn datasets_serialize_identically() {
    assert_eq!(json(&old_data()), json(&core_data()));
}

#[test]
fn slices_and_statistics_match() {
    let old = old_data();
    let core = core_data();
    assert_eq!(json(&old.slice(1..3)), json(&core.slice(1..3)));
    assert_eq!(json(&old.take(&[3, 1, 2])), json(&core.take(&[3, 1, 2])));
    for index in 0..4 {
        let old_stats = old.stats(index).expect("old stats");
        let core_stats = core.stats(index).expect("core stats");
        assert_eq!(old_stats.count, core_stats.count, "column {index}");
        assert_eq!(old_stats.nulls, core_stats.nulls, "column {index}");
        assert_eq!(old_stats.min, core_stats.min, "column {index}");
        assert_eq!(old_stats.max, core_stats.max, "column {index}");
        assert_eq!(old_stats.mean, core_stats.mean, "column {index}");
    }
    assert_eq!(old.xy_pairs("cycle", "voltage"), core.xy_pairs("cycle", "voltage"));
}

#[test]
fn queries_match_row_for_row() {
    let old = old_data();
    let core = core_data();
    for text in [
        "voltage > 0.15",
        "cycle >= 2 && cycle < 4",
        "name == \"beta\" || name == \"gamma\"",
        "!(name == \"alpha\") && ok",
        "cycle in 1..3",
        "name in [\"delta\", \"alpha\"]",
        "voltage != null",
    ] {
        let old_query = old::Query::parse(text).expect("old query");
        let core_query = core::Query::parse(text).expect("core query");
        assert_eq!(
            old_query.matching_rows(&old),
            core_query.matching_rows(&core),
            "query {text}"
        );
    }
}

#[test]
fn csv_and_ring_sources_match() {
    let text = "voltage,cycle,name,ok\n0.1,1,alpha,true\n0.4,2,beta,false\n";
    let old_csv = old::CsvSource::parse("test.csv", text, old::CsvOptions::csv()).expect("old csv");
    let core_csv = core::CsvSource::parse("test.csv", text, core::CsvOptions::csv()).expect("core csv");
    assert_eq!(json(&old_csv.data()), json(&core_csv.data()));
    assert_eq!(json(&old_csv.schema().to_vec()), json(&core_csv.schema().to_vec()));

    let mut old_ring = old::RingBuffer::new(2, old_csv.schema().to_vec());
    let mut core_ring = core::RingBuffer::new(2, core_csv.schema().to_vec());
    for (voltage, cycle, name, ok) in [(1.0, 1, "a", true), (2.0, 2, "b", false), (3.0, 3, "c", true)] {
        old_ring
            .push([
                old::DataValue::Float(voltage),
                old::DataValue::Int(cycle),
                old::DataValue::Text(name.to_owned()),
                old::DataValue::Bool(ok),
            ])
            .expect("old push");
        core_ring
            .push([
                core::DataValue::Float(voltage),
                core::DataValue::Int(cycle),
                core::DataValue::Text(name.to_owned()),
                core::DataValue::Bool(ok),
            ])
            .expect("core push");
    }
    assert_eq!(json(&old_ring.snapshot()), json(&core_ring.snapshot()));
}
