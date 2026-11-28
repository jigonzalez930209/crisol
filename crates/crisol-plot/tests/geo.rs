//! GeoJSON overlays on a plot.

#![cfg(feature = "geo")]
#![allow(clippy::expect_used, clippy::unwrap_used)]

use crisol_geo::{GeoJson, Projection, TileGrid};
use crisol_plot::egui;
use crisol_plot::plot::{Plot, PlotState, Series};
use egui_kittest::Harness;

#[test]
fn geojson_becomes_plot_series_and_renders() {
    let json = r#"{"type":"FeatureCollection","features":[
        {"type":"Feature","properties":{"name":"route"},"geometry":{"type":"LineString","coordinates":[[0,0],[1,1],[2,0]]}},
        {"type":"Feature","properties":{"name":"city"},"geometry":{"type":"Point","coordinates":[1,1]}}
    ]}"#;
    let layer = GeoJson::parse(json).expect("geojson");
    let series = crisol_plot::geo::series(&layer, Projection::Equirectangular);
    assert_eq!(series.len(), 2);
    assert_eq!(series[0].name(), "route 0");
    assert_eq!(series[1].name(), "city 0");
    let tile = TileGrid::new(6).tile_for(1.0, 1.0);
    assert_eq!(tile.zoom, 6);
    let _ = Series::line("x", vec![[0.0, 0.0]]);
    let mut icons = crisol_plot::Icons::new();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(420.0, 280.0))
        .with_max_steps(3)
        .build_ui_state(
            move |ui, state: &mut PlotState| {
                let mut plot = Plot::new("geo").height(260.0);
                for series in crisol_plot::geo::series(&layer, Projection::WebMercator) {
                    plot = plot.series(series);
                }
                let _ = plot.show(ui, &mut icons, state);
            },
            PlotState::default(),
        );
    harness.run();
    assert!(harness.render().expect("render").width() > 0);
}
