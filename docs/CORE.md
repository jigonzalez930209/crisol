# `crisol-core`: rules, features, and quality gates

This is the human-readable companion to [`CORE_SPEC.md`](CORE_SPEC.md) and
[`../ROADMAP_CORE.md`](../ROADMAP_CORE.md). The spec is normative; this document
explains how the repository satisfies it.

## 1. What the core owns

`crisol-core` is the part of Crisol that works without a window:

| Module | Contents |
|---|---|
| `color` | `Rgba`, the premultiplied sRGB color stored in the same four bytes as `egui::Color32`. |
| `data` | `Dataset`, `Column`, `DataSource`, the query language, joins/windows/pushdown, CSV/workbook/Arrow/Parquet/SQLite/Polars/HDF5/NetCDF/Zarr connectors, streaming, lineage, quality, units, linked selections, pyramids, and the conformance suite. |
| `theme` | Nine palettes, `ThemeId`, `ThemeMode`, WCAG contrast helpers, Theme Studio import/export, and `ANIMATION_TIME`. |
| `metrics` | Every chrome size and `round_to_pixels`. |
| `locale` | The Fluent-shaped dictionaries, placeholders, plurals, and RTL detection. |
| `storage` | Atomic file writes, `SessionPaths`, `Versioned<T>`, and version checks. |
| `time` | `Clock`, `SystemClock`, `ManualClock`, and the wasm `PerformanceClock`. |
| `commands` | `Command`, `CommandRegistry`, `When`, `Key`, `Modifiers`, `KeyChord`, `KeySequence`, and the keybindings file. |
| `spec` | `HostSpec`, every sub-spec, and `Patch`; JSON Schema behind `schema`. |
| `protocol` | `Message`, `Request`, `Response`, `HostEvent`, frames, and data buffers. |
| `extensions` | `ExtensionManifest`, `ApiRange`, `Capability`, and validation. |
| `agent` | `Permissions` and the accessibility tree. |
| `state` | `Documents`, `History`, `CommandJournal` (Python/Rust export), `Macro`, `Layout` (floating panels), `Project`, `Notebook`, `Workspace`, `Recovery`, `Stash`, `HotExit`, and the pure `CloseGuard`. |
| `jobs` | `JobQueue`, `JobHandle`, `Progress`, `CancellationToken`, `Waker`, and `EventQueue`. |
| `error` | The `CoreError` envelope. |

The runtime, the widgets, and the egui adapters stay in `crisol-host`, `crisol-extensions`,
and `crisol-agent`; those crates re-export the core types. Their egui side is opt-in:

- `crisol-host/ui` is opt-in and holds the view, the eframe runner, and `frame`.
- `crisol-extensions/ui` is opt-in and holds the extension manager view.
- `crisol-agent/replay` is opt-in and holds `Automation::replay`, which renders headless
  frames through the host; it implies `ui`.

`crisol-host`, `crisol-extensions`, and `crisol-agent` are headless by default;
`crisol-remote` and the fuzz targets are headless too.
`cargo xtask egui-check` enforces that boundary. Jobs and events are part of the current core; the second headless application is `crisol-headless`.

The UI never names `crisol_core` outside [`src/core.rs`](../src/core.rs) (SWAP-01).
Widgets import the facade (`crate::core`), and `crisol` re-exports the stable paths the
0.1.3 API already had.

## 2. Hard rules

- No `egui`, `eframe`, `epaint`, `emath`, `ecolor`, `winit`, `wgpu`, or `glow`, directly
  or transitively, with any feature set. `cargo xtask core-check` runs the tree guard for
  `--all-features` and for each feature alone.
- `#![forbid(unsafe_code)]` and `#![deny(missing_docs)]`.
- Production code has no `unwrap`, `expect`, `panic!`, `todo!`, `unimplemented!`,
  `unreachable!`, or unchecked indexing. The lints are set in the core manifest; tests
  are exempt.
- Errors are typed, `Send + Sync + 'static`, and implement `std::error::Error`.
- Serialized output is deterministic: `BTreeMap`/`Vec`, sorted where order is not
  semantic, never a `HashMap`.
- Time enters through `Clock`; nothing in the core sleeps.

## 3. Features

```toml
default = ["serde", "data", "storage"]

serde      = ["dep:serde", "dep:serde_json"]
storage    = ["serde"]
data       = []
csv        = ["data"]
workbook   = ["data", "dep:calamine"]
arrow      = ["data", "dep:arrow"]
parquet    = ["arrow", "dep:parquet", "dep:bytes"]
sqlite     = ["data", "dep:rusqlite"]
ring       = ["data"]
channel    = ["data"]
conformance = ["data"]
polars     = ["data", "dep:polars-core"]
hdf5       = ["data", "threads", "dep:hdf5-pure"]
netcdf     = ["data", "threads", "dep:netcdf-reader"]
zarr       = ["data", "threads", "dep:serde_json"]
spec       = ["serde"]
schema     = ["dep:schemars", "spec"]
protocol   = ["serde", "spec", "data"]
extensions = ["serde"]
agent      = ["serde", "spec"]
storage    = ["serde"]
state      = ["serde", "storage"]
jobs       = []
threads    = []
```

With default features the direct dependencies are exactly `serde`, `serde_json`, and
`thiserror` (CORE-DEP-02). Every feature except `sqlite` builds on
`wasm32-unknown-unknown`.

## 4. Quality gates

```bash
cargo xtask core-check        # guard, matrix, wasm, MSRV, docs, deny, package, dry-run
cargo xtask api-lint          # non_exhaustive, Default, and a doctest per public item
cargo xtask spec-check        # every active CORE_SPEC ID is cited by a test
cargo xtask baseline --compare
cargo xtask golden --verify
cargo xtask pixels            # reference container, 1x and 2x
cargo xtask doctor
cargo xtask wasm --size-report
```

`core-check` refuses to skip a step unless `--allow-missing` is passed, and then lists
what it skipped (PLAT-05). The same rule applies to `xtask check`.

The reference pixel environment is Ubuntu 24.04 with Mesa lavapipe, built from
[`xtask/pixels/Dockerfile`](../xtask/pixels/Dockerfile) and tagged with the `Cargo.lock`
hash. Inside it, `kittest.toml` sets `threshold = 0.0` and `max_failed_pixels = 0`; the
snapshot suite runs at 1× and 2× for every theme. macOS and Windows use the PIX-02
tolerance and upload the diff images.

## 5. The parity process (SWAP-02)

Extraction is not a rewrite. For every module:

1. The 0.1.3 implementation stayed behind `#[cfg(feature = "legacy-<module>")]`.
2. `tests/parity/<module>.rs` ran both implementations on the same fixtures and compared
   the bytes. The data, theme, metrics, locale, and storage suites passed in `a9660ce`.
3. The old copies and their features were then deleted in their own commit.

`xtask style-lint` still fails if a `legacy-*` feature is ever added without its parity
test.
The fixtures themselves are frozen from the published tag with
`cargo xtask golden --from v0.1.3`, stored under `tests/fixtures/`, and checked by the
SHA-256 manifest; new code never regenerates them (SWAP-03).

## 6. Pixels

`crisol_core::Rgba` stores exactly the bytes of `egui::Color32` in
`[r, g, b, a]` order, premultiplied. The UI conversion is
`Color32::from_rgba_premultiplied` / `to_array`, so it is a bijection for all 2³² byte
patterns; the exhaustive test runs in the release gate (PIX-COL-01).

The UI keeps a `Theme` adapter with `Color32` fields so existing widgets and the 0.1.3
API do not change. The adapter is built from `crisol_core::theme::Theme` and its
`to_core`/`from_core` pair is a byte copy. The golden fixture freezes all 18 tokens of
all 9 themes (PIX-COL-02); the metrics fixture freezes all 20 sizes (PIX-MET-01).

## 7. Adding a feature to the core

1. Add it behind a feature in `crates/crisol-core/Cargo.toml`; add it to the
   `core-check` matrix.
2. Document every public item and add a doctest (`no_run` for I/O).
3. Add a `#[test]` or integration test citing its `CORE_SPEC` ID in a `// spec:` comment.
4. Run `cargo xtask core-check` and `cargo xtask spec-check`.
5. If it replaces UI code, follow the parity process in §5.
