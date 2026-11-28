# crisol-headless

The second independent headless application in the repository. It reads a versioned
`HostSpec`, finds every plot in the widget tree, and renders the first one to SVG, PNG, or
PDF with `crisol-plot-render`. It links no egui, eframe, or GPU stack.

```bash
cargo run -p crisol-headless -- fixtures/report.json --out report.svg
```

The `crisol` desktop application and this report renderer are the two applications the
core is tested against; neither needs a window to verify the other.
