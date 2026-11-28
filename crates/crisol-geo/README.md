# crisol-geo

Geographic projections, GeoJSON layers, and XYZ tile math for
[Crisol](https://jigonzalez930209.github.io/crisol/) plots. No egui.

```rust
use crisol_geo::{GeoJson, Projection, TileGrid};

let layer = GeoJson::parse(r#"{"type":"Point","coordinates":[2.17,41.38]}"#)?;
let plot = layer.project(Projection::WebMercator);
let tile = TileGrid::new(6).tile_for(2.17, 41.38);
# Ok::<(), crisol_geo::GeoError>(())
```
