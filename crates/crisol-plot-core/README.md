# crisol-plot-core

The headless core of [Crisol](https://jigonzalez930209.github.io/crisol/): axis scales
and ticks, the data ↔ screen transform, least-squares fits, signal analysis, filters,
Fourier transforms, the filter/transform pipeline settings, view history, LaTeX-subset
math text, series extents, and line/scatter decimation.

It has no egui, eframe, or paint-stack dependency, so it is tested headless and can be
used from the host, Python, and wasm. The `crisol` crate re-exports every public item at
`crisol::components::plot`.

```rust
use crisol_plot_core::analysis::fft;

let spectrum = fft(&[1.0, 0.0, -1.0, 0.0]);
assert!(!spectrum.is_empty());
```
