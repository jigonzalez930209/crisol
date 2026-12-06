//! Pan and zoom state (`createViewportController`).

use crate::domain::ViewportState;
use crate::js;
use crate::layout::LayoutBounds;

/// Smallest zoom.
pub const MIN_ZOOM: f64 = 0.1;
/// Largest zoom.
pub const MAX_ZOOM: f64 = 5.0;

/// Pans, zooms around a point, and fits content.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ViewportController {
    state: ViewportState,
}

impl ViewportController {
    /// A controller starting at `initial`.
    pub fn new(initial: ViewportState) -> Self {
        ViewportController { state: initial }
    }

    /// The current state.
    pub fn state(&self) -> ViewportState {
        self.state
    }

    /// Moves by a delta in world units.
    pub fn pan(&mut self, dx: f64, dy: f64) -> ViewportState {
        self.state.pan_x += dx;
        self.state.pan_y += dy;
        self.state
    }

    /// Scales by `factor`, clamped, keeping the world point under `(cx, cy)` fixed.
    pub fn zoom(&mut self, factor: f64, cx: f64, cy: f64) -> ViewportState {
        let s = &mut self.state;
        let zoom = MIN_ZOOM.max(MAX_ZOOM.min(s.zoom * factor));
        let world_x = cx / s.zoom - s.pan_x;
        let world_y = cy / s.zoom - s.pan_y;
        s.pan_x = cx / zoom - world_x;
        s.pan_y = cy / zoom - world_y;
        s.zoom = zoom;
        self.state
    }

    /// Fits bounds into a container with padding (40 in the reference editor).
    pub fn zoom_to_fit(&mut self, bounds: LayoutBounds, width: f64, height: f64, padding: f64) -> ViewportState {
        let scale_x = (width - padding * 2.0) / bounds.width;
        let scale_y = (height - padding * 2.0) / bounds.height;
        let zoom = js_min(js_min(scale_x, scale_y), MAX_ZOOM);
        let center_x = bounds.min_x + bounds.width / 2.0;
        let center_y = bounds.min_y + bounds.height / 2.0;
        self.state.zoom = zoom;
        self.state.pan_x = width / (2.0 * zoom) - center_x;
        self.state.pan_y = height / (2.0 * zoom) - center_y;
        self.state
    }

    /// Centres the viewport on a world point.
    pub fn center_on(&mut self, x: f64, y: f64) -> ViewportState {
        self.state.pan_x = self.state.width / (2.0 * self.state.zoom) - x;
        self.state.pan_y = self.state.height / (2.0 * self.state.zoom) - y;
        self.state
    }

    /// Zoom 1, no pan, same size.
    pub fn reset(&mut self) -> ViewportState {
        self.state = ViewportState {
            pan_x: 0.0,
            pan_y: 0.0,
            zoom: 1.0,
            ..self.state
        };
        self.state
    }

    /// Sets the canvas size.
    pub fn resize(&mut self, width: f64, height: f64) -> ViewportState {
        self.state.width = width;
        self.state.height = height;
        self.state
    }
}

/// `Math.min` of two numbers (NaN wins).
fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.min(b) }
}

/// The wheel zoom factor: 1.1 when scrolling up, 0.9 otherwise (`parseWheelZoom`).
pub fn wheel_zoom_factor(delta_y: f64) -> f64 {
    if -delta_y > 0.0 { 1.1 } else { 0.9 }
}

/// `125%` (`getZoomLevelLabel`).
pub fn zoom_level_label(zoom: f64) -> String {
    format!("{}%", js::number_to_string(js::math_round(zoom * 100.0)))
}
