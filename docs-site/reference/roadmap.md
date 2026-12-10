---
title: Roadmap
description: The current 1.16.6 line, the completed tracks, the excluded NO-GO work, and the next decisions.
---

# Roadmap

Crisol is on the **1.16.6** line. The repository has no open 0.x plan and no major
release is scheduled. This page is the source of truth for what shipped and what is
deliberately out of scope in this sprint.

## Where we are

| Release | Track | Scope | Status |
|---|---|---|---|
| `1.8.1` | A — Plot engine | `PlotSpec`, headless renderer, analysis tools, geo, PDF | published |
| `1.9.0` | B — Data fabric | Polars, Arrow, HDF5, NetCDF, Zarr, joins, lineage, quality, units | published |
| `1.10.0` | C — Workbench and state | floating panels, projects, notebooks, journal export, settings forms, locales | published |
| `1.11.0` | F — Extensions | guest SDK, plot contributions, Component Model, registry | published |
| `1.12.0` | G — Chemistry | `crisol-chem-model`, reactions, spectra, domain template | published |
| `1.13.0` | H — Quality | two-lane CI, performance dashboard, headless app, property/fuzz tests, playground | published |
| `1.14.0` | Plot analysis and menu polish | icon-grid filters/transforms, text parameters, integration arrow, compact icon menus | published |
| `1.15.0` | Security hardening | all 58 audit findings, 1.4.0 core, 1.12.0 SDK, 1.0.1 chemistry patches | published |
| `1.16.0` | Draggable measurement labels | label offsets persisted in `PlotState` | published |
| `1.16.1` | Crisp text and icons at fractional scales | pixel-aligned glyphs and icons, exact-size rasters | published |
| `1.16.2` | Crate republish | crates aligned with the wheels and npm | published |
| `1.16.3` | Window frame | borderless Windows frame (`crisol-window`), resizing from every edge | published |
| `1.16.4` | Steady axis margin | y tick labels no longer shift the plot frame when they gain or lose a digit | published |
| `1.16.5` | Settings tabs, wasmtime | settings-dialog tabs left-aligned and centred; wasmtime 48.0.11 security fixes | published |
| `1.16.6` | Popup menus | menu rows sized to their icon, label and shortcut instead of the full screen width | published |

`crisol-core` is **1.4.0**; the UI line and the split crates are **1.16.2**; the chemistry
views publish **1.0.1**. The full changelog is in
[`CHANGELOG.md`](https://github.com/jigonzalez930209/crisol/blob/main/CHANGELOG.md).

## Current capabilities

- **Shell:** title bar, tabs, explorer, status bar, right/bottom panels, floating panels,
  nine themes, high contrast, five locales (English, Spanish, French, German,
  Portuguese, Arabic with RTL).
- **Components:** the shadcn-style builders, accessible by construction, plus
  JSON-Schema-driven settings forms.
- **Data:** typed datasets, lazy sources, CSV/workbook/Arrow/Parquet/SQLite, Polars,
  HDF5/NetCDF/Zarr, joins, windows, pushdown plans, lineage, validation, and units.
- **Charts:** interactive 2D/3D plots, analysis, fits, geo overlays, `PlotSpec`, and
  headless SVG/PNG/PDF rendering.
- **Runtime:** commands and keybindings, undo, journal, macros, projects, notebooks,
  workspaces, recovery, and sessions.
- **Integration:** declarative host, protocol, sidecar, Python, web/npm, C ABI, remote
  server, MCP agent, extensions, and a second headless report application.

## Excluded from this sprint

| Item | Reason |
|---|---|
| Track D — host, protocol, and bindings | NO GO in this sprint |
| Track E — agents and automation | NO GO in this sprint |
| A4, B4, B5, C8 | NO GO in this sprint |
| Real-time collaboration | C8 is out of scope |

The exclusions are recorded in `ROADMAP_FEATURES.md`; the code for them is not present.

## Next decisions

1. **Keep the 1.x line.** A major is not planned. New behavior lands as a minor, fixes as
   a patch, and `crisol-core` advances only when its API changes.
2. **Keep wasmi and the Component Model side by side.** The core module ABI stays for C
   and `no_std` guests; WASI preview 2 is opt-in.
3. **Keep `plot-render` separate.** `plot-core` stays free of rasterizers.
4. **One docs workflow.** The `Docs` workflow builds the site, records the performance
   dashboard, and deploys Pages; the `Release` workflow calls the same file.

## Verify the current state

```bash
cargo xtask check --allow-missing
cargo xtask core-check --allow-missing
cargo xtask headless
cargo xtask dependency-graph
cargo xtask perf --record --quick
```

The commands write their evidence to `target/` and the performance row to
`docs/perf-history.json`; the docs dashboard is generated from that file.
