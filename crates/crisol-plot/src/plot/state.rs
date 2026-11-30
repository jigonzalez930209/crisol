//! The interactive state of one plot: the egui-free view state from
//! `crisol-plot-core` plus the annotations, measurements, and live drag this crate
//! paints.
//!
//! The application owns it, like every other component state.

use std::ops::{Deref, DerefMut};

use super::PlotAnnotation;
use super::axis::{Bounds, Scale};
use super::filter::FilterKind;
use super::measure::{MeasurementConfig, PlotMeasurement};
use super::pipeline::Pipeline;
use super::series::Series;
use super::transforms::TransformKind;
use super::types::Drag;
use crisol_plot_core::state::ViewState;

/// The interactive state of one plot. Keep it in the application model.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Debug, Default)]
pub struct PlotState {
    #[cfg_attr(feature = "serde", serde(flatten))]
    inner: ViewState,
    /// Text notes, arrows, spans, and regions.
    #[cfg_attr(feature = "serde", serde(default))]
    pub annotations: Vec<PlotAnnotation>,
    /// Distance and area measurements drawn over the data.
    #[cfg_attr(feature = "serde", serde(default))]
    pub measurements: Vec<PlotMeasurement>,
    /// Live measurement settings. The chart config seeds them until the user edits them.
    #[cfg_attr(feature = "serde", serde(default))]
    pub measurement: MeasurementConfig,
    /// Screen offset, in points, the user dragged each measurement label by. Index
    /// aligned with `measurements`; missing entries mean no offset.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Vec::is_empty"))]
    pub measurement_label_offsets: Vec<[f32; 2]>,
    /// Label boxes painted last frame, `(measurement index, rect)`, for dragging.
    #[cfg_attr(feature = "serde", serde(skip))]
    pub(super) label_rects: Vec<(usize, egui::Rect)>,
    #[cfg_attr(feature = "serde", serde(skip))]
    pub(super) drag: Option<Drag>,
    /// Filter whose parameters are shown in the analysis menu.
    #[cfg_attr(feature = "serde", serde(skip))]
    pub(super) analysis_filter: Option<FilterKind>,
}

impl Deref for PlotState {
    type Target = ViewState;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl DerefMut for PlotState {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.inner
    }
}

impl PlotState {
    /// The cached extent of `series`, if it is current.
    pub(super) fn cached_bounds(&self, series: &Series<'_>, x_scale: Scale, y_scale: Scale) -> Bounds {
        let key = series.fingerprint(x_scale, y_scale);
        self.cached_extent(key)
            .unwrap_or_else(|| series.bounds(x_scale, y_scale))
    }

    /// The offset, in points, the label of measurement `index` was dragged by.
    pub fn measurement_label_offset(&self, index: usize) -> egui::Vec2 {
        self.measurement_label_offsets
            .get(index)
            .map_or(egui::Vec2::ZERO, |[x, y]| egui::vec2(*x, *y))
    }

    /// Move the label of measurement `index` by `delta` points.
    pub fn move_measurement_label(&mut self, index: usize, delta: egui::Vec2) {
        if index >= self.measurements.len() {
            return;
        }
        if self.measurement_label_offsets.len() <= index {
            self.measurement_label_offsets.resize(index + 1, [0.0, 0.0]);
        }
        if let Some(offset) = self.measurement_label_offsets.get_mut(index) {
            offset[0] += delta.x;
            offset[1] += delta.y;
        }
    }

    /// Every distance and area measurement, in the order they were added.
    pub fn measurements(&self) -> &[PlotMeasurement] {
        &self.measurements
    }

    /// Add a measurement. The plot draws it on the next frame.
    pub fn add_measurement(&mut self, measurement: PlotMeasurement) {
        self.measurements.push(measurement);
    }

    /// Remove the measurement at `index`.
    pub fn remove_measurement(&mut self, index: usize) -> Option<PlotMeasurement> {
        if index < self.measurement_label_offsets.len() {
            self.measurement_label_offsets.remove(index);
        }
        (index < self.measurements.len()).then(|| self.measurements.remove(index))
    }

    /// Remove the newest measurement and return it.
    pub fn pop_measurement(&mut self) -> Option<PlotMeasurement> {
        self.measurement_label_offsets
            .truncate(self.measurements.len().saturating_sub(1));
        self.measurements.pop()
    }

    /// Remove every measurement.
    pub fn clear_measurements(&mut self) {
        self.measurements.clear();
        self.measurement_label_offsets.clear();
    }

    /// The filter/transform pipeline.
    pub fn pipeline(&self) -> &Pipeline {
        &self.inner.pipeline
    }

    /// The filter/transform pipeline, mutably.
    pub fn pipeline_mut(&mut self) -> &mut Pipeline {
        &mut self.inner.pipeline
    }

    /// Enable or disable one filter.
    pub fn toggle_filter(&mut self, filter: FilterKind) {
        self.inner.pipeline.toggle_filter(filter);
    }

    /// Enable or disable one filter explicitly.
    pub fn set_filter(&mut self, filter: FilterKind, enabled: bool) {
        self.inner.pipeline.set_filter(filter, enabled);
    }

    /// Replace the transform. A new transform clears measurements because the data
    /// domain changed.
    pub fn set_transform(&mut self, transform: Option<TransformKind>) {
        if self.inner.pipeline.transform != transform {
            self.inner.pipeline.set_transform(transform);
            self.clear_measurements();
        }
    }

    /// Disable every filter and transform.
    pub fn clear_analysis(&mut self) {
        self.inner.pipeline.clear();
    }

    /// Replace the live measurement settings and mark them user-edited.
    pub fn set_measurement(&mut self, measurement: MeasurementConfig) {
        self.measurement = measurement;
        self.inner.measurement_customized = true;
    }

    /// Clear every painted overlay: measurements, selection, annotations, and analysis.
    pub fn clear_overlays(&mut self) {
        self.clear_measurements();
        self.inner.selection = None;
        self.annotations.clear();
        self.inner.pipeline.clear();
    }

    /// Whether a clear action would remove anything.
    pub fn has_overlays(&self) -> bool {
        !self.measurements.is_empty() || !self.annotations.is_empty() || self.inner.has_overlays()
    }
}
