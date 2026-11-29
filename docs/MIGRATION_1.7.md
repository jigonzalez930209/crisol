# Migrating from 1.6 to the current line

The split landed in **1.7** and the current UI line is **1.13.0**. These notes still
apply: the service crates are headless by default, and the public paths of `crisol` keep
working through re-exports. Pin the current version in new manifests.

## New crates

| Crate | What it holds |
|---|---|
| `crisol-plot-core` | Axis ticks, transform, fits, analysis, filters, transforms, view history, math text, series extents, and decimation |
| `crisol-ui-kit` | Themes, style, icon caches, fonts, localization, base components, widgets, and the data grid |
| `crisol-plot` | 2D painting and interaction, legend, overlays, measurement, export, GPU, and `Plot3D` |
| `crisol-viewer` | The viewer, the format registry, and the workbook/delimited/JSON/YAML/TOML/Markdown/image formats |

A direct dependency on `crisol` still exposes every item at its old path:

```rust
use crisol::components::plot::{Plot, Series};
use crisol::components::viewer::FileViewer;
use crisol::{Button, Icons, ThemeId};
```

Applications that want a smaller dependency graph can depend on the layer directly:

```toml
[dependencies]
crisol-plot = "1.13"
crisol-viewer = { version = "1.13", features = ["formats", "workbook"] }
```

The features of `crisol` still select the same behavior:

| `crisol` feature | Enables |
|---|---|
| `plot` | `crisol-plot` and the SVG icon rasterizer |
| `plot3d` | `crisol-plot/plot3d` |
| `gpu` | `crisol-plot/gpu` |
| `viewer` | `crisol-viewer` with workbooks |
| `viewer-formats` | `crisol-viewer/formats` |
| `svg`, `lucide-icons`, `material-icons` | `crisol-ui-kit/<same feature>` |

The assets move to `crisol-ui-kit`; the `crisol` package no longer ships them.

## `crisol-agent` is headless by default

`crisol-agent` now has `default = []`. The MCP server, permissions, and the accessibility
tree build without egui.

`Automation::replay` renders headless frames through `crisol-host`, so it moved behind
the new `replay` feature:

```toml
[dependencies]
crisol-agent = { version = "1.13", features = ["replay"] }
```

`ui` remains available for applications that need the host view; `replay` implies it.

## Compatibility

- No public item was removed or renamed. The old paths resolve to the new crates.
- The `PlotState` public fields are reachable through `Deref`; the inherent methods keep
  their signatures.
- The plot snapshots changed location, not content; the reference PNGs are byte-identical.
- The workspace still targets Rust 1.95 and egui/eframe 0.37.
- `cargo semver-checks` runs in major mode; the changelog is the compatibility record.
