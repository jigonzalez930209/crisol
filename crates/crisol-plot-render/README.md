# crisol-plot-render

Headless SVG and PNG rendering for [Crisol](https://jigonzalez930209.github.io/crisol/)
`PlotSpec` charts. No window, GPU, or egui.

```rust
use crisol_plot_core::spec::{PlotSpec, SeriesSpec};
use crisol_plot_render::render_png;

let spec = PlotSpec::new(640, 360)
    .title("Signal")
    .series(SeriesSpec::line("v", vec![[0.0, 1.0], [1.0, 2.0]]));
let png = render_png(&spec)?;
# Ok::<(), crisol_plot_render::RenderError>(())
```
