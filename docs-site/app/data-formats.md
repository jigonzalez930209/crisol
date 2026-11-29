---
title: Data formats and connectors
description: Polars, Arrow, Parquet, SQLite, HDF5, NetCDF, and Zarr through the same Dataset API, plus joins, windows, quality checks, and units.
---

# Data formats and connectors

Every connector produces the same `Dataset`: typed columns, a validity mask, units, and
metadata. A widget never knows whether the rows came from a CSV, a Polars frame, or a
NetCDF variable.

## Feature matrix

| Format | Feature on `crisol-core` | Entry point |
|---|---|---|
| CSV / TSV | `csv` | `CsvSource`, `parse_csv` |
| Excel / ODS | `workbook` | `WorkbookSource` |
| Arrow IPC | `arrow` | `ArrowSource`, `read_arrow_ipc` |
| Parquet | `parquet` | `ParquetSource`, `read_parquet_bytes` |
| SQLite | `sqlite` | `SqliteSource`, `read_sqlite` |
| Polars | `polars` | `PolarsSource` |
| HDF5 | `hdf5` | `read_hdf5` |
| NetCDF | `netcdf` | `read_netcdf` |
| Zarr v2 | `zarr` | `read_zarr` |

Scientific readers need `threads`; the feature implies it. The core stays free of egui
with every one of them.

```toml [Cargo.toml]
[dependencies]
crisol-core = { version = "1.3", features = ["polars", "hdf5", "netcdf", "zarr"] }
```

## HDF5, NetCDF, and Zarr

<!-- compile -->
```rust
use crisol_core::data::{read_hdf5, read_netcdf, read_zarr};

fn main() {
    // Each returns a Dataset or a typed DataError; the path is illustrative.
    let _hdf5 = read_hdf5("experiment.h5");
    let _netcdf = read_netcdf("forecast.nc");
    let _zarr = read_zarr("volume.zarr");
}
```

- HDF5 reads every numeric dataset and flattens rank > 2 into named columns.
- NetCDF reads every numeric variable; the variable name becomes the column prefix.
- Zarr v2 supports C-order `<f8`, `<f4`, `<i8`, and `<i4` arrays with no compressor.
  The directory has a `.zarray` metadata file and chunk files.

The repository fixtures live in `crates/crisol-core/tests/scientific.rs`; that test writes
each container and reads it back, so the documented shapes are exercised.

## Polars

`PolarsSource` wraps an in-memory `polars_core::DataFrame` and implements `DataSource`:

```rust
use crisol_core::data::{DataSource, polars::PolarsSource};
use polars_core::prelude::DataFrame;

let source = PolarsSource::new(DataFrame::empty()).expect("empty frame");
assert_eq!(source.row_count(), 0);
let page = source.read_range(0..0).expect("empty page");
assert_eq!(page.row_count(), 0);
```

Unsupported Polars dtypes return `DataError::Unsupported` instead of being stringified.
The conformance suite in `crates/crisol-core/src/data/conformance.rs` checks the same
values through the Polars, CSV, and in-memory paths.

## Arrow, Parquet, and SQLite

<!-- compile -->
```rust
use crisol_core::data::{ArrowSource, ParquetSource, SqliteSource};

fn main() {
    let _arrow = ArrowSource::open("trace.arrow");
    let _parquet = ParquetSource::open("trace.parquet");
    let _sqlite = SqliteSource::open("results.db", "SELECT * FROM runs");
}
```

Arrow and Parquet use the `arrow` crate (with `arrow/ipc` or `arrow/parquet`); SQLite uses
`rusqlite`. The readers bound file size and return `DataError` instead of panicking on a
truncated file. Python and C use the Arrow C Data Interface; wasm uses Arrow IPC. See the
[Python guide](/guide/python) and [Web guide](/guide/web).

## Joins, windows, and pushdown

<!-- run -->
```rust
use crisol_core::data::{
    Column, ColumnType, Dataset, JoinKind, Query, ValidationRule, WindowFunction, diff, join, plan, validate,
    window,
};

fn main() {
    let runs = Dataset::from_columns([
        Column::ints("run", vec![1, 2, 3]),
        Column::floats("signal", vec![0.2, 0.8, 0.4]),
    ]);
    let labels = Dataset::from_columns([
        Column::ints("run", vec![1, 2]),
        Column::text("state", ["done", "failed"]),
    ]);

    let joined = join(&runs, &labels, "run", "run", JoinKind::Left).expect("join");
    assert_eq!(joined.row_count(), 3);

    let ranks = window(&[0.2, 0.8, 0.4], WindowFunction::Rank);
    assert_eq!(ranks, [1.0, 3.0, 2.0]);

    let query = Query::parse("signal > 0.3").expect("query");
    let pushdown = plan(&query, &runs);
    assert_eq!(pushdown.columns, ["signal"]);
    assert_eq!(pushdown.rows, [1, 2]);

    let copy = runs.clone();
    assert!(diff(&runs, &copy).is_empty());
    let issues = validate(
        &runs,
        &[ValidationRule::Column {
            name: "signal".to_owned(),
            kind: ColumnType::Float,
        }],
    );
    assert!(issues.is_empty());
    println!("join, window, pushdown, and validation ok");
}
```

`join` supports `Inner` and `Left`; right columns that collide get a `_right` suffix.
`plan` returns the columns a backend should read and the rows that pass, which is the
pushdown contract for CSV/Parquet/SQLite. `diff` and `validate` are the quality gate before
a report.

## Units and lineage

```rust
use crisol_core::data::{Column, Unit, convert_unit};

let mut voltage = Column::floats("voltage", vec![1.0, 2.0]);
voltage.unit = Some("V".to_owned());
let millivolts = voltage.converted(Unit::parse("mV").expect("unit")).expect("convert");
assert_eq!(millivolts.unit.as_deref(), Some("mV"));
```

Every `Dataset` carries a `Lineage` that survives `slice` and `take`; the viewer and the
report can show where a column came from. `DatasetDiff` records added/removed columns,
changed types, and changed cells.
