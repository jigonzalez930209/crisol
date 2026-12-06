//! Viewport and document metadata.

use serde::{Deserialize, Serialize};

/// Pan and zoom of the canvas. Screen = (world + pan) × zoom.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewportState {
    /// Horizontal pan in world units.
    pub pan_x: f64,
    /// Vertical pan in world units.
    pub pan_y: f64,
    /// Scale factor.
    pub zoom: f64,
    /// Canvas width in screen pixels.
    pub width: f64,
    /// Canvas height in screen pixels.
    pub height: f64,
}

impl Default for ViewportState {
    fn default() -> Self {
        ViewportState {
            pan_x: 0.0,
            pan_y: 0.0,
            zoom: 1.0,
            width: 800.0,
            height: 600.0,
        }
    }
}

/// Circuit diagram or the catalog grid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ViewMode {
    /// The circuit canvas.
    #[default]
    Circuit,
    /// The catalog grid.
    Grid,
}

/// One row of the catalog grid.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CircuitGridRow {
    /// Row id.
    pub id: String,
    /// The row's circuit.
    pub dsl: String,
    /// Free-form metadata.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meta: Option<serde_json::Map<String, serde_json::Value>>,
}
