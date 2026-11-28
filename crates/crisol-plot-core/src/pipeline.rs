//! The filter and transform pipeline owned by a chart.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use super::filter::{FilterKind, FilterSettings};
use super::transforms::{TransformKind, TransformSettings};

/// The ordered filter chain and the optional transform.
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[derive(Clone, Debug, Default)]
pub struct Pipeline {
    /// Filters applied in this order.
    pub filters: Vec<FilterKind>,
    /// The transform applied after the filters.
    pub transform: Option<TransformKind>,
    /// Filter parameters.
    pub filter_settings: FilterSettings,
    /// Transform parameters.
    pub transform_settings: TransformSettings,
    #[cfg_attr(feature = "serde", serde(skip))]
    revision: u64,
}

impl Pipeline {
    /// Whether any filter or transform is active.
    pub fn is_active(&self) -> bool {
        !self.filters.is_empty() || self.transform.is_some()
    }

    /// Whether `filter` is in the chain.
    pub fn is_filter_enabled(&self, filter: FilterKind) -> bool {
        self.filters.contains(&filter)
    }

    /// Add or remove `filter`. Returns whether it is now enabled.
    pub fn toggle_filter(&mut self, filter: FilterKind) -> bool {
        if let Some(position) = self.filters.iter().position(|candidate| *candidate == filter) {
            self.filters.remove(position);
            self.touch();
            false
        } else {
            self.filters.push(filter);
            self.touch();
            true
        }
    }

    /// Enable or disable `filter` explicitly.
    pub fn set_filter(&mut self, filter: FilterKind, enabled: bool) {
        if enabled && !self.is_filter_enabled(filter) {
            self.filters.push(filter);
            self.touch();
        } else if !enabled {
            self.filters.retain(|candidate| *candidate != filter);
            self.touch();
        }
    }

    /// Replace the transform; `None` disables it.
    pub fn set_transform(&mut self, transform: Option<TransformKind>) {
        if self.transform != transform {
            self.transform = transform;
            self.touch();
        }
    }

    /// Remove every filter and the transform.
    pub fn clear(&mut self) {
        if self.is_active() {
            self.filters.clear();
            self.transform = None;
            self.touch();
        }
    }

    /// A counter that changes whenever the pipeline changes.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    fn touch(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggling_filters_updates_the_chain_and_revision() {
        let mut pipeline = Pipeline::default();
        let revision = pipeline.revision();
        assert!(pipeline.toggle_filter(FilterKind::Gaussian));
        assert!(pipeline.is_filter_enabled(FilterKind::Gaussian));
        assert!(pipeline.revision() > revision);
        assert!(!pipeline.toggle_filter(FilterKind::Gaussian));
        assert!(!pipeline.is_active());
    }

    #[test]
    fn clearing_the_pipeline_disables_everything() {
        let mut pipeline = Pipeline::default();
        pipeline.set_filter(FilterKind::Median, true);
        pipeline.set_transform(Some(TransformKind::Autocorrelation));
        pipeline.clear();
        assert!(!pipeline.is_active());
        assert!(pipeline.filters.is_empty());
        assert_eq!(pipeline.transform, None);
    }
}
