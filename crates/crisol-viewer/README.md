# crisol-viewer

A read-only file viewer for [egui](https://github.com/emilk/egui), split out of the
[Crisol](https://jigonzalez930209.github.io/crisol/) workbench.

- Excel/OpenDocument workbooks with sheet tabs through `calamine`.
- Delimited files (CSV/TSV) in the data grid.
- JSON, YAML, and TOML as collapsible trees.
- Markdown, structured logs, hex dumps, plain text, SVG, PNG, and JPEG.

The theme and base components come from `crisol-ui-kit`; `crisol` re-exports every
public item at `crisol::components::viewer`. A build without the `viewer` feature pulls
in none of the format dependencies.
