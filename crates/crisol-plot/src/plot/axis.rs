//! Axis scales, ticks, and the plot-local screen transform.

pub(super) use super::transform::{SecondAxis, Transform};
#[doc(inline)]
pub use crisol_plot_core::axis::{Bounds, Minor, Scale, Tick, TickRules, format_readout, ticks};

use super::config::AxisConfig;

/// Tick placement rules for one axis configuration.
pub(super) fn tick_rules(axis: &AxisConfig) -> TickRules<'_> {
    TickRules {
        step: axis.major_step,
        minor: axis.minor,
        decimals: axis.decimals,
        categories: axis.categories.as_deref(),
    }
}
