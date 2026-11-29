# Core quality report

> **Historical snapshot.** This document records a past audit or release plan. It is kept
> for traceability; the current state is `crisol 1.13.0` and `crisol-core 1.3.0`, and the
> current guides live in `docs-site/`.


Date: 2026-11-28. Scope: `crisol-core 1.0.0` (phases 1–5: data/theme/storage, commands/keys,
application state, spec/protocol/extensions/agent, and jobs/events), the `crisol 1.1.0`
egui boundary, and the `crisol 1.2.0` headless defaults in the Crisol repository.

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
| 20 | `cargo xtask fuzz --time 60` | PASS | six parser targets, 910k–4.5M runs each, no panics (ROB-01) |
| 21 | `cargo llvm-cov -p crisol-core --summary-only` | PASS 89.5 % lines | line coverage gate (ROB-05) |
| 26 | `cargo +nightly llvm-cov -p crisol-core --branch --summary-only` | PASS 75.1 % branches | branch coverage gate (ROB-05) |
| 27 | `cargo +nightly miri test -p crisol-core --no-default-features --features serde,data` | PASS | UB check under Miri (ROB-06) |
| 28 | `cargo semver-checks check-release -p crisol-core --baseline-rev a9660ce --release-type major` | PASS | 0.1.3 → 1.0.0 semver check |
| 29 | `GO=/tmp/go/bin/go bash clients/go/check.sh` | PASS | Go conformance client against the host |
| 30 | Release core workflow run 46093374090 | PASS | tag, dry-run, publish, GitHub Release, install from crates.io |
| 31 | `cargo add crisol-core@1.0.0` in `/tmp/crisol-verify` | PASS | fresh project runs the published crate |
| 32 | Release workflow run 46099064585 (`v1.0.0`) | PASS | 8 crates, wheels, PyPI, npm, docs, GitHub Release |
| 33 | `cargo add crisol@1.0.0` in `/tmp/crisol-ui-verify` | PASS | UI 1.0.0 resolves to core 1.0.0 |
| 34 | `cargo test -p crisol-core --target wasm32-wasip2` with wasmtime | PASS | full wasip2 suite executed, not just compiled |
| 35 | 1 h fuzz campaign (six targets, parallel) | PASS | csv 42.1M, workbook 6.5M, query 20.2M, persist 78.9M, keybindings 164.6M, spec 166.5M runs; no crashes (ROB-01) |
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

All phase 1–7 gates are green, including branch coverage, `miri`, the Go client, the API
freeze, and the core/UI publications. `ThemeState` is split into pure core state plus a UI
adapter. `crisol-core 1.0.0` is published on crates.io from tag `crisol-core-v1.0.0`, and
`crisol 1.0.0` plus the bindings from tag `v1.0.0`; both have a GitHub Release and were
installed and run from the registries in fresh projects.

## 5. `crisol 1.1.0`: the egui boundary

Date: 2026-11-28. The UI line moved to `1.1.0`; `crisol-core` and the chemistry plugins
remain on `1.0.0`.

| Check | Result | Evidence |
|---|---|---|
| `cargo test --workspace` | PASS | 93 test binaries, including the host UI and headless suites |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS | no warnings |
| `cargo xtask check --allow-missing` | PASS | fmt, style, clippy, docs, tests, template, egui-check, C ABI, deny, semver, MSRV |
| `cargo xtask egui-check` | PASS | headless host, extensions, agent, remote, core, and fuzz trees contain no egui |
| Release workflow 46136141570 (`v1.1.0`) | PASS | 5 UI-line crates, wheels, PyPI, npm, docs, GitHub Release, verify-published |
| Fresh headless project (`/tmp/crisol-110-verify`) | PASS | published host/extensions/agent/remote compile and run; `cargo tree` has no egui |
| Fresh UI project (`/tmp/crisol-ui-110-verify`) | PASS | `crisol 1.1.0` resolves to `crisol-core 1.0.0` and runs |
| npm / PyPI / docs | PASS | `crisol@1.1.0`, `crisol-workbench==1.1.0`, docs HTTP 200 |

## 6. `crisol 1.2.0`: headless defaults

Date: 2026-11-28. `crisol-host` defaults to no features; `crisol-extensions` defaults to
the wasm runtime without egui; `crisol-agent` keeps `ui` for `Automation::replay` and is
headless with `default-features = false`.

| Check | Result | Evidence |
|---|---|---|
| Local package builds | PASS | workspace, host default/full, extensions default/all, wasm, C ABI, Python wheel |
| `npm run build` in `crates/crisol-wasm` | PASS | wasm-pack, schema types, npm package |
| `cargo test --workspace` | PASS | 93 test binaries; headless host/extensions by default |
| `cargo test -p crisol-host -p crisol-extensions --all-features` | PASS | UI tests and component render |
| Release rehearsal 46141804356 (`main`) | PASS | docs, npm, wasm, wheels, all build jobs |
| Release workflow 46142453998 (`v1.2.0`) | PASS | 5 UI-line crates, wheels, PyPI, npm, docs, GitHub Release |
| Fresh published defaults (`/tmp/crisol-120-verify`) | PASS | host/extensions/remote/agent-headless run; `cargo tree` has no egui |
| 1.7 headless defaults | PASS | agent `default = []`; `Automation::replay` behind `replay` |
| Published sidecar | PASS | `cargo install crisol-host@1.2.0`; `--schema` and `--version` headless |
| crates.io / npm / PyPI / docs | PASS | `1.2.0` UI line, `1.0.0` core/chemistry, docs HTTP 200 |

## 7. `crisol 1.7.0`: the crate split

Date: 2026-11-28. `crisol-plot-core 1.3.0`, `crisol-ui-kit 1.4.0`, `crisol-plot 1.5.0`,
and `crisol-viewer 1.6.0` sit under the workbench. `crisol-agent` defaults to no features;
`Automation::replay` moved behind `replay`.

| Check | Result | Evidence |
|---|---|---|
| `cargo xtask check --allow-missing` | PASS | fmt, style-lint, module-tree, clippy, doc, tests, template, C ABI, deny, semver major-mode, MSRV 1.95 |
| `cargo test --workspace --all-features` | PASS | 97 test binaries, including the moved plot and viewer suites |
| Plot snapshots | PASS | same PNG content in `crates/crisol-plot/tests/snapshots` |
| `cargo xtask egui-check` | PASS | `crisol-plot-core` and every headless service crate |
| Re-export compatibility | PASS | `tests/api_reexports.rs` imports 368 paths and exercises `PlotState` |
| `cargo xtask golden --verify` | PASS | 4 fixtures from v0.1.3 |

## 8. Sign-off

| Role | Evidence |
|---|---|
| Automated suite | table §2, logs in `target/` |
| Pixel review | `pixels --local`, `snapshot_manifest`, `rgba_bijection` |
| Data review | `golden --verify`, parity tests, `data_budget` / `stream_budget` |
| Release review | `core-check`, dry-run publish, `golden-manifest.json` |
