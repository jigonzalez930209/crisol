# Roadmap: features after the split

> **Status:** active sprint plan (2026-11-28). `crisol 1.7.0` is the published baseline;
> the next track release is `1.8.0`.
> **Prerequisite:** [`ROADMAP_SPLIT.md`](ROADMAP_SPLIT.md) is complete.
> **Goal:** complete the non-NO-GO features **one track at a time**, in track order, and
> publish a consecutive `1.x` version when each track closes. No major release.
>
> **Sprint scope:** tracks **A → B → C → F → G → H**. Tracks **D** and **E** are NO GO
> and are not part of this sprint. The NO GO items inside the other tracks are excluded:
> **A4, B4, B5, C8**. Every other item in the six tracks is in scope.

## 1. How to read this document

Each item has:

- **Crates:** where the code goes, following [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md).
- **Size:** S (days), M (one to three weeks), L (a month or more), XL (a quarter or more).
- **Value:** what it unlocks for users or for later items.
- **Needs:** items or split phases that must land first.

Items are grouped into tracks. Inside a track, the order is the execution order. A track
starts only when the previous one closes; §10 lists the release and version for each one.
The NO GO items stay in the catalog as decisions, but they are not implemented and do not
gate a track release.

## 2. Track A — Plot engine

The plot code is the biggest asset in the repository (16k lines). Once
`crisol-plot-core` is headless, it can serve every front end.

| ID | Feature | Crates | Size | Value | Needs |
|---|---|---|---|---|---|
| A1 | Headless plot rendering: `crisol-plot-core` + a `tiny-skia` backend that renders a `PlotSpec` to SVG/PNG without a window | `plot-core`, new `plot-render` | M | Server-side charts, CI reports, thumbnails, Python without a GUI | Split phase 2 |
| A2 | Declarative `PlotSpec` (serde) shared by Rust, the host spec, Python, and wasm | `plot-core`, `core/spec` | M | One chart description for every language; diffable charts | A1 |
| A3 | Python plotting API without a window (`crisol.plot(...)` returning PNG/SVG, Jupyter `_repr_png_`) | `python`, `plot-render` | M | A real alternative to matplotlib for Crisol users | A1, A2 |
| NO GO A4 | Interactive Jupyter widget (anywidget + the wasm build) | `wasm`, `python` | L | Live, zoomable plots in notebooks | A2 |
| A5 | Level-of-detail streaming: `pyramid` + decimation for 10⁸–10⁹ points, tiles fetched on zoom | `core/data`, `plot-core`, `plot` | L | Instrument data and long recordings stay smooth | Split phase 2 |
| A6 | GPU path for every series kind (not only lines and markers): filled areas, heatmaps, and 3D surfaces | `plot` | L | 60 fps with millions of points | Split phase 4 |
| A7 | Publication export: vector PDF with embedded fonts, LaTeX labels, journal presets (column widths, DPI) | `plot-render` | M | Figures go straight into papers | A1 |
| A8 | Plot themes as data: a chart style sheet shared with Theme Studio | `plot-core`, `ui-kit` | S | Consistent look across app and exports | Split phase 3 |
| A9 | Advanced analysis: peak detection, FFT/spectrogram, baseline correction, nonlinear fitting with confidence bands Add new filter as describe "https://github.com/jigonzalez930209/crisol/issues/1" and close the issue wen will be ready | `plot-core` | L | Scientific workflows without leaving the app | Split phase 2 |
| A10 | Geographic layer: tiles, projections, and GeoJSON overlays | new `crisol-geo`, `plot` | XL | Maps for field data | A1 |

## 3. Track B — Data fabric

`crisol-core` already has `Dataset`, connectors, the query language, linking, and the
conformance suite (SWAP-04). These items widen what it can read and how fast.

| ID | Feature | Crates | Size | Value | Needs |
|---|---|---|---|---|---|
| B1 | Polars/DataFusion backend validated by the conformance suite | `core/data` (feature) | M | Large tables and SQL over files | — |
| B2 | Zero-copy Arrow everywhere: Python ↔ Rust ↔ wasm through the C Data Interface | `core`, `python`, `wasm`, `c` | M | No copies when data crosses languages | — |
| B3 | Scientific formats: HDF5, NetCDF, Zarr | `core/data` (features), `viewer` | L | The formats scientific users actually have | Split phase 5 for previews |
| NO GO B4 | Instrument and time-series connectors: MQTT, OPC UA, Modbus, serial protocols with framing | `core/data` (`channel`) | L | Live lab and industrial dashboards | — |
| NO GO B5| Remote datasets: HTTP range reads, S3/GCS, Parquet over the network with caching | `core/data` | M | Open cloud data without downloading it | — |
| B6 | Query language v2: joins, window functions, and a pushdown planner to the backend | `core/data/query` | L | Fewer custom transforms in applications | B1 |
| B7 | Data lineage: every derived dataset records its sources and transforms (serializable) | `core/data`, `core/state` | M | Reproducibility; feeds C4 and D3 | — |
| B8 | Dataset diff and validation rules (schema, ranges, units) | `core/data`, `viewer` | M | Data quality checks inside the workbench | — |
| B9 | Units of measure on columns, with conversion and axis labels | `core/data`, `plot-core` | M | Fewer unit errors; better labels | — |

## 4. Track C — Workbench and state

The shell (`crisol`) and the state in `crisol-core` (documents, history, journal,
layout, recovery) make Crisol a real application framework.

| ID | Feature | Crates | Size | Value | Needs |
|---|---|---|---|---|---|
| C1 | Docking 2.0: free-floating panels, multi-window (one egui viewport per window), saved layouts | `crisol`, `core/state` | L | Multi-monitor setups | — |
| C2 | Project system: a project file listing datasets, views, scripts, and settings | `core/state`, `crisol` | M | One file to open a complete study | — |
| C3 | Command journal → script: export the journal as Python or Rust, replay it headless | `core/state`, `python`, `agent` | M | Turns clicks into reproducible pipelines | — |
| C4 | Notebook documents: text, queries, and live plots in cells, stored as one file | `core`, `crisol`, `plot` | XL | Analysis and report in one place | A2, B7 |
| C5 | Settings UI generated from a schema (`schemars`) | `ui-kit`, `crisol` | M | Every application gets settings for free | — |
| C6 | Accessibility pass: full AccessKit coverage, screen reader tests, high-contrast themes | `ui-kit`, `crisol` | M | Usable by everyone; required by institutions | Split phase 3 |
| C7 | More locales and an RTL review, contributed as `.ftl` files | `core/locale` | S | Wider audience | — |
| NO GO C8 | Real-time collaboration on a workspace (CRDT over `core/state`) | `core/state`, `remote` | XL | Shared sessions | C2 |

## 5. Track D — Host, protocol, and bindings NO GO 

The host spec and the protocol already let any language drive a Crisol window. These
items make that path a first-class product.

| ID | Feature | Crates | Size | Value | Needs |
|---|---|---|---|---|---|
| D1 | Official clients: TypeScript (Node), Go (finish), Julia, R, MATLAB | `clients/*` | M each | Scientists use these languages | — |
| D2 | Spec v2: layouts, forms, tables, and plots as typed widgets, generated from the JSON Schema | `core/spec`, `host` | L | Real applications without writing Rust | A2 |
| D3 | Hot reload of specs and extensions during development | `host`, `extensions` | M | A fast loop for non-Rust users | — |
| D4 | Web host: the same spec served to a browser through `crisol-remote` and the wasm build | `remote`, `wasm` | L | One application on desktop and web | D2 |
| D5 | C++ header-only wrapper over the C ABI | `c` | S | Integration into existing C++ tools | — |
| D6 | Mobile targets (Android, iOS) through eframe | `crisol`, `host` | XL | Field use on tablets | C1 |

## 6. Track E — Agents and automation NO GO 

`crisol-agent` already has permissions, the accessibility tree, MCP, and replay.

| ID | Feature | Crates | Size | Value | Needs |
|---|---|---|---|---|---|
| E1 | Natural-language command palette: the palette sends the request to an MCP-connected model, which answers with commands | `crisol`, `agent` | M | Every command becomes reachable by description | — |
| E2 | Agent-driven analysis: tools for "load", "query", "plot", "fit" over the headless core | `agent`, `plot-core`, `core/data` | M | An assistant that works on the user's data | A1 |
| E3 | Visual regression tests written by agents: record a session, replay it, compare snapshots | `agent`, `xtask` | M | More UI coverage at low cost | Split phase 6 |
| E4 | Audit log viewer and permission prompts in the UI | `agent`, `crisol` | S | Trust in what an agent did | — |
| E5 | Scheduled headless jobs (reports, exports) using `JobQueue` and the agent | `core/jobs`, `agent`, `plot-render` | M | Reports without opening the app | A1 |

## 7. Track F — Extensions and ecosystem

`crisol-extensions` has manifests, capabilities, an API range, and a wasmi runtime.

| ID | Feature | Crates | Size | Value | Needs |
|---|---|---|---|---|---|
| F1 | Extension SDK: a template, `cargo xtask new-extension`, and a typed guest API crate | `extensions`, `templates` | M | Third parties can build extensions | — |
| F2 | Extension contributions: panels, plot kinds, file formats, and commands registered from wasm | `extensions`, `plot`, `viewer` | L | The ecosystem grows without touching the core | Split phases 4–5, F1 |
| F3 | Component Model (WASI preview 2) runtime alongside wasmi | `extensions` | L | Extensions written in any language | F1 |
| F4 | Extension registry: index, signatures, and update checks | `extensions`, docs site | L | Discoverability and trust | F1 |
| F5 | `crisol-ui-kit` as a standalone design system for egui apps, with its own docs | `ui-kit`, docs site | M | Adoption outside the workbench | Split phase 3 |

## 8. Track G — Chemistry and domain plugins

| ID | Feature | Crates | Size | Value | Needs |
|---|---|---|---|---|---|
| G1 | Split `crisol-chem2d` and `crisol-mol3d` into model + view, like the rest | `chem-*` | M | Headless chemistry (Python, servers) | — |
| G2 | Chemistry through the host spec and Python | `chem-*`, `host`, `python` | M | Chemistry without Rust | G1 |
| G3 | Reaction schemes, spectra linked to structures (NMR/IR/MS) | `chem2d`, `plot` | L | A complete chemistry workbench | G1, A9 |
| G4 | Domain plugin template: the chemistry layout reused for other fields (bio, materials, signals) | `templates` | S | More domains with the same pattern | G1 |

## 9. Track H — Quality, performance, and tooling

| ID | Feature | Crates | Size | Value | Needs |
|---|---|---|---|---|---|
| H1 | Per-crate CI: headless crates without GPU on every push; snapshots only where UI changed | `.github`, `xtask` | S | Faster feedback after the split | Split phase 2 |
| H2 | Performance dashboard: benchmarks and wasm size per release, published on the docs site | `xtask`, docs site | M | Regressions become visible | — |
| H3 | Close the open core gates: branch coverage ≥ 75 %, `miri`, a second headless application | `core` | M | Finish `ROADMAP_CORE.md` | — |
| H4 | Property tests and fuzzing for `plot-core` (scales, decimation, fits) | `plot-core`, `fuzz` | S | Robust math | Split phase 2 |
| H5 | Interactive docs: every component and chart editable live in the browser | docs site, `wasm` | M | Learning by trying | A2 |
| H6 | Unused-file guard and dependency-graph check in `xtask` (no upward edges between crates) | `xtask` | S | The split stays clean | Split phase 1 |

## 10. Sprint order and versions

Published baseline: **`crisol 1.7.0`** (2026-11-28). Track A publishes as **`1.8.1`**
(the 1.8.0 split-crate tarballs predate the core 1.1.0 pin and are not selected).

One track per release. A track is “complete” only when every in-scope item in it has
tests and gates green; the tag for that track is pushed immediately afterwards.

| Release | Track | In-scope items | New/changed crates | Status |
|---|---|---|---|---|
| `1.8.1` | A — Plot engine | A1, A2, A3, A5, A6, A7, A8, A9, A10 | `plot-core`, new `crisol-plot-render`, `plot`, `python`, `wasm`, `ui-kit`, new `crisol-geo` | published |
| `1.9.0` | B — Data fabric | B1, B2, B3, B6, B7, B8, B9 | `core/data`, `python`, `wasm`, `c`, `viewer`, `plot-core` | published |
| `1.10.0` | C — Workbench and state | C1, C2, C3, C4, C5, C6, C7 | `core/state`, `crisol`, `ui-kit`, `python`, `agent` | published |
| `1.11.0` | F — Extensions and ecosystem | F1, F2, F3, F4, F5 | `extensions`, `templates`, `plot`, `viewer`, `ui-kit` | published |
| `1.12.0` | G — Chemistry and domain plugins | G1, G2, G3, G4 | `chem-core`, `chem-model`, `chem2d`, `mol3d`, `host`, `python`, `plot`, `templates` | published |
| `1.13.0` | H — Quality, performance, and tooling | H1, H2, H3, H4, H5, H6 | `.github`, `xtask`, `fuzz`, `plot-core`, docs site | published |
| `1.14.0` | Post-track — plot analysis polish | icon-grid analysis, text parameters, integration arrow, compact icon menus | `plot`, `ui-kit`, `crisol`, `templates` | published |
| `1.15.0` | Security hardening | 58 audit findings, sandbox/auth/serialization/limits, release docs | all crates | published |

### Excluded from this sprint

| Track / item | Reason |
|---|---|
| Track D — Host, protocol, and bindings | Marked NO GO in this roadmap |
| Track E — Agents and automation | Marked NO GO in this roadmap |
| A4 — Interactive Jupyter widget | NO GO |
| B4 — Instrument and time-series connectors | NO GO |
| B5 — Remote datasets | NO GO |
| C8 — Real-time collaboration | NO GO |

### Track B progress

- [x] B1 — `polars` feature with `PolarsSource`; conformance suite passes.
- [x] B2 — Arrow zero-copy: Python C Data Interface, C ABI import/export, and wasm Arrow IPC bridge.
- [x] B3 — HDF5, NetCDF, and Zarr readers behind `hdf5`/`netcdf`/`zarr` features.
- [x] B6 — Query v2: `join`, window functions, and the column/row pushdown plan.
- [x] B7 — Data lineage: `Lineage`/`LineageStep` on `Dataset`, preserved by slice/take.
- [x] B8 — `DatasetDiff` and `ValidationRule`/`ValidationIssue` in `data::quality`.
- [x] B9 — Linear units with `convert` and `Column::converted`, preserving nulls.

### Track A progress

- [x] A1 — `crisol-plot-render 1.8.0`: headless SVG/PNG renderer for `PlotSpec`.
- [x] A2 — `PlotSpec` versioned serde model in `crisol-plot-core`, re-exported by `crisol-plot` and `crisol`.
- [x] A3 — Python headless plotting API: `crisol.plot(...)`, `Chart.png/svg/save`, Jupyter `_repr_png_`/`_repr_svg_`.
- [x] A5 — Level-of-detail streaming: `tiles_in_x`/`polyline_in_x` and `Series::lod` materialize visible tiles.
- [x] A6 — GPU path for filled series: areas, bars, heatmaps, pies/gauges, scatter, and 3D surfaces (GPU smoke test).
- [x] A7 — Publication PDF: embedded TrueType font, Unicode math labels, and journal page presets in `crisol-plot-render`.
- [x] A8 — Shared plot theme data: `PlotTheme` in the spec and `crisol_plot::chart_theme::plot_theme`.
- [x] A9 — Advanced analysis: STFT spectrogram, notch filter, and inline per-filter parameter controls (issue #1).
- [x] A10 — `crisol-geo`: Web Mercator/equirectangular projections, GeoJSON overlays, XYZ tile math, and plot series.

### Version rules

- Each completed track publishes `crisol` and every service crate in the UI line at the
  same `1.(n).0` version; the next track starts from that tag.
- The split crates (`crisol-plot-core`, `crisol-ui-kit`, `crisol-plot`, `crisol-viewer`)
  and any new crate align with the same track version when they change.
- Track A needed a core API addition, so `crisol-core` moved to `1.1.0`; tracks B and C
  moved it to `1.2.0` and `1.3.0`. The chemistry plugins stay on `1.0.0`. Future core
  changes follow the same rule.
- Patches (`1.(n).1`, …) are reserved for fixes inside a track, never for a new track.
- A track that cannot close leaves the previous version published; it never skips a
  minor or opens a major.

## 11. Risks

| Risk | Mitigation |
|---|---|
| Too many tracks at once | One track leads each release; the others only take S items. |
| New features break the crate boundaries | H6 checks the graph; every PR states its crate (see `CONTRIBUTING.md`). |
| `PlotSpec` freezes too early | Ship it behind `#[non_exhaustive]` and a spec version, like the host spec. |
| Heavy formats (HDF5, Polars) bloat builds | Each behind its own feature, off by default, as with Arrow and Parquet. |
| Agent features raise trust questions | Permissions and the audit log (E4) land before E2 reaches users. |

## 12. Open decisions

1. **Does `plot-render` stay a separate crate or become a feature of `plot-core`?**
   Recommendation: a separate crate, so `plot-core` stays free of rasterizers.
2. **Which client language comes first?** Recommendation: TypeScript, then Julia; Go is
   already started.
3. **Notebook format: our own or Jupyter's `.ipynb`?** Recommendation: our own, with an
   `.ipynb` export.
4. **Extension runtime: keep wasmi, or move to the Component Model?** Recommendation:
   keep wasmi and add the Component Model next to it (F3).
