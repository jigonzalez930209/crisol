# Roadmap: splitting the `crisol` crate

> **Status:** complete in `crisol 1.7.0` (2026-11-28). No major release: the split ships
> on the 1.x line.
> **Starting point:** `crisol 1.2.0` and `crisol-core 1.0.0`, published with green gates.
> **Goal:** stop the root `crisol` crate from concentrating 34k lines and leave it as the
> workbench (app, chrome, commands, and widgets), with plot, viewer, and the component kit
> in their own crates, without breaking the 1.x API.

## 1. Decision

- The root `crisol` crate remains the entry point and the only dependency an application
  needs. The current public paths (`crisol::components::plot::*`,
  `crisol::components::viewer::*`, `crisol::components::prelude`) are kept with `pub use`.
- Every new crate starts at the UI line's version and is published from the same `v*` tag.
- The plot math does **not** go into `crisol-core`: decision 6 of
  [`ROADMAP_CORE.md`](ROADMAP_CORE.md) stands. It goes to its own egui-free crate, outside
  the core.
- The chemistry plugins are out of scope for this plan; they are reviewed separately.
- No major release is planned. Phase 6 ships as `crisol 1.7.0`: the replay entry point moves
  behind the additive `crisol-agent/replay` feature, and every public path keeps working.
- What to build on top of the new crates is in [`ROADMAP_FEATURES.md`](ROADMAP_FEATURES.md).

### Current situation

| Crate | Lines | Role |
|---|---|---|
| `crisol` | 34,166 | Everything in the UI: components, plot, viewer, chrome, app, commands, and widgets |
| `crisol-core` | 15,572 | Headless model |
| `crisol-chem2d` / `crisol-mol3d` / `crisol-chem-core` | 9.3k / 7.9k / 1.7k | Chemistry |
| `crisol-host` | 1.4k | Sidecar runtime and view |
| `crisol-agent`, `crisol-remote`, `crisol-extensions`, `crisol-c`, `crisol-python`, `crisol-wasm` | 0.2k–1k | Services and bindings |

Inside `crisol`, `src/components/plot` takes 16,284 lines, `src/components/viewer` 1,476,
and `src/data` 3,996, of which 3,990 are not compiled (see phase 1).

## 2. Split rules

### Dependencies

The target graph is acyclic and goes bottom-up:

```text
crisol-core
  └── crisol-plot-core          (no egui)
crisol-core
  └── crisol-ui-kit             (egui: theme, style, icons, base components)
        ├── crisol-plot         (crisol-plot-core + crisol-ui-kit)
        └── crisol-viewer       (crisol-ui-kit + data connectors)
              └── crisol        (workbench; re-exports everything above)
```

- `crisol-plot-core` cannot depend on `egui`, `eframe`, `epaint`, `emath`, `ecolor`, or
  `egui-wgpu`. It joins `cargo xtask egui-check` with the same guard as the core.
- No lower crate names an upper one. `crisol-ui-kit` knows neither plot nor viewer.
- SWAP-01 applies to the root crate: only `src/core.rs` names `crisol_core` there. The new
  crates use `crisol_core` directly.

### API

- Every type that is public in `crisol` today stays public at the same path.
  `cargo semver-checks` cannot follow cross-crate re-exports (its rustdoc JSON contains
  imports, not the foreign items), so the compatibility gate is
  `cargo test --test api_reexports`: it imports every public path reported missing by
  `cargo semver-checks` and exercises the `PlotState` fields and fit helpers.
- The new crates expose their own API; the root crate decides what to re-export.
- The `pub(crate)` items that cross modules today (`style::get`, `theme::current`,
  `theme::motion_enabled`, `Icons`, `IconComponent`) become public in `crisol-ui-kit`,
  with `#[doc(hidden)]` if they should not be part of the stable API.

### Features

The root crate's features are kept and now enable crates:

| `crisol` feature | Enables |
|---|---|
| `plot` | `dep:crisol-plot` |
| `plot3d` | `crisol-plot/plot3d` |
| `gpu` | `crisol-plot/gpu` |
| `viewer`, `viewer-formats` | `dep:crisol-viewer` and its formats |
| `svg`, `lucide-icons`, `material-icons` | `crisol-ui-kit/<same feature>` |

### Tests

- Tests and snapshots move with the code they belong to.
- `crisol-plot-core` is tested headless, with no window or GPU.
- The `egui_kittest` snapshots stay in `crisol-plot`, `crisol-viewer`, and
  `crisol-ui-kit`; the reference PNG files change path, not content.
- `cargo xtask golden --verify` and `cargo xtask pixels` must give the same result before
  and after every phase.

### Commits

One move per commit: first `git mv` with no content changes, then the path fixes, so
that `git log --follow` keeps the history.

## 3. Target architecture

| Crate | Contents | Comes from |
|---|---|---|
| `crisol-plot-core` | `axis`, `fit`, `analysis`, `transforms`, `filter`, `pipeline`, `series_bounds`, `state`, `history`, `math_text`, decimation | `src/components/plot` |
| `crisol-ui-kit` | `foundation` (theme, style, icons, fonts, metrics, localization) and base components: button, input, select, checkbox, switch, badge, card, label, separator, segmented, stepper, tabs, menu, dialog, toast, feedback, status | `src/foundation`, `src/components` |
| `crisol-plot` | Painting, interaction, legend, overlays, measurement, SVG/PNG/PDF export, GPU, and 3D | `src/components/plot` |
| `crisol-viewer` | Format registry and the viewer for workbooks, delimited files, JSON/YAML/TOML, Markdown, and images | `src/components/viewer` |
| `crisol` | `app`, `chrome`, `commands`, `widgets`, data grid, tree, palette, activity bar, the `core` facade, and the re-exports | what remains |

## 4. Versions

| Phase | Version | New crates | Breaking? |
|---|---|---|---|
| 1 | `crisol 1.2.1` | — | No |
| 2 | `crisol 1.3.0` | `crisol-plot-core 1.3.0` | No |
| 3 | `crisol 1.4.0` | `crisol-ui-kit 1.4.0` | No |
| 4 | `crisol 1.5.0` | `crisol-plot 1.5.0` | No |
| 5 | `crisol 1.6.0` | `crisol-viewer 1.6.0` | No |
| 6 | `crisol 1.7.0` | — | No (feature-gated) |

`crisol-core` and chemistry stay at `1.0.0` throughout the plan.

## 5. Phases

### Phase 1 — `crisol 1.2.1`: dead code in `src/data` ✅

**Goal:** delete the old copies of the connectors left over from the migration to the core.

`src/data/mod.rs` contains only `pub use crate::core::data::*;` and declares no module,
so `arrow_ipc.rs`, `channel.rs`, `column.rs`, `csv.rs`, `dataset.rs`, `link.rs`,
`parquet_file.rs`, `pyramid.rs`, `query.rs`, `query/`, `ring.rs`, `source.rs`,
`sqlite.rs`, `stream.rs`, and `workbook.rs` are not compiled. They also already differ
from their counterparts in `crates/crisol-core/src/data/`, so they mislead anyone reading
the code.

Tasks:

- ✅ Check that no `#[path]`, `include!`, `xtask` script, or doc links to those files.
- ✅ Delete them; `src/data/mod.rs` stays as it is.
- ✅ Add a guard to `cargo xtask check` that fails if a `.rs` file under `src/` is not
  reached by the module tree.

**Output:** about 4,000 fewer lines, with no API or behavior changes.

### Phase 2 — `crisol 1.3.0`: `crisol-plot-core` ✅

**Goal:** separate the plot math, which does not use egui today, so it can be tested
without a GPU and used from Python, wasm, and the headless host.

Tasks:

- ✅ Create `crates/crisol-plot-core` with the workspace lints
  (`unsafe_code = "forbid"`, `missing_docs = "deny"`, no `unwrap`/`expect`/`panic`).
- ✅ Move `axis`, `fit`, `analysis`, `transforms`, `filter`, `pipeline`, `series_bounds`,
  `state`, `history`, and `math_text` with their tests.
- ✅ Move the decimation in `decimate.rs`, separating the computation from the egui types.
- ✅ Replace `Pos2`/`Rect`/`Color32` with dedicated types or with `crisol_core::color::Rgba`
  where they appear; the conversions live in `crisol`.
- ✅ Re-export from `crisol::components::plot` at the same paths.
- ✅ Move `benches/plot_decimation.rs` to the new crate.
- ✅ Add `crisol-plot-core` to `cargo xtask egui-check`.

**Output:** `crisol-plot-core 1.3.0` published and headless; `crisol 1.3.0` with no API changes.

### Phase 3 — `crisol 1.4.0`: `crisol-ui-kit` ✅

**Goal:** make theme, style, icons, and base components a dependency of their own, which
plot and viewer can build on without pulling in the workbench.

Tasks:

- ✅ Create `crates/crisol-ui-kit` with `egui`, `rust-embed`, and the `svg`,
  `lucide-icons`, and `material-icons` features.
- ✅ Move all of `src/foundation`, together with `assets/` and `locales/` (or the part
  that the icons and the localization embed).
- ✅ Move the base components listed in §3 and `components::style`.
- ✅ Expose `style::get`, `theme::current`, `theme::motion_enabled`, `Icons`, and
  `IconComponent` as kit API.
- ✅ Keep `crisol::components::prelude` re-exporting the kit's prelude.
- ✅ Update `include` in the root manifest: the SVG files no longer ship in `crisol`.

**Output:** `crisol-ui-kit 1.4.0`; `crisol 1.4.0` with no API changes and a smaller
package on crates.io.

### Phase 4 — `crisol 1.5.0`: `crisol-plot` ✅

**Goal:** let the 16k lines of plot build and be tested on their own.

Tasks:

- ✅ Create `crates/crisol-plot` on top of `crisol-plot-core` and `crisol-ui-kit`, with
  the `plot3d` and `gpu` features.
- ✅ Move the rest of `src/components/plot`: painting, interaction, legend, animation,
  overlays, measurement, export, `three/`, and `gpu*`.
- ✅ Move the plot snapshots and their reference PNG files.
- ✅ Make `crisol/plot`, `crisol/plot3d`, and `crisol/gpu` enable the crate and its
  features.
- ✅ `crisol-host/plot`, `crisol-python`, and `crisol-wasm` keep using `crisol`; none needs
  changes, except optionally depending on `crisol-plot` directly.

**Output:** `crisol-plot 1.5.0`; `cargo test -p crisol-plot` runs without building the
workbench.

### Phase 5 — `crisol 1.6.0`: `crisol-viewer` ✅

**Goal:** isolate the viewer and its format dependencies.

Tasks:

- ✅ Create `crates/crisol-viewer` on top of `crisol-ui-kit` and `crisol-core` with `data`.
- ✅ Move `src/components/viewer` and the `viewer-formats` feature (`calamine`,
  `serde_norway`, `toml`, `pulldown-cmark`, `image`).
- ✅ `crisol/viewer` and `crisol/workbook` enable the new crate.
- ✅ Check with `cargo tree` that a `crisol` build without `viewer` no longer pulls in any
  of those dependencies.

**Output:** `crisol-viewer 1.6.0`; `crisol` remains as the workbench.

### Phase 6 — `crisol 1.7.0`: headless agent by default ✅

**Goal:** close the exception left in [`docs/CORE.md`](docs/CORE.md): today
`crisol-agent` keeps `ui` by default only for `Automation::replay`.

Tasks:

- ✅ Switch `crisol-agent` to `default = []`.
- ✅ Move `Automation::replay` to the `replay` feature (which implies `ui`).
- ✅ Document the migration in `docs/MIGRATION_1.7.md`.
- ✅ No API-breaking cleanup was needed; re-exports preserve the 1.2.0 paths.

**Output:** every service crate headless by default, with no exceptions.

## 6. Publication

The order on crates.io follows the graph: `crisol-plot-core` and `crisol-ui-kit` first,
then `crisol-plot` and `crisol-viewer`, and finally `crisol` and the crates that depend
on it (`crisol-host`, `crisol-agent`, `crisol-remote`, `crisol-extensions`, `crisol-c`).
`release.yml` needs those steps added before each phase's tag is pushed; it is
rehearsed with `gh workflow run release.yml --ref main`.

## 7. Risks

| Risk | Mitigation |
|---|---|
| A forgotten re-export breaks 1.x users | `tests/api_reexports.rs` imports every tracked path; `cargo semver-checks` still runs and its only failures are the cross-crate re-exports it cannot read. |
| Cycles between `ui-kit` and workbench components | The kit only receives components with no upward dependencies; doubtful ones stay in `crisol`. |
| Snapshots change when moved | Move the PNG files without regenerating them; `golden --verify` before and after. |
| More crates make the release slower | Publication in the order of §6, automated under a single tag. |
| `pub(crate)` items become public API | `#[doc(hidden)]` and a note in `VERSIONING.md` that they are not stable. |
| Longer build times from crate boundaries | Measure with `cargo xtask baseline --compare`; boundaries usually parallelize better. |

## 8. Open decisions

1. **`crisol-plot-core` as a crate or as a `plot-math` feature of `crisol-core`?**
   Recommendation: its own crate, so the core's stable API does not grow.
2. **Which components go to the kit?** Recommendation: only those that do not depend on
   `data`, `commands`, or `app`; data grid, tree, and palette stay in `crisol`.
3. **Are `assets/` and `locales/` moved or shared?** Recommendation: moved to the kit,
   which is what embeds them.
4. **Do the new crates follow the UI line's version?** Recommendation: yes, a single
   number for everything published from `v*`.
5. **Review chemistry in this plan?** Recommendation: no; separating model and painting in
   `crisol-chem2d` and `crisol-mol3d` is a separate plan.

## 9. Definition of done

- `crisol` contains only `app`, `chrome`, `commands`, `widgets`, the workbench components,
  the `core` facade, and the re-exports.
- Every 1.2.0 public path resolves through the re-exports (`tests/api_reexports.rs`);
  `cargo semver-checks` reports only the cross-crate re-exports its rustdoc parser cannot follow.
- `cargo xtask check`, `egui-check`, `golden --verify`, and `pixels` green.
- `crisol-plot-core` without egui under any feature set.
- Every new crate published and verified from a clean project.
