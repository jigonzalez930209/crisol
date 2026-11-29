//! Render the plots inside a `HostSpec` without a window.
//!
//! This is the second independent headless application: a small library plus the
//! `crisol-report` binary. It consumes the core spec and the headless plot renderer and
//! never links egui.

use std::error::Error;
use std::fmt;

use crisol_core::color::Rgba;
use crisol_core::spec::{HostSpec, SeriesSpec as HostSeries, WidgetSpec};
use crisol_plot_core::spec::{PlotSpec, SeriesKind, SeriesSpec};
use crisol_plot_render::Format;

/// What can go wrong while rendering a report.
#[derive(Debug)]
#[non_exhaustive]
pub enum ReportError {
    /// The HostSpec JSON is invalid.
    Spec(String),
    /// The spec has no plot widget.
    NoPlot,
    /// A plot widget has no inline points (dataset series arrive through a host).
    DatasetSeries(String),
    /// The renderer rejected the chart.
    Render(String),
}

impl fmt::Display for ReportError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spec(message) => write!(formatter, "invalid host spec: {message}"),
            Self::NoPlot => formatter.write_str("the spec has no plot widget"),
            Self::DatasetSeries(name) => {
                write!(
                    formatter,
                    "series `{name}` reads a dataset; a headless report needs inline points"
                )
            }
            Self::Render(message) => write!(formatter, "the chart could not be rendered: {message}"),
        }
    }
}

impl Error for ReportError {}

/// One report: how many widgets were inspected and the rendered bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// The window title from the spec.
    pub title: String,
    /// Top-level widgets and nested children visited.
    pub widgets: usize,
    /// Plot widgets found.
    pub plots: usize,
    /// The rendered document.
    pub bytes: Vec<u8>,
}

/// Parse `json` and render its first plot in `format`.
///
/// # Errors
/// When the spec is invalid, has no plot, uses a dataset series, or fails to render.
pub fn render_host_spec(json: &str, format: Format) -> Result<Report, ReportError> {
    let spec = HostSpec::from_json(json).map_err(ReportError::Spec)?;
    let mut plots = Vec::new();
    let mut widgets = 0;
    collect(&spec.widgets, &mut plots, &mut widgets);
    let first = plots.first().ok_or(ReportError::NoPlot)?;
    let chart = chart_spec(first)?;
    let bytes = crisol_plot_render::render(&chart, format).map_err(|error| ReportError::Render(error.to_string()))?;
    Ok(Report {
        title: spec.window.title,
        widgets,
        plots: plots.len(),
        bytes,
    })
}

fn collect<'a>(widgets: &'a [WidgetSpec], plots: &mut Vec<&'a WidgetSpec>, count: &mut usize) {
    for widget in widgets {
        *count += 1;
        match widget {
            WidgetSpec::Plot { .. } => plots.push(widget),
            WidgetSpec::Row { children, .. }
            | WidgetSpec::Column { children, .. }
            | WidgetSpec::Card { children, .. } => collect(children, plots, count),
            WidgetSpec::Tabs { children, .. } => {
                for group in children {
                    collect(group, plots, count);
                }
            }
            _ => {}
        }
    }
}

fn chart_spec(widget: &WidgetSpec) -> Result<PlotSpec, ReportError> {
    let WidgetSpec::Plot {
        title, series, height, ..
    } = widget
    else {
        return Err(ReportError::NoPlot);
    };
    let height = if height.is_finite() && *height > 0.0 {
        (*height).clamp(1.0, 16_384.0) as u32
    } else {
        360
    };
    let mut chart = PlotSpec::new(900, height).title(title.clone());
    for source in series {
        chart = chart.series(convert_series(source)?);
    }
    Ok(chart)
}

fn convert_series(source: &HostSeries) -> Result<SeriesSpec, ReportError> {
    if source.points.is_empty() && source.dataset.is_some() {
        return Err(ReportError::DatasetSeries(source.name.clone()));
    }
    let kind = match source.style.as_str() {
        "scatter" => SeriesKind::Scatter,
        "area" => SeriesKind::Area,
        "bars" | "bar" => SeriesKind::Bars,
        "step" => SeriesKind::Step,
        _ => SeriesKind::Line,
    };
    let mut series = SeriesSpec {
        kind,
        points: source.points.clone(),
        ..SeriesSpec::default()
    };
    series.name = source.name.clone();
    series.width = source.width.unwrap_or(1.5);
    if let Some(color) = source.color.as_deref() {
        series.color = parse_hex(color);
    }
    Ok(series)
}

fn parse_hex(value: &str) -> Option<Rgba> {
    let hex = value.strip_prefix('#')?;
    if hex.len() != 6 {
        return None;
    }
    let channel = |range: std::ops::Range<usize>| u8::from_str_radix(hex.get(range)?, 16).ok();
    Some(Rgba::from_rgb(channel(0..2)?, channel(2..4)?, channel(4..6)?))
}
