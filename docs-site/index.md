---
layout: home

hero:
  name: crisol
  text: A desktop workbench for egui
  tagline: The shell, not the content. Themes, title bar, tabs, explorer, dialogs, charts, and the runtime every desktop app repeats.
  image:
    src: /workbench.png
    alt: The workbench in GitHub Light
  actions:
    - theme: brand
      text: Get started
      link: /guide/introduction
    - theme: alt
      text: Live demo
      link: /guide/live-demo
    - theme: alt
      text: Components
      link: /components/
    - theme: alt
      text: Charts
      link: /charts/overview

features:
  - icon: 🪟
    title: Native chrome, ready to use
    details: Undecorated window, resize bands, title bar and menus, tab strip, explorer, status bar, right and bottom panels.
  - icon: 🎨
    title: Nine themes, one style system
    details: GitHub, Dracula, and One Dark Pro tokens, plus density and corner presets that survive theme changes.
  - icon: 🧩
    title: Builders with shared variants
    details: Button, inputs, menus, cards, badges, dialogs, tree, palette, tabs, toasts, and an icon grid over 2,410 Lucide icons.
  - icon: 📈
    title: Real interactive charts
    details: Lines, areas, steps, scatter, bars, candlesticks, heatmaps, waterfalls, pie/donut, radar, gauges, 13 legend animations, and SVG/PNG export.
  - icon: 📊
    title: Native data viewer and data fabric
    details: Excel workbooks, CSV/TSV, Arrow, Parquet, SQLite, Polars, HDF5, NetCDF, and Zarr behind one typed Dataset; joins, windows, lineage, validation, and units.
  - icon: 🧪
    title: Headless reports and extensions
    details: PlotSpec renders to SVG/PNG/PDF without a window; typed WASM extensions contribute commands, panels, viewers, and plot layers; chemistry adds reactions and spectra.
  - icon: 🧠
    title: One Command, one handler
    details: Menus, the palette, shortcuts, and panels return events. Only the application mutates state.
  - icon: ✅
    title: Tested, accessible, documented
    details: Every component is driven with egui_kittest, contrast is checked against WCAG AA, and snapshots guard the pixels.
---

## See it

<LiveDemo
  scene="shell"
  height="460"
  alt="The workbench example with title bar, explorer, tabs, editor, and status bar"
  caption="The workbench running in your browser: open files, edit them, switch themes from View."
/>

## The idea

`crisol` packages the visual core of an IDE-like desktop application as a Rust
crate. It draws the shell and returns what the user asked for; it never owns your
documents or chooses a storage format. The optional chart and data-viewer components
expose explicit loaders, and painting performs no I/O.

```rust
use crisol::app::{WorkbenchApp, show_workbench};
use crisol::egui;

fn ui(ui: &mut egui::Ui, app: &mut App) {
    let commands = show_workbench(ui, app);
    for command in commands {
        app.handle(ui.ctx(), command);
    }
}
```

Every component and chart scene can be edited live in the [playground](/guide/playground);
the current release and the measured wasm/benchmark row are on the
[performance dashboard](/reference/performance).

Start with `cargo generate --git https://github.com/jigonzalez930209/crisol --subfolder templates/app --name my-app`,
or `cargo xtask new` from a checkout, or read [Build your first app](/guide/first-app) to wire the
runtime by hand.
