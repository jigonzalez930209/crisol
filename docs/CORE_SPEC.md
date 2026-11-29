# `crisol-core` specification and acceptance criteria

> **Historical snapshot.** This document records a past audit or release plan. It is kept
> for traceability; the current state is `crisol 1.13.0` and `crisol-core 1.3.0`, and the
> current guides live in `docs-site/`.


> **Status:** normative. It accompanies [`ROADMAP_CORE.md`](../ROADMAP_CORE.md): the roadmap
> says *what is done and in which order*; this document says *what must hold* and *which
> test proves it*. A phase is not finished while one of its requirements lacks a green test.
>
> **Execution status (2026-11-27):** phase 1 complete and phase 2 (commands/keys)
> extracted. The active IDs of both phases are cited by a test and pass in
> `cargo xtask spec-check`; the report is in [`CORE_QA.md`](CORE_QA.md).
>
> The words **MUST**, **MUST NOT**, and **MAY** are to be read as in RFC 2119.
> Every requirement has a stable identifier (`CORE-DEP-01`). Tests cite that identifier
> in their name or in a `// spec: CORE-DEP-01` comment, and `cargo xtask spec-check`
> fails if an active requirement has no test citing it.

## 0. Baseline (2026-11-27, Crisol 0.1.3 published)

What exists today and **must not get worse** during the extraction:

| Surface | Current measure | Where |
|---|---|---|
| UI snapshots | 34 PNG + 63 doc scenes, each at 1× and 2× (194 PNG) | `tests/snapshots/`, `tests/snapshots/doc-scenes/` |
| Tests | 791 scenarios in the workspace | `tests/*.rs`, `crates/*/tests/`, unit tests |
| Fuzz | `csv`, `spec`, `workbook` | `fuzz/fuzz_targets/` |
| Benchmarks / budgets | `csv`, `large_tree`, `palette_filter`, `plot_decimation`; `data_budget`, `stream_budget` | `benches/`, `tests/` |
| Doc snippets | compiled and run | `docs-site/scripts/check-examples.sh`, `crates/*/tests/docs.rs` |
| Bindings | C ABI, Python (abi3 3.9+), npm/wasm, Go client | `crates/crisol-c`, `crates/crisol-python`, `crates/crisol-wasm`, `clients/go` |
| Release | 8 crates, 5 wheels, npm, docs | `.github/workflows/release.yml`, tag `v0.1.3` |

Before the first file moves, this baseline is frozen:

- **BASE-01** `cargo xtask baseline` stores in `target/baseline/` the list of tests with
  their result, the SHA-256 hash of every PNG snapshot, the `cargo tree -e normal` output
  per crate, the size of `crisol_wasm_bg.wasm`, and the benchmark timings.
- **BASE-02** At the end of each phase, `cargo xtask baseline --compare` MUST show: the
  same tests or more, none moved to `ignore`, **the same snapshot hashes**, and the wasm
  grown by no more than 2 %.

## 1. Dependencies and isolation

| ID | Requirement | Test |
|---|---|---|
| CORE-DEP-01 | `crisol-core` MUST NOT depend, directly or transitively and with any feature combination, on `egui`, `eframe`, `egui-wgpu`, `egui_kittest`, `epaint`, `emath`, `ecolor`, `winit`, `wgpu`, or `glow`. | `xtask core-check`: `cargo tree -p crisol-core --all-features -e normal,build,dev` + `grep`; and again for each feature alone. |
| CORE-DEP-02 | With default features, the core MUST have at most `serde`, `serde_json`, and `thiserror` as normal dependencies. | `xtask core-check` compares `cargo tree --depth 1` with `xtask/core-deps.allow`. |
| CORE-DEP-03 | Heavy features (`workbook`, `arrow`, `parquet`, `sqlite`, `schema`) MUST be optional and do not enable each other, except `parquet → arrow`. | Feature matrix in `core-check` (each feature alone + all + none). |
| CORE-DEP-04 | `cargo deny check` MUST pass: MIT/Apache/BSD/ISC/Zlib/Unicode licenses, no advisories, and no new duplicates against the baseline. | `cargo deny check` in `xtask check`, no longer an optional step. |
| CORE-DEP-05 | `crisol` (UI) MUST depend on `crisol-core` with `version = "=X.Y.Z"` inside the workspace and re-export its modules at the same public paths as today. | `tests/reexports.rs`: one `use` per 0.1.3 public path compiles. |
| CORE-DEP-06 | The core MUST carry `#![forbid(unsafe_code)]` and `#![deny(missing_docs)]`. | `clippy` + `rustdoc -D warnings`. |

## 2. Public API

| ID | Requirement | Test |
|---|---|---|
| CORE-API-01 | No public signature of the core MUST name a type from egui or its ecosystem. | `xtask core-check` searches for `egui`, `epaint`, `emath`, and `ecolor` in `cargo doc --output-format json` (rustdoc JSON). |
| CORE-API-02 | Every `enum` and every `struct` with public fields that may grow MUST carry `#[non_exhaustive]`; a configuration `struct` MUST implement `Default`. | `xtask api-lint` over rustdoc JSON. |
| CORE-API-03 | Errors MUST be dedicated types (`thiserror`), `Send + Sync + 'static`, without a `String` as their only content when the cause can be structured. | Compile test `assert_impl_all!(Error: Send, Sync)` for each error. |
| CORE-API-04 | Production code MUST NOT contain `unwrap`, `expect`, `panic!`, `unreachable!`, `todo!`, or unchecked indexing over input data. | `clippy::{unwrap_used, expect_used, panic, indexing_slicing}` = `deny` in the core (not in tests). |
| CORE-API-05 | Public data types MUST implement `Debug`, `Clone` and, with the `serde` feature, `Serialize` and `Deserialize`, with stable field names (`rename_all = "snake_case"`). | `tests/serde_roundtrip.rs` moved to the core; one round-trip per type. |
| CORE-API-06 | From 1.0 on, no change MUST break SemVer without a major version bump. | `cargo semver-checks check-release -p crisol-core` against the last published version. From 0.2 it runs as a warning and from 1.0 it blocks. |
| CORE-API-07 | Every public item MUST have a doc example that compiles; I/O examples use `no_run`. | `cargo test --doc -p crisol-core` and `xtask api-lint` counts examples. |

## 3. Determinism and state

| ID | Requirement | Test |
|---|---|---|
| CORE-DET-01 | Given the same inputs, every core operation MUST return the same result byte for byte: no `HashMap` in serialized output (use `BTreeMap` or `IndexMap`), and no clock or randomness that is not injected. | `tests/determinism.rs`: serializing the same workspace 100 times on different threads gives the same SHA-256. |
| CORE-DET-02 | Time MUST enter through a `Clock` trait, with `SystemClock` on native, `PerformanceClock` on wasm, and `ManualClock` for tests. | The history, jobs, and debounce tests use `ManualClock` and do not call `sleep`. |
| CORE-DET-03 | The persisted format (workspace, session, recovery, and keybindings) MUST carry a `version` and a tested migration from **every** previously published version. | `tests/fixtures/persist/v*/` + `tests/migrations.rs`: each fixture loads, migrates, and round-trips. |
| CORE-DET-04 | Disk writes MUST be atomic (temporary file + `fsync` + `rename`) and, if they fail, leave the previous file intact. | `tests/storage.rs` with a writer that fails halfway: the original file does not change. |
| CORE-DET-05 | `History` MUST guarantee that `undo` followed by `redo` returns to the exact state and that a failed command leaves no partial state. | Property tests with `proptest`: random sequences of 1–200 commands. |

## 4. Input and commands (phase 2)

| ID | Requirement | Test |
|---|---|---|
| CORE-KEY-01 | `Key` and `Modifiers` MUST cover every variant of `egui::Key` 0.37. | `crisol/tests/key_adapter.rs`: an exhaustive `match` egui → core → egui gives the identity for each variant. |
| CORE-KEY-02 | `Display`/`FromStr` MUST be stable and symmetric (`"Ctrl+Shift+K"`), and `Cmd` is normalized on macOS. | Round-trip of every key × 16 modifier combinations. |
| CORE-KEY-03 | Sequences (`Ctrl+K Ctrl+S`) MUST be resolved in the core, with a timeout injected through `Clock`. | `tests/chords.rs` with `ManualClock`. |
| CORE-KEY-04 | Conflict resolution and `when` MUST give exactly the same results as in 0.1.3. | **Parity**: the 0.1.3 table recorded in `tests/fixtures/keybindings/golden.json`; the core reproduces all of it (§7). |

## 5. Pixel perfect

The UI does the painting, but the core supplies colors, metrics, and themes. The rule is
that **moving something to the core cannot change a single pixel**.

### 5.1 Reference environment

- **PIX-ENV-01** The reference renderer is `egui_kittest` with wgpu on **lavapipe**
  (software Mesa Vulkan), on Ubuntu 24.04 x86_64 with `mesa-vulkan-drivers`. It is the
  only environment where snapshots are compared bit for bit.
- **PIX-ENV-02** Fonts MUST be embedded (`default_fonts` + those in
  `src/foundation/fonts.rs`). A snapshot cannot depend on system fonts; if one is loaded,
  the test fails.
- **PIX-ENV-03** Each snapshot fixes `pixels_per_point`, size, theme, `step_dt`, and step
  count, and disables animations. None depends on the real clock.
- **PIX-ENV-04** `cargo xtask pixels` runs the snapshot suite inside the
  `ghcr.io/<repo>/pixels:<Cargo.lock hash>` container (Ubuntu 24.04 + pinned Mesa). Local
  runs and CI use the same container, so "it passes on my machine" does not count.

### 5.2 Thresholds

| ID | Requirement | Test |
|---|---|---|
| PIX-01 | In the reference environment, every snapshot MUST be **identical**: `threshold = 0.0` and `failed_pixel_count_threshold = 0`. | Shared `SnapshotOptions` in `tests/common/mod.rs`; no test overrides it (`xtask style-lint` checks it). |
| PIX-02 | Outside the reference (macOS Metal, Windows D3D12, real GPUs), up to `threshold = 0.6` and 0.1 % of pixels are tolerated, and the diffs are uploaded as an artifact. | `platform-pixels.yml` with `--compare tests/snapshots`. |
| PIX-03 | Every snapshot MUST exist at 1× and 2× `pixels_per_point`. | `xtask pixels` checks that each `<name>.png` has its `<name>@2x.png`. |
| PIX-04 | Every published theme (`ThemeId::ALL`) MUST have at least the `workbench-<id>` and `components-<id>` snapshots. | Generated test that walks `ThemeId::ALL`. |
| PIX-05 | Updating a snapshot (`UPDATE_SNAPSHOTS=1`) MUST go in its own commit that touches only PNG files and explains the visual change. | `xtask style-lint` in the commit hook: a PNG next to Rust code in the same commit fails. |

### 5.3 Color and metric parity

| ID | Requirement | Test |
|---|---|---|
| PIX-COL-01 | `crisol_core::Rgba` ↔ `egui::Color32` MUST be a lossless bijection in 8-bit sRGB with premultiplied alpha, same as `Color32`. | Exhaustive test of all 2³² combinations, in release and in parallel with `rayon`; under 30 s. |
| PIX-COL-02 | Every color token of every theme MUST match the 0.1.3 value byte for byte. | `tests/fixtures/theme/golden-0.1.3.json` (generated before the move) against `Theme::tokens()`. |
| PIX-MET-01 | Metrics (spacing, radii, row heights, font sizes) MUST match 0.1.3 exactly as `f32`. | `tests/fixtures/metrics/golden-0.1.3.json`. |
| PIX-MET-02 | The core's unit conversions (points ↔ pixels) MUST round like `emath` (`round_to_pixels`). | Table of 10 000 seeded random values, checked against `emath`. The test lives in the UI. |

## 6. Platforms and builds

### 6.1 Target matrix

| Target | Core | UI | How it is verified | Blocks release |
|---|:-:|:-:|---|:-:|
| `x86_64-unknown-linux-gnu` | ✓ | ✓ | full tests + reference pixels | yes |
| `aarch64-unknown-linux-gnu` | ✓ | ✓ | tests on a native arm64 runner | yes |
| `x86_64-apple-darwin` | ✓ | ✓ | tests + `platform-pixels` | yes |
| `aarch64-apple-darwin` | ✓ | ✓ | tests + `platform-pixels` | yes |
| `x86_64-pc-windows-msvc` | ✓ | ✓ | tests + `platform-pixels` | yes |
| `aarch64-pc-windows-msvc` | ✓ | ✓ | `check` + `platform-pixels` (`windows-11-arm`) | no (warning) |
| `wasm32-unknown-unknown` | ✓ | ✓ | `wasm-pack test --headless --chrome` + demo build | yes |
| `wasm32-wasip2` | ✓ | — | `cargo test -p crisol-core --target wasm32-wasip2` with `wasmtime` | yes from 0.3 |
| `x86_64-unknown-linux-musl` | ✓ | — | `cargo check` | no |
| MSRV 1.95 | ✓ | ✓ | `cargo +1.95 check --workspace --locked` | yes |

### 6.2 Requirements

| ID | Requirement | Test |
|---|---|---|
| PLAT-01 | The core MUST build on `wasm32-unknown-unknown` with **every** feature that supports it (all but `sqlite`), without extra flags and without `getrandom/js` in the default features. | `xtask core-check --target wasm32-unknown-unknown`. |
| PLAT-02 | With the `threads` feature disabled, the core MUST NOT use `std::thread`, `std::time::Instant`, or `std::fs`; on wasm it uses the cooperative queue and `Clock`. | `clippy::disallowed_methods` in `clippy.toml` for `cfg(target_arch = "wasm32")`. |
| PLAT-03 | `cargo xtask wasm` MUST be the only command needed for the web package: it installs the target if missing, checks `wasm-pack` and `wasm-bindgen-cli` at the `Cargo.lock` version, builds, generates the types, and leaves `crates/crisol-wasm/pkg` and the `.tgz`. | CI smoke test: a clean runner runs only `cargo xtask wasm` and the result loads in headless Chrome. |
| PLAT-04 | `cargo xtask doctor` MUST report what is missing on the machine (targets, `wasm-pack`, `chromedriver`, `cargo-deny`, `cargo-semver-checks`, the 1.95 toolchain, Linux packages) and how to install it, without changing anything. | Manual review + a test that it exits with code 0 or 1 depending on missing pieces. |
| PLAT-05 | `cargo xtask check` MUST NOT skip steps silently: anything missing is an error, unless `--allow-missing` is given, and then it says so at the end. | Today it skips `semver-checks` and says so; with this change it fails. |
| PLAT-06 | The size of `crisol_wasm_bg.wasm` (release, `wasm-opt -Oz`) MUST NOT grow more than 2 % per phase; the core alone, with default features, MUST stay below 400 KB. | `xtask baseline --compare` + `xtask wasm --size-report`. |
| PLAT-07 | The wheels MUST cover linux x86_64/aarch64 (manylinux_2_28), macOS x86_64/arm64, and Windows amd64, and import on CPython 3.9 and 3.13. | `wheels-*` jobs + `pytest` on the installed wheel. |
| PLAT-08 | The C ABI MUST be generated with `cbindgen`, with no diff against `crisol.h`, and compile with `gcc`, `clang`, and MSVC. | `crates/crisol-c/check.sh` + the Windows job. |

## 7. Ready to replace the core

The goal is to be able to change the implementation of each module **without the UI
noticing**, and to prove it with tests rather than with confidence.

| ID | Requirement | Test |
|---|---|---|
| SWAP-01 | Every subsystem (data, commands, state, spec, protocol, jobs) MUST be exposed to the UI through a stable facade in `crisol::core::*` (re-export). The UI MUST NOT import `crisol_core::<module>::<internal>`. | `xtask style-lint`: grep for `crisol_core::` outside `src/core.rs`. |
| SWAP-02 | **Parity before deletion**: when a module moves, the old version is kept behind `#[cfg(feature = "legacy-<module>")]` until a parity test runs both over the same fixtures and compares equal outputs. Then it is deleted in its own commit. | `tests/parity/<module>.rs`; `xtask check` fails if a `legacy-*` feature exists without its parity test. |
| SWAP-03 | Parity fixtures MUST be generated with the published 0.1.3 version (`cargo xtask golden --from crisol@0.1.3`) and stored in `tests/fixtures/golden/`. They MUST NOT be regenerated with the new code. | `xtask golden --verify` checks that the hash matches the manifest signed in the commit. |
| SWAP-04 | Data (`Dataset`, `Column`, `Query`) MUST have an implementation-independent conformance suite (`crisol_core::data::conformance::run::<Impl>()`), so that a new implementation (native Arrow, `f32` columns, remote backend) is validated with the same test. | The current implementation passes the suite; the suite is published as a module under the `conformance` feature. |
| SWAP-05 | The protocol and the spec MUST be validated against the conformance clients (`clients/`), the generated JSON Schema, and message fixtures. A byte change in a frame MUST fail. | `tests/protocol_conformance.rs` + `clients/go/check.sh` + schema snapshots. |
| SWAP-06 | Every phase MUST be revertible by changing one line: the UI builds against the previous core version by pinning `crisol-core = "=0.N.0"`. | In each phase's release, a job builds `crisol` against the previous core version. |

## 8. Robustness

| ID | Requirement | Test |
|---|---|---|
| ROB-01 | Every core parser (CSV, workbook, query, spec, protocol, persistence, keybindings) MUST have a fuzz target and run 60 s without failures in each phase and 1 h before 1.0. | `cargo xtask fuzz --time 60`; corpus in a versioned `fuzz/corpus/`. |
| ROB-02 | No parser MUST accept an input that makes it allocate more than 64 MB or recurse more than 128 levels without a configurable limit. | Adversarial input tests (`tests/limits.rs`) + `dhat` in the budgets. |
| ROB-03 | The data budgets (`data_budget`, `stream_budget`) and the benchmarks MUST NOT get more than 5 % worse than the baseline. | `xtask budgets` + `xtask baseline --compare`. |
| ROB-04 | `JobQueue` MUST end with every job cancelled or completed on `drop`, with no orphan threads; a job that panics is reported as an error. | `tests/jobs.rs` with `loom` for cancellation. |
| ROB-05 | Core line coverage ≥ 85 % and branch coverage ≥ 75 %. | `cargo llvm-cov -p crisol-core --fail-under-lines 85`. |
| ROB-06 | `miri` tests over the core without heavy features. | `cargo +nightly miri test -p crisol-core --no-default-features --features serde,data`. |

## 9. Release

| ID | Requirement | Test |
|---|---|---|
| REL-01 | The tag MUST match the version of every manifest, `CHANGELOG.md`, `package.json`, `pyproject.toml`, and the plugin. | `versions` job (already exists). |
| REL-02 | Publishing MUST be idempotent: rerunning a half-finished release skips what is already on crates.io, PyPI, and npm. | Crates (skips existing versions and waits out the 429s) and npm already comply; PyPI still needs `skip-existing: true`. |
| REL-03 | Before a tag, a `workflow_dispatch` rehearsal of the same commit MUST pass. | Discipline; `HANDOFF.md` lists it. |
| REL-04 | The deployed docs MUST be built from the same tag, with verified snippets and the skill without differences (`build-skill.py --check`). | `versions` and the reusable `docs` workflow. |
| REL-05 | When the release finishes, a job MUST install from the registries (`cargo add crisol@X`, `pip install crisol-workbench==X`, `npm i crisol@X`) and run a hello world. | `verify-published` job (new). |

## 10. Commands

| Command | What it covers | Status |
|---|---|---|
| `cargo xtask check` | Full suite for the UI and the bindings | exists |
| `cargo xtask core-check` | §1, §2, the core feature and target matrix | exists |
| `cargo xtask pixels` | §5 inside the reference container | exists |
| `cargo xtask baseline [--compare]` | §0 | exists |
| `cargo xtask golden [--from\|--verify]` | §7 SWAP-03 | exists |
| `cargo xtask spec-check` | Every active ID has a test | exists |
| `cargo xtask wasm` | PLAT-03 | exists |
| `cargo xtask doctor` | PLAT-04 | exists |
| `cargo xtask fuzz --time N` | ROB-01 | **new, phase 5** |
| `cargo xtask snapshots` | Regenerates PNG (PIX-05) | exists |
| `cargo xtask budgets` | ROB-03 | exists |

## 11. Requirements by phase

A requirement is **active** from the phase shown; `spec-check` only demands tests for active ones.

| Phase | Requirements activated |
|---|---|
| 1 | BASE-*, CORE-DEP-*, CORE-API-01/04/05/06(warning), CORE-DET-01/04, PIX-*, PLAT-01/03/04/05/06/07, SWAP-01/02/03/04, ROB-03, REL-* |
| 2 | CORE-KEY-*, CORE-DET-02, PLAT-02, SWAP-06 |
| 3 | CORE-DET-03/05; `wasm32-wasip2` starts blocking (§6.1) |
| 4 | SWAP-05, PLAT-08 |
| 5 | CORE-API-02/03/07, ROB-01/02/04/05/06 |
| 6 | CORE-API-06 blocking; everything above at 100 % |
