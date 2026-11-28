# Core quality report

Date: 2026-11-27. Scope: `crisol-core 0.2.0` (phases 1–3: data/theme/storage, commands/keys, and
application state) in the Crisol repository.

## 1. Environment

| Item | Value |
|---|---|
| OS | Linux x86_64 |
| Rust | 1.97.1 (MSRV 1.95 installed) |
| Renderer | Mesa lavapipe (`/usr/share/vulkan/icd.d/lvp_icd.json`) |
| Snapshot policy | `threshold = 0.0`, `max_failed_pixels = 0` |
| Scales | 1× and 2× for every reference |

## 2. Automated gates

Each command was run from the repository root; the log is kept under `target/`.

| # | Command | Result | What it proves |
|---|---|---|---|
| 1 | `cargo fmt --all --check` | PASS | formatting |
| 2 | `cargo clippy --workspace --all-targets -- -D warnings` | PASS | no warnings, no `unwrap`/`expect`/panic in production |
| 3 | `cargo test --workspace` | PASS | 791 scenarios, including the UI, bindings, and core |
| 4 | `cargo xtask core-check` | PASS | dependency guard, feature matrix, wasm, MSRV, docs, deny, package, dry-run publish |
| 5 | `cargo xtask spec-check` | PASS | 51 active requirements are each cited by a test |
| 6 | `cargo xtask golden --verify` | PASS | the four 0.1.3 fixtures match their SHA-256 manifest |
| 7 | `cargo xtask baseline --compare` | PASS | same tests, same 194 snapshot hashes, wasm unchanged |
| 8 | `cargo xtask pixels --local` | PASS | 1× and 2× snapshot suites in both passes |
| 9 | `cargo test --release --test rgba_bijection -- --ignored` | PASS | all 2³² premultiplied byte patterns are a lossless bijection |
| 10 | `cargo xtask wasm --size-report` | PASS | core-only wasm 56,121 bytes (< 400 KB); UI package and `.tgz` built |
| 11 | `cargo xtask doctor` | expected failure | the missing tools are listed with install commands (chromedriver, semver-checks in this machine) |
| 12 | `cargo deny check` | PASS | advisories, bans, licenses, sources |
| 13 | `cargo publish --dry-run -p crisol-core --allow-dirty` | PASS | 50 files, 262.7 KiB, verification build |
| 14 | `cargo test --features legacy-* --test parity-*` | PASS | the old and new implementations agree on the same fixtures (SWAP-02) |
| 15 | `cargo test -p crisol-core --test migrations` | PASS | every versioned format loads, migrates, and round-trips (CORE-DET-03) |
| 16 | `cargo test -p crisol-core --test history_properties` | PASS | 1–200 random commands keep undo/redo exact and failed jumps atomic (CORE-DET-05) |
| 17 | `cargo test -p crisol-core --target wasm32-wasip2 --no-run` | PASS | the core and its tests compile for WASI 0.2 |
| 20 | `cargo xtask fuzz --time 5` | PASS | six parser targets, no panics (ROB-01; 60 s per phase is the full run) |
| 21 | `cargo llvm-cov -p crisol-core --summary-only` | PASS 85.06 % lines | line coverage gate (ROB-05); branch instrumentation needs nightly |
| 18 | `cargo test -p crisol-host --test host` | PASS | spec, patches, protocol, data, and the frozen JSON Schema |
| 19 | `bash crates/crisol-c/check.sh` | PASS | the C ABI header and the library build (PLAT-08) |
| 22 | `cargo run -p crisol-core --example headless` | PASS | spec + patch + command + workspace + query without egui |
| 23 | `cargo xtask api-lint` | PASS | 240 public items: `#[non_exhaustive]`, `Default`, and one example each (CORE-API-02/07) |
| 24 | `cargo test --doc -p crisol-core --all-features` | PASS | 240 doctests |
| 25 | `cargo test -p crisol-core --test errors` | PASS | every error is `thiserror`, `Send + Sync + 'static` (CORE-API-03) |

## 3. Manual review

- **API surface.** Every public path used in 0.1.3 was imported by `tests/reexports.rs`.
  The core names no egui type; the only `Color32` use is the deliberate UI adapter.
  `api-lint` checks all 240 public items over rustdoc JSON: growable enums and
  public-field structs are non-exhaustive (fixed-size value types are reviewed and
  listed), configuration structs implement `Default`, and every item has a doctest.
- **Dependencies.** `cargo tree -p crisol-core --all-features` contains no `egui`,
  `eframe`, `epaint`, `emath`, `ecolor`, `winit`, `wgpu`, or `glow`. Default features
  show only `serde`, `serde_json`, and `thiserror` at depth 1.
- **Colors.** All 18 tokens of all 9 themes were compared token by token against
  `tests/fixtures/theme/golden-0.1.3.json`. The `Rgba` conversion was reviewed against
  `Color32`'s premultiplication formula and then swept exhaustively.
- **Pixels.** The existing 1× PNGs were not modified by the extraction (`git status`
  showed no ` M` PNG); the only PNG changes are the new 2× references and the six new
  theme posters. Stale `plot-types` references from a removed docs scene were deleted.
- **Data.** CSV, workbook, Arrow, Parquet, and SQLite connectors keep their 512 MiB /
  row / cell limits. `read_limited` bounds a growing file with `take`. Query recursion
  is capped at 64 levels; `when` recursion at 64 levels.
- **Storage.** A failed flush leaves the previous file untouched and removes the
  temporary. Concurrent writers get distinct temporary names.
- **Localization.** The locale name is restricted to `[A-Za-z0-9-_]`, so a settings
  value cannot choose a path.
- **Docs.** `docs/CORE.md` was read against the manifest and the spec; every command in
  it exists and is dispatched by `xtask`.

## 4. Known gaps

Phase 5 is green except branch coverage and `miri`: jobs/events, fuzz, the 85 % line
coverage gate, the API lint, every-item doctests, and the typed-error test pass. Branch
coverage needs a nightly instrumented run, `miri` was not installed, and the Go
conformance client could not run because `go` is not installed. The 1.0 publication and
`cargo-semver-checks` remain. `MIGRATION_CORE.md` and the headless example are written;
`crisol-core 1.0.0` is not published. `ThemeState` still lives in
the UI as an adapter on top of the core tokens. The phase 1–3 IDs are green; phase 4+
IDs are not activated in `xtask spec-check` yet.

## 5. Sign-off

| Role | Evidence |
|---|---|
| Automated suite | table §2, logs in `target/` |
| Pixel review | `pixels --local`, `snapshot_manifest`, `rgba_bijection` |
| Data review | `golden --verify`, parity tests, `data_budget` / `stream_budget` |
| Release review | `core-check`, dry-run publish, `golden-manifest.json` |
