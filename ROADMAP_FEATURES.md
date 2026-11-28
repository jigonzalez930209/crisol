# Roadmap: features after the split

> **Status:** catalog of proposals (2026-11-28). Nothing here is scheduled yet.
> **Prerequisite:** [`ROADMAP_SPLIT.md`](ROADMAP_SPLIT.md). Most items build on the crate
> boundaries it creates; each item names the crates it touches.
> **Goal:** list every feature that adds value to the work already done (the headless
> core, the host protocol, the bindings, the plot engine, the agent, and the extensions),
> whatever its complexity, and order it so each track starts with what unlocks the rest.

## 1. How to read this document

Each item has:

- **Crates:** where the code goes, following [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md).
- **Size:** S (days), M (one to three weeks), L (a month or more), XL (a quarter or more).
- **Value:** what it unlocks for users or for later items.
- **Needs:** items or split phases that must land first.

Items are grouped into tracks. Inside a track, the order is the suggested order. The
tracks are independent unless an item says otherwise. §10 proposes how to interleave them
into releases.

## 2. Track A — Plot engine

The plot code is the biggest asset in the repository (16k lines). Once
`crisol-plot-core` is headless, it can serve every front end.

| ID | Feature | Crates | Size | Value | Needs |
|---|---|---|---|---|---|
| A1 | Headless plot rendering: `crisol-plot-core` + a `tiny-skia` backend that renders a `PlotSpec` to SVG/PNG without a window | `plot-core`, new `plot-render` | M | Server-side charts, CI reports, thumbnails, Python without a GUI | Split phase 2 |
| A2 | Declarative `PlotSpec` (serde) shared by Rust, the host spec, Python, and wasm | `plot-core`, `core/spec` | M | One chart description for every language; diffable charts | A1 |
| A3 | Python plotting API without a window (`crisol.plot(...)` returning PNG/SVG, Jupyter `_repr_png_`) | `python`, `plot-render` | M | A real alternative to matplotlib for Crisol users | A1, A2 |
| A4 | Interactive Jupyter widget (anywidget + the wasm build) | `wasm`, `python` | L | Live, zoomable plots in notebooks | A2 |
| A5 | Level-of-detail streaming: `pyramid` + decimation for 10⁸–10⁹ points, tiles fetched on zoom | `core/data`, `plot-core`, `plot` | L | Instrument data and long recordings stay smooth | Split phase 2 |
| A6 | GPU path for every series kind (not only lines and markers): filled areas, heatmaps, and 3D surfaces | `plot` | L | 60 fps with millions of points | Split phase 4 |
| A7 | Publication export: vector PDF with embedded fonts, LaTeX labels, journal presets (column widths, DPI) | `plot-render` | M | Figures go straight into papers | A1 |
| A8 | Plot themes as data: a chart style sheet shared with Theme Studio | `plot-core`, `ui-kit` | S | Consistent look across app and exports | Split phase 3 |
| A9 | Advanced analysis: peak detection, FFT/spectrogram, baseline correction, nonlinear fitting with confidence bands | `plot-core` | L | Scientific workflows without leaving the app | Split phase 2 |
| A10 | Geographic layer: tiles, projections, and GeoJSON overlays | new `crisol-geo`, `plot` | XL | Maps for field data | A1 |

## 3. Track B — Data fabric

`crisol-core` already has `Dataset`, connectors, the query language, linking, and the
conformance suite (SWAP-04). These items widen what it can read and how fast.

| ID | Feature | Crates | Size | Value | Needs |
|---|---|---|---|---|---|
| B1 | Polars/DataFusion backend validated by the conformance suite | `core/data` (feature) | M | Large tables and SQL over files | — |
| B2 | Zero-copy Arrow everywhere: Python ↔ Rust ↔ wasm through the C Data Interface | `core`, `python`, `wasm`, `c` | M | No copies when data crosses languages | — |
| B3 | Scientific formats: HDF5, NetCDF, Zarr | `core/data` (features), `viewer` | L | The formats scientific users actually have | Split phase 5 for previews |
| B4 | Instrument and time-series connectors: MQTT, OPC UA, Modbus, serial protocols with framing | `core/data` (`channel`) | L | Live lab and industrial dashboards | — |
| B5 | Remote datasets: HTTP range reads, S3/GCS, Parquet over the network with caching | `core/data` | M | Open cloud data without downloading it | — |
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
| C8 | Real-time collaboration on a workspace (CRDT over `core/state`) | `core/state`, `remote` | XL | Shared sessions | C2 |

## 5. Track D — Host, protocol, and bindings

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

## 6. Track E — Agents and automation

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

## 10. Suggested order

The order puts first what is cheap and unlocks the most:

| Release | Content | Why now |
|---|---|---|
| `1.3` | Split phase 2, H1, H4, H6 | The plot math becomes headless and tested |
| `1.4` | A1, A2, A8, split phase 3 | Headless charts; one chart description |
| `1.5` | A3, B2, C3, split phase 4 | Python users get plots and reproducible scripts |
| `1.6` | E1, E2, E4, split phase 5 | The agent works on real data |
| `1.7` | B1, B5, B7, F1 | Bigger and remote data; the extension SDK |
| `1.8` | A5, A7, A9, G1 | Scientific depth: huge series, papers, analysis |
| `1.9` | D1, D2, F2, C5 | Non-Rust applications and third-party contributions |
| `2.0` | Split phase 6, C1, D4, other breaking items | Headless agent; multi-window; web host |
| later | A10, B3, B4, B6, B8, B9, C4, C6–C8, D3, D5, D6, E3, E5, F3–F5, G2–G4, H2, H3, H5 | Larger bets, picked by demand |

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
