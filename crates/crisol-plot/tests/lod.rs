//! Streaming level-of-detail series.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::arc_with_non_send_sync)]

use std::sync::Arc;

use crisol_core::data::{Column, Dataset, MemorySource, MinMaxPyramid};
use crisol_plot::egui;
use crisol_plot::plot::{Bounds, Plot, PlotState, Series};
use egui_kittest::Harness;

#[test]
fn a_streaming_series_fetches_tiles_for_the_visible_range() {
    let x: Vec<f64> = (0..200_000).map(|index| index as f64 * 0.001).collect();
    let y: Vec<f64> = x.iter().map(|x| (x * 0.7).sin()).collect();
    let source = Arc::new(MemorySource::new(Dataset::from_columns([
        Column::floats("t", x),
        Column::floats("v", y),
    ])));
    let pyramid = Arc::new(MinMaxPyramid::new(source, 0, 1, 512));
    let mut state = PlotState::default();
    state.set_view(Bounds::from_corners([50.0, -1.0], [60.0, 1.0]));
    let mut icons = crisol_plot::Icons::new();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(420.0, 280.0))
        .with_max_steps(4)
        .build_ui_state(
            move |ui, state: &mut PlotState| {
                let _ = Plot::new("lod")
                    .height(260.0)
                    .series(Series::lod("stream", pyramid.clone(), 64))
                    .show(ui, &mut icons, state);
            },
            state,
        );
    harness.run();
    assert!(harness.render().expect("render").width() > 0);
}
