//! Interactive plots for [egui](https://github.com/emilk/egui): lines, areas, steps,
//! scatter, bars, error bars, functions, reference lines, pies, candles, heatmaps,
//! radar, gauges, waterfalls, fits, measurements, legend animations, SVG/PNG/PDF
//! export, and the [`Plot3D`](plot::Plot3D) sibling.
//!
//! The math lives in `crisol-plot-core`, the theme and icons in `crisol-ui-kit`, and
//! the `crisol` crate re-exports every public item at `crisol::components::plot`.

#![cfg_attr(docsrs, feature(doc_cfg))]

pub mod chart_theme;
#[cfg(feature = "geo")]
pub mod geo;
pub mod plot;

pub use crisol_plot_core::spec;

pub use crisol_ui_kit::{FULL_UV, Icons, Theme, ThemeId, ThemeMode, egui as kit_egui, style, theme};
pub use egui;
