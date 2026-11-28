//! The filter and transform pipeline: the settings live in `crisol-plot-core`; this
//! adapter rebuilds plot series.

#[doc(inline)]
pub use crisol_plot_core::filter::apply_filters;
#[doc(inline)]
pub use crisol_plot_core::pipeline::Pipeline;
#[doc(inline)]
pub use crisol_plot_core::transforms::apply_transform;

use super::series::Series;

/// Apply a core pipeline to plot series.
pub(super) trait PipelineSeries {
    /// Apply the pipeline to `series`.
    ///
    /// Filters preserve every series. A transform replaces the data with its result
    /// (cross-correlation uses the first two visible series).
    fn process(&self, series: &[Series<'_>]) -> Vec<Series<'static>>;
}

impl PipelineSeries for Pipeline {
    fn process(&self, series: &[Series<'_>]) -> Vec<Series<'static>> {
        if !self.is_active() {
            return Vec::new();
        }
        let filtered = series
            .iter()
            .map(|series| {
                let data = apply_filters(series.data(), &self.filters, &self.filter_settings);
                (series, data)
            })
            .collect::<Vec<_>>();
        if let Some(transform) = self.transform {
            let inputs = filtered.iter().map(|(_, data)| data.as_slice()).collect::<Vec<_>>();
            let output = apply_transform(transform, &inputs, &self.transform_settings);
            let Some((first, _)) = filtered.first().filter(|_| !output.is_empty()) else {
                return Vec::new();
            };
            let mut processed = first.with_data(output, true);
            processed.name = format!("{} · {}", first.name(), transform.label());
            return vec![processed];
        }
        filtered
            .into_iter()
            .map(|(series, data)| series.with_data(data, false))
            .collect()
    }
}
