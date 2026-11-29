# Roadmap: publishing `crisol-core`

> **Status:** complete through `crisol-core 1.3.0` (2026-11-28). The current checkout is
> `crisol 1.13.0`; this file is the publication history and the rulebook, not a pending
> plan. The active feature roadmap is [`ROADMAP_FEATURES.md`](ROADMAP_FEATURES.md).
> Phase 0 closed: Crisol 0.1.3 was published (2026-11-27).
> Phases 1–3 extracted with parity and green gates: data/theme/storage, commands and
> keys, and application state (workspace, history, journal, layout, recovery).
> `crisol-core 1.0.0` is published on crates.io and verified from a clean project.
> Phase 4
> moved the spec, the protocol, the extension manifests, and the agent permissions into
> the core; host, extensions, and agent re-export them. Phase 5 has jobs/events and fuzz;
> coverage and miri remain open.
> **Requirements and tests:** [`docs/CORE_SPEC.md`](docs/CORE_SPEC.md) is the normative part.
> Each phase below names the IDs it must leave green; without that it does not close.
> **Goal:** publish a stable, egui-free core on which to build the UI and the
> applications, starting with `crisol-core 0.1.3` and ending with `1.0.0`.

## 1. Decision

- The brand is **Crisol**; the root crate is `crisol` and the core is `crisol-core`.
- `egui-workbench` stays archived at `1.3.0`.
- Crisol starts at **`0.1.3`**. It does not inherit the 1.x numbering.
- The milestone the old roadmap called **2.0** becomes **Crisol 1.0**.
- The core does not know egui. The UI does, and depends on the core.
- Chemistry is frozen as a plugin; it does not enter the core.
- Publishing starts with the core and is incremental: `0.1.3`, `0.2.0`, `0.3.0`,
  `0.4.0`, `0.5.0`, `1.0.0`.

### Relation to the old roadmap

`ROADMAP.md` remains useful as history and as the UI specification. Its decision to split
at 2.0 is replaced by this document: the split happens now, in Crisol 0.1.3, and the old
2.0 is published as Crisol 1.0. `docs/FIX_PLAN.md` is a closed audit, not an active plan.
The next split, of the root `crisol` crate itself, is in [`ROADMAP_SPLIT.md`](ROADMAP_SPLIT.md),
and the features that build on it are in [`ROADMAP_FEATURES.md`](ROADMAP_FEATURES.md).

## 2. Core rules

### Dependencies

`crisol-core` cannot depend on:

- `egui`, `eframe`, `egui-wgpu`, `egui_kittest`;
- `epaint`, `emath`, `ecolor`;
- any crate that re-exports egui types.

The guard is explicit:

```bash
cargo tree -p crisol-core --all-features --edges normal,build,dev \
  | grep -E 'egui|eframe|epaint|emath|ecolor' && exit 1 || true
```

### API

The core may return:

- data, events, errors, states, commands, patches, frames;
- its own types: `Rgba`, `Key`, `Modifiers`, and a `Rect` only if needed and its own.

The core cannot return:

- `Ui`, `Response`, `Context`, `Color32`, `Stroke`, `TextureHandle`, `Vec2`, egui's
  `Rect`, or any type from `epaint`/`emath`/`ecolor`.

### Tests

- The core is tested headless: no window, no GPU, no `egui_kittest`.
- Adapter tests live in `crisol`.
- Visual snapshots live in the UI, not in the core.

### Commits

The extraction keeps the same rule as the rename: **one file per commit**.

- Never `git add -A`, `git add .`, or `git commit -a`.
- Before each commit, `git diff --cached --name-only` must show exactly one path.
- Format:

```text
extract(core): move <new-path> from egui-workbench@<sha>

Old path: <old-path>
Source: https://github.com/jigonzalez930209/egui-workbench/blob/<sha>/<old-path>
```

- `Cargo.lock` is committed on its own, after the manifests.
- The intermediate history does not have to build; it is verified per crate and at the
  end of each phase.
- The old repository's history is not rewritten; the source SHA stays in each message.

### Features

- Light default: no Arrow, Parquet, SQLite, calamine, or wasmi.
- Each heavy connector behind its own feature.
- `crisol-core` must build on `wasm32-unknown-unknown` with the default features.

## 3. Target architecture

```text
crisol-core                     (no egui, stable)
├── crisol                      (UI: widgets, chrome, plot, viewer)
│   ├── crisol-host             (runtime + spec view)
│   ├── crisol-c
│   ├── crisol-python
│   └── crisol-wasm
├── crisol-remote               (core protocol; server over host)
├── crisol-agent                (core types; MCP over host)
├── crisol-extensions           (core manifest/ABI; wasmi runtime + UI)
└── crisol-chem-*               (separate plugins)
```

### Core modules

```text
crisol-core/src/
  lib.rs
  ids.rs
  color.rs
  metrics.rs
  theme.rs
  locale.rs
  time.rs
  error.rs
  storage.rs
  commands/
    key.rs
    chord.rs
    command.rs
    registry.rs
    when.rs
    keybindings.rs
  state/
    documents.rs
    history.rs
    journal.rs
    layout.rs
    session.rs
    recovery.rs
    close_guard.rs
    theme_state.rs
  events.rs
  jobs.rs
  data/
    dataset.rs
    column.rs
    source.rs
    query/
    link.rs
    pyramid.rs
    stream.rs
    csv.rs
    workbook.rs
    arrow_ipc.rs
    parquet_file.rs
    sqlite.rs
    ring.rs
    channel.rs
  spec/
    host.rs
    widget.rs
    patch.rs
    schema.rs
  protocol/
    message.rs
    frame.rs
    data_buffer.rs
  extensions/
    manifest.rs
    capability.rs
    contribution.rs
    api.rs
  agent/
    permissions.rs
    access.rs
    audit.rs
```

### Features

```toml
default = ["serde", "data", "spec", "protocol"]

serde      = ["dep:serde", "dep:serde_json"]
schema     = ["dep:schemars"]
data       = []
csv        = []
workbook   = ["dep:calamine"]
arrow      = ["dep:arrow"]
parquet    = ["arrow", "dep:parquet", "dep:bytes"]
sqlite     = ["dep:rusqlite"]
ring       = []
channel    = []
spec       = []
protocol   = []
extensions = []
agent      = []
jobs       = []
storage    = []
```

## 4. Versions

| Line | Start | Stable | Notes |
|---|---:|---:|---|
| `egui-workbench` | `1.3.0` | — | Archived; receives no changes. |
| `crisol` (UI) | `0.1.3` | `1.0.0` | The old 2.0 is this 1.0. |
| `crisol-core` | `0.1.3` | `1.0.0` | Published; now `1.3.0` with the same rules. |
| `crisol-host` | `0.1.3` | `1.0.0` | Published after the core. |
| `crisol-remote` | `0.1.3` | `1.0.0` | Depends on the core protocol. |
| `crisol-agent` | `0.1.3` | `1.0.0` | Core types; MCP in the crate. |
| `crisol-extensions` | `0.1.3` | `1.0.0` | Manifest/ABI in the core. |
| `crisol-chem-*` | `0.1.3` | frozen | Plugins; they do not block the core. |

After the first publication, each crate may move on its own. The core does not wait for
the UI nor the UI for the core. The compatibility table is published in each release's
README. The UI may stay at `0.1.3` until 1.0 or publish `0.x` when it adopts a core
phase; it is not obliged to follow every version.

Surfaces versioned separately:

| Surface | Version | Rule |
|---|---:|---|
| Host spec | `1` | A host rejects a newer spec. |
| Protocol | `1` | A host rejects a newer protocol. |
| Extension ABI | `0.15` | The manifest declares the range. |
| C ABI | new | Renamed to `crisol_*`; the version is bumped. |
| Python | abi3 CPython 3.9+ | No changes. |
| npm | ESM | No changes. |

## 5. Phases

### Phase 0 — Crisol repository and freeze ✅

**Version:** `0.1.3`, published on 2026-11-27 with the `v0.1.3` tag: 8 crates,
`crisol-workbench` wheels, npm `crisol`, GitHub Release, and docs at
https://jigonzalez930209.github.io/crisol/.

Tasks:

- Run `docs/RENAME_CRISOL.md`.
- Create `$HOME/github/crisol` and the public repository.
- Archive `egui-workbench` with a notice and a link.
- Freeze chemistry.
- Update `ROADMAP.md`, `VERSIONING.md`, and `README.md`.
- Disable the publishing jobs until the tokens exist.

**Output:** `crisol` 0.1.3 builds, passes `cargo xtask check`, the old repository is
archived, and everything is published. `crisol-core` does not exist yet: the name is
still free.

### Phase 1 — `crisol-core 0.1.3`: foundations and data ✅

**Goal:** create the real core and publish the first version.

Preliminary tasks (before moving a single file):

- `cargo xtask baseline`: freeze tests, snapshot hashes, the dependency tree, the wasm
  size, and benchmarks (BASE-01).
- `cargo xtask golden --from crisol@0.1.3`: record theme tokens, metrics, the keybinding
  table, query outputs, and protocol frames from the published version (SWAP-03,
  PIX-COL-02, PIX-MET-01, CORE-KEY-04).
- `cargo xtask pixels` with the lavapipe reference container and `threshold = 0`
  (PIX-ENV-*, PIX-01). If a current snapshot is not bit-for-bit stable, it is fixed here,
  before the extraction.
- Add the missing @2x snapshots (PIX-03) and those for each theme (PIX-04).
- `cargo xtask doctor`, `cargo xtask wasm`, and `cargo xtask spec-check` (PLAT-03/04).

Tasks:

- Create `crates/crisol-core` with `#![forbid(unsafe_code)]`, `#![deny(missing_docs)]`,
  edition 2024, and MSRV 1.95.
- Add `cargo xtask core-check` with the dependency guard and the feature matrix.
- Move all of `src/data/**` and its tests.
- Separate the `workbook` connector from the viewer: the connector depends only on
  `calamine`; the viewer stays in the UI.
- Move `metrics`, `localization`, `Theme`, `ThemeId`, `ThemeMode`, the palette, and the
  Theme Studio logic, with a dedicated `Rgba`.
- Move atomic `storage`: extract `atomic_write` from `app/session.rs` to
  `crisol-core/src/storage.rs`, with the workspace migrations.
- Re-export everything from `crisol` so the UI does not change its API.
- Move each module behind `legacy-<module>` with its parity test, and delete the old copy
  only once parity is green (SWAP-02).
- `crisol::core` facade as the only entry point from the UI (SWAP-01).
- Add `docs/CORE.md` with the rules of section 2.

**Acceptance:** the phase 1 IDs in `docs/CORE_SPEC.md` §11 and
`cargo xtask baseline --compare` with no snapshot differences.

**Output:**

- `crisol-core` builds with `--no-default-features`, `--all-features`, and wasm.
- `cargo tree` contains no egui.
- The data, theme, and localization tests live in the core.
- The UI suite stays green.
- `cargo publish --dry-run -p crisol-core` passes.
- `crisol-core 0.1.3` is published once the token is loaded.

**Publication:** `crisol-core-v0.1.3`.

### Phase 2 — `crisol-core 0.2.0`: commands and input 🟡

**Goal:** take egui out of the command system.

Tasks:

- Create dedicated `Key` and `Modifiers`, with `FromStr`, `Display`, and stable names.
- Move `command`, `chord`, `keybindings`, `registry`, and `when`.
- Replace `shortcut(&egui::Context)` with `handle_key(key, modifiers, context)`.
- Keep the sequence state (`Ctrl+K Ctrl+S`) in the core.
- Implement the adapter in `crisol`: `egui::Key` → `crisol_core::Key`,
  `egui::Modifiers` → `crisol_core::Modifiers`, events → `handle_key`.
- Move only the palette metadata; the widget stays in the UI.

**Output:**

- ✅ Every keybinding, conflict, `when`, and sequence test passes in the core
  (`crates/crisol-core/tests/keybindings_golden.rs`).
- ✅ The UI palette and shortcut editor behave the same; the adapter
  `src/commands/adapter.rs` consumes only the keys the core claims.
- 🟡 `cargo-tree` without `egui` and `PLAT-02` with the `threads` guard; the 0.2.0 tag
  and the `SWAP-06` job against the previous core version are missing.
- `cargo publish --dry-run -p crisol-core` passes.

**Acceptance:** CORE-KEY-01..04, CORE-DET-02, PLAT-02, SWAP-06; `baseline --compare` with no pixel differences.

**Publication:** `crisol-core-v0.2.0`.

### Phase 3 — `crisol-core 0.3.0`: application state 🟡

**Goal:** let an application live without a UI.

Tasks:

- Move `Documents`, `History`, `CommandJournal`, `Macro`, `MacroLibrary`, `Layout`,
  `Workspace`, `WorkspaceDocument`, `SessionPaths`, `Recovery`, `HotExit`, `Stash`, and
  `StashDocument`.
- Split `CloseGuard` into pure state + a window adapter.
- Split `ThemeState` into pure state + style application in the UI.
- Move the versioned persistence and the migrations.
- Keep `ThemeId`, `Layout`, `WorkspaceDocument`, and payloads serializable.

**Output:**

- ✅ A headless test opens a workspace, modifies it, saves it, recovers it, and
  round-trips it (`crates/crisol-core/tests/state_roundtrip.rs`).
- ✅ The UI uses the same re-exported types (`src/app/*.rs`).
- ✅ `cargo publish --dry-run -p crisol-core` passes.
- 🟡 `ThemeState` remains in the UI; the rest of the state is already in the core.

**Acceptance:** CORE-DET-03, CORE-DET-05, `wasm32-wasip2` blocking; `baseline --compare` with no pixel differences.

**Publication:** `crisol-core-v0.3.0`.

### Phase 4 — `crisol-core 0.4.0`: spec, protocol, extensions, and agent 🟡

**Goal:** make remote, agent, and extensions depend on the core for their types.

Tasks:

- Move `HostSpec`, `WidgetSpec`, `Patch`, `Message`, `Request`, `Response`, frames, and
  `DataBuffer`.
- Move `Manifest`, `ApiRange`, `Capability`, contributions, and extension errors.
- Move agent permissions, the accessibility tree, and the audit log.
- Generate the JSON Schema from the core and store snapshots.
- Keep the conformance fixtures and protocol `1`.
- `crisol-remote`, `crisol-agent`, and `crisol-extensions` import the types from the core;
  the runtime and the UI stay where they are.

**Output:**

- ✅ The schema and the frames do not change (`crates/crisol-host/tests/fixtures/host-schema.json`).
- ✅ The protocol tests and the conformance fixtures pass; the Go client could not be run
  on this machine because `go` is missing.
- ✅ `crisol-host`, `crisol-agent`, and `crisol-extensions` import the types from the core.
- ✅ `cargo publish --dry-run -p crisol-core` passes.

**Acceptance:** SWAP-05, PLAT-08; schema snapshots without diff; `baseline --compare` with no pixel differences.

**Publication:** `crisol-core-v0.4.0`.

### Phase 5 — `crisol-core 0.5.0`: jobs, events, and hardening 🟡

**Goal:** complete the missing primitives and freeze the API.

Tasks:

- Generalize `JobQueue`, `JobHandle`, `Progress`, `CancellationToken`, and `Waker`
  (inspired by `chem-core`, but without chemistry).
- Add `EventQueue` with an injectable waker.
- Review the whole public API: names, defaults, errors, `#[non_exhaustive]`, docs.
- Add fuzzing for CSV, workbook, query, and spec.
- Run the feature matrix, MSRV, wasm, `cargo deny`, `cargo semver-checks`, and
  `cargo doc -D warnings`.
- Write `MIGRATION_CORE.md`.

**Output:**

- ✅ Jobs, cancellation, progress, and `EventQueue` in the core.
- ✅ Fuzzing of CSV, workbook, query, persistence, keybindings, and spec: 60 s per target
  and a final 1 h campaign per target, without failures (ROB-01).
- ✅ The `wasm32-wasip2` suite run with wasmtime, not only built.
- ✅ No `unwrap`/`expect`/`panic!` in production; documentation and budgets green.
- ✅ Line coverage 85.06 % (`--fail-under-lines 85`); branch coverage and `miri`
  remain pending.
- ✅ API freeze candidate: `api-lint` green over 240 public items, 240 doctests, and
  all 23 errors are `thiserror` (`CORE-API-02/03/07`).
- ✅ `cargo publish --dry-run -p crisol-core` passes.

**Acceptance:** CORE-API-02/03/07, ROB-01..06; `baseline --compare` with no pixel differences.

**Publication:** `crisol-core-v0.5.0`.

### Phase 6 — `crisol-core 1.0.0` ✅

**Goal:** publish the stable base.

Tasks:

- ✅ Close the API and the schema: frozen snapshot, green `api-lint`, `#[non_exhaustive]`,
  and one doctest per public item.
- ✅ Two internal applications build against the core: the UI and the host do, and
  `crisol-headless` is the second, independent headless application.
- ✅ `crisol-core 1.0.0` is published; the 1.3.0 line passes the dry run.
- ✅ `MIGRATION_CORE.md` written.
- ✅ Headless example in `crates/crisol-core/examples/headless.rs`.

**Output:** `crisol-core 1.0.0` published; `cargo semver-checks` without unexplained diffs.

**Acceptance:** all of `docs/CORE_SPEC.md` green and CORE-API-06 blocking; `baseline --compare` with no pixel differences.

**Publication:** `crisol-core-v1.0.0`.

### Phase 7 — `crisol 1.0.0` (the old 2.0) ✅

**Goal:** make the UI adopt the stable core.

Tasks:

- ✅ `crisol` 1.0 depends on `crisol-core 1.0`.
- ✅ Duplicates removed: the UI re-exports the core and keeps only egui adapters.
- ✅ Template, skill, docs, and examples updated to 1.0.0.
- ✅ `crisol 1.0.0` published on 2026-11-28 with the `v1.0.0` tag: crates.io, wheels,
  PyPI, npm, GitHub Release, and docs.
- ✅ `egui-workbench` 1.3.0 archived and unchanged.

**Output:** UI 1.0 published; migration documented; the old "2.0" is fulfilled as
Crisol 1.0.

### Phase 8 — `crisol 1.1.0`: egui boundary ✅

**Goal:** confine egui to the UI layer so that headless services do not link it.

Tasks:

- ✅ `crisol-host` has the `ui` feature (default). Without it, spec, patches, protocol,
  events, datasets, and messages remain, without `egui`/`eframe`.
- ✅ `crisol-extensions` no longer depends on `crisol-host`; its manager is behind `ui`.
- ✅ `crisol-agent` uses `crisol-core` for the journal and its `Automation::replay` is
  behind `ui`; the MCP server builds without egui.
- ✅ `crisol-remote` and the fuzz targets use only the headless layers.
- ✅ `cargo xtask egui-check` runs inside `cargo xtask check`.
- ✅ The UI, host, extensions, agent, remote, and bindings publish `1.1.0`; the core and
  the chemistry plugins stay at `1.0.0`.

**Output:** `crisol 1.1.0` on crates.io, PyPI, npm, and docs; `crisol-core 1.0.0` unchanged.

### Phase 9 — `crisol 1.2.0`: headless defaults ✅

**Goal:** keep egui out of the default build of the service packages.

Tasks:

- ✅ `crisol-host` has `default = []`; `ui`, `plot`, `data`, and `full` are opt-in. The
  sidecar binary requires `ui`.
- ✅ `crisol-extensions` has `default = ["wasm"]`; the extension manager is `ui`.
- ✅ `crisol-agent` keeps `ui` by default for `Automation::replay`; its headless build
  uses `default-features = false`.
- ✅ `crisol-remote`, fuzz, and the headless builds do not link egui. `cargo xtask
  egui-check` checks the defaults.
- ✅ The UI line publishes `1.2.0`; the core and chemistry stay at `1.0.0`.

**Output:** `crisol 1.2.0` with host and extensions headless by default, the agent
headless as opt-in, and the same egui boundary.

## 6. Incremental publication

### Names

Checked on 2026-11-27:

- crates.io: `crisol`, `crisol-core`, `crisol-host`, `crisol-remote`, `crisol-agent`,
  `crisol-extensions`, `crisol-c`, `crisol-python`, `crisol-wasm`, `crisol-chem-core`,
  `crisol-chem2d`, `crisol-mol3d` are free.
- npm: `crisol` is free.
- PyPI: `crisol-workbench` and `pycrisol` are free; `crisol` is taken.

Recommendation:

- Rust crate: `crisol`, `crisol-core`, etc.
- PyPI: `crisol-workbench`, module `crisol`.
- npm: `crisol`.
- C: header `crisol.h`, library `libcrisol_c`, symbols `crisol_*`.

### Requirements

- A crates.io account with a verified email.
- A token with publish permission.
- A green `cargo publish --dry-run`.
- `README.md`, license, description, `repository`, `homepage`, `documentation`,
  `keywords`, and `categories` in every crate.
- `Cargo.toml` with a narrow `include` so `target/` and docs-site are not packaged.

### Order

1. `crisol-core`
2. `crisol-host`
3. `crisol-remote`
4. `crisol-agent`
5. `crisol-extensions`
6. `crisol`
7. `crisol-c`, `crisol-python`, `crisol-wasm`
8. `crisol-chem-core`, `crisol-chem2d`, `crisol-mol3d`

Wait until the index sees each version before publishing its dependent. The current
workflow already retries; keep that logic.

### Tags and releases

- Core: `crisol-core-v0.1.3`, `crisol-core-v0.2.0`, ...
- UI: `crisol-v0.1.3`, `crisol-v1.0.0`, ...
- Bindings: `crisol-python-v0.1.3`, etc.
- Each tag has its GitHub Release with notes and a link to docs.rs.
- Do not use a single `v0.1.3` for the whole workspace.

### Workflow

Actual state (0.1.3): `release.yml` is triggered by a `v*` tag and publishes the 8 crates,
the wheels, npm, the GitHub Release, and the docs. The crates step skips versions that
are already published and waits out the crates.io new-crate limit (429), so a
half-finished release can be rerun. The `github-pages` environment accepts `main` and
`v*` tags.
Lessons from the first release:

- Rehearse with `workflow_dispatch` on the same commit before the tag (REL-03).
- Regenerate the skill (`python3 docs-site/scripts/build-skill.py`) whenever the docs
  change; `versions` fails if it is out of date.
- If the local crates.io index says a lockfile version does not exist, delete
  `~/.cargo/registry/index` and try again.

When the core and the UI start having different versions (phase 2):

- Split into `release-core.yml` (tag `crisol-core-v*`) and `release-ui.yml` (tag `crisol-v*`).
- Keep `workflow_dispatch` as a rehearsal that does not publish.
- The publish jobs must require the secret and the correct tag.
- The `CARGO_REGISTRY_TOKEN`, `PYPI_API_TOKEN`, and `NPM_TOKEN` tokens are already loaded.
- Add `verify-published` (REL-05) and `skip-existing` on PyPI (REL-02).
- The strong gate stays local: `cargo xtask check` and `cargo xtask core-check`.

### Tokens

```bash
# Local
cargo login
# or
export CARGO_REGISTRY_TOKEN="..."

# GitHub
gh secret set CARGO_REGISTRY_TOKEN
gh secret set PYPI_API_TOKEN
gh secret set NPM_TOKEN
```

Never commit tokens. Do not publish from a machine without a green `cargo publish --dry-run`.

## 7. Local CI

The full list of requirements and commands is in `docs/CORE_SPEC.md` §10.
`cargo xtask core-check` must run at least:

```bash
cargo fmt --all --check
cargo clippy -p crisol-core --all-targets --all-features -- -D warnings
cargo test -p crisol-core --all-features
cargo check -p crisol-core --no-default-features
cargo check -p crisol-core --all-features
cargo check -p crisol-core --all-features --target wasm32-unknown-unknown
RUSTDOCFLAGS="-D warnings" cargo doc -p crisol-core --no-deps
cargo +1.95 check -p crisol-core --all-features --locked
cargo deny check
cargo semver-checks -p crisol-core   # after the 1.0 baseline
```

And the guard:

```bash
cargo tree -p crisol-core --all-features --edges normal,build,dev \
  | grep -E 'egui|eframe|epaint|emath|ecolor' && exit 1 || true
```

Also:

- JSON Schema snapshots;
- protocol fixtures;
- 60 s of fuzzing per target;
- data budgets;
- `cargo package --list -p crisol-core` without unexpected files.

Remote CI stays manual except for the release; `platform-pixels.yml` covers macOS and
Windows with tolerance (PIX-02), and the bit-for-bit reference is Linux/lavapipe
(PIX-ENV-01).

## 8. Risks

| Risk | Mitigation |
|---|---|
| The core turns into "another UI framework" | It does not render or interpret widgets; only state, data, and protocol. |
| `Key`/`Modifiers` break shortcuts | Exhaustive adapter and behavior tests in the UI. |
| `Rgba` changes the visual output | Tested conversion and untouched UI snapshots. |
| Data features explode | Light default; bounded matrix; `cargo hack` or a script. |
| Spec/protocol break when moved | Re-exports, schema snapshots, and conformance fixtures. |
| Release with different versions | Publish the core first; compatibility table; per-crate tags. |
| Jobs on wasm | `std::thread` only on native; cooperative queue or `threads` feature. |
| Chemistry distracts | Frozen until core 1.0. |
| Tokens are missing and the release fails | Publishing disabled; local dry run; tokens later. |
| Names taken | Names checked; recheck before publishing. |

## 9. Open decisions

1. **One core crate, or `core` + `data` + `protocol`?** Recommendation: a single crate
   with features; if the weight becomes a problem, split later without breaking, through
   re-exports.
2. **Dedicated `Rgba` or `ecolor`?** Recommendation: dedicated, so that "no egui" is literal.
3. **Dedicated `Key` or `keyboard-types`?** Recommendation: dedicated, small, and mapped to
   egui in the UI.
4. **Jobs with threads or an executor abstraction?** Recommendation: `Waker` + a `threads`
   feature; cooperative on wasm.
5. **Core 1.0 at the same time as UI 1.0?** Recommendation: core 1.0 first; UI 1.0
   adopts it.
6. **Does the plot math go into the core?** Recommendation: not in 1.0; evaluate later
   with real demand.
7. **Is the starting version 0.1.3 for the whole workspace?** This plan says yes. If
   `crisol-core` should start at `0.1.0` instead, only the table and the first tag change.

## 10. First sprint

1. ~~Run the rename and publish 0.1.3.~~ Done.
2. `xtask baseline`, `xtask golden --from crisol@0.1.3`, `xtask pixels`, and `xtask
   spec-check`; make the current snapshots bit-for-bit stable.
3. Create `crates/crisol-core` and `cargo xtask core-check`.
4. Move `src/data/**`, `metrics`, `localization`, theme tokens, and `storage`, each behind
   `legacy-<module>` with its parity test.
5. Re-export from `crisol::core` and run the full suite.
6. Write `docs/CORE.md` with the rules and the feature matrix.
7. `cargo xtask baseline --compare`: same tests, same snapshot hashes.
8. `cargo publish --dry-run -p crisol-core` and publish `crisol-core 0.1.3` (the token is
   already there).
9. Open the design of `Key`/`Modifiers` and the input adapter.

## 11. Definition of done for `crisol-core 1.0`

- [ ] `cargo xtask spec-check` with no requirement lacking a test.
- [ ] Snapshots identical to the 0.1.3 baseline (or changes explained in their own commits).
- [ ] The target matrix of `docs/CORE_SPEC.md` §6.1 green, wasm included, with `cargo xtask wasm`.
- [ ] `cargo tree` contains neither egui nor its ecosystem.
- [ ] The public API is frozen and documented.
- [ ] Headless tests, fuzzing, and budgets green.
- [ ] MSRV 1.95 and wasm verified.
- [ ] `cargo semver-checks` without unexplained diffs.
- [ ] `crisol-core 1.0.0` published on crates.io.
- [ ] `MIGRATION_CORE.md` published.
- [ ] Two internal applications build against the core.
- [ ] `crisol 1.0.0` adopts the core and publishes.
- [ ] `egui-workbench` still archived at 1.3.0, unchanged.
