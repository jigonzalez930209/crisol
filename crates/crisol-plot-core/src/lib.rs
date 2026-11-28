//! The egui-free core of Crisol's plot: axis scales and ticks, the data ↔ screen
//! transform, fits, signal analysis, filters, transforms, pipeline settings, view
//! history, math text, series extents, and decimation.
//!
//! Nothing here depends on egui, eframe, or the paint stack, so the math can be tested
//! headless and reused by the host, Python, and wasm. The UI crate keeps the public
//! paths (`crisol::components::plot::*`) with re-exports.

pub mod analysis;
pub mod axis;
pub mod decimate;
pub mod filter;
pub mod fit;
pub mod history;
pub mod math_text;
pub mod pipeline;
pub mod series_bounds;
pub mod spec;
pub mod state;
pub mod transform;
pub mod transforms;
