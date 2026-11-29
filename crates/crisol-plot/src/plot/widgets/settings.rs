//! The analysis menu and the chart-settings dialog.

use egui::{Color32, RichText, Sense, Ui, Vec2};

use super::super::{FilterKind, MeasurementAreaStyle, MeasurementMode, PlotState, TransformKind};
use crisol_ui_kit::Icons;

/// The toolbar paints its glyphs at 14 pt; the analysis grid uses the requested 15 %
/// larger size.
const ANALYSIS_GLYPH: f32 = 14.0 * 1.15;
const ANALYSIS_CELL: f32 = 30.0;
const ANALYSIS_GAP: f32 = 6.0;

/// The filters and transforms shown by the analysis icon.
pub(super) fn analysis_menu(ui: &mut Ui, icons: &mut Icons, state: &mut PlotState) {
    let columns = if ui.ctx().content_rect().width() < 620.0 { 3 } else { 4 };
    ui.set_min_width(if columns == 4 { 180.0 } else { 160.0 });
    ui.label(RichText::new("Filters").strong());

    let clicked_filter = filter_grid(ui, icons, state, columns);
    if let Some(filter) = clicked_filter {
        let enabled = state.pipeline().is_filter_enabled(filter);
        state.set_filter(filter, !enabled);
        state.analysis_filter = (!enabled).then_some(filter);
    }

    let selected = state
        .analysis_filter
        .filter(|filter| state.pipeline().is_filter_enabled(*filter))
        .or_else(|| {
            FilterKind::ALL
                .iter()
                .copied()
                .find(|filter| state.pipeline().is_filter_enabled(*filter))
        });
    if let Some(filter) = selected {
        filter_parameters_row(ui, state, filter);
    }

    ui.separator();
    ui.label(RichText::new("Transforms").strong());
    if let Some(transform) = transform_grid(ui, icons, state, columns) {
        state.set_transform(if state.pipeline().transform == Some(transform) {
            None
        } else {
            Some(transform)
        });
    }

    ui.separator();
    if ui.button("Clear analysis").clicked() {
        state.clear_analysis();
    }
}

/// The chart-settings dialog opened by the gear icon.
pub(super) fn dialog(ctx: &egui::Context, id: egui::Id, icons: &mut Icons, state: &mut PlotState) {
    let mut open = state.settings_open;
    egui::Window::new("Chart settings")
        .id(id.with("chart_settings_dialog"))
        .open(&mut open)
        .resizable(true)
        .collapsible(false)
        .default_width(360.0)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical().max_height(520.0).show(ui, |ui| {
                measurement_controls(ui, state);
                ui.separator();
                ui.label(RichText::new("Analysis").strong());
                analysis_controls(ui, icons, state);
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("Clear measurements").clicked() {
                        state.clear_measurements();
                    }
                    if ui.button("Clear analysis").clicked() {
                        state.clear_analysis();
                    }
                    if ui.button("Close").clicked() {
                        state.settings_open = false;
                    }
                });
                ui.label(
                    RichText::new("Changes apply immediately. The gear also emits settings_requested for applications with their own dialog.")
                        .small()
                        .weak(),
                );
            });
        });
    state.settings_open = open;
}

fn measurement_controls(ui: &mut Ui, state: &mut PlotState) {
    let mut measurement = state.measurement;
    ui.label(RichText::new("Measurement").strong());
    ui.label("Area tool");
    ui.selectable_value(
        &mut measurement.mode,
        MeasurementMode::CurveSegment,
        "Integral (curve vs line)",
    );
    ui.selectable_value(&mut measurement.mode, MeasurementMode::Rectangle, "Rectangle");
    ui.label("Area label");
    ui.selectable_value(
        &mut measurement.area_style,
        MeasurementAreaStyle::Absolute,
        "Absolute area",
    );
    ui.selectable_value(&mut measurement.area_style, MeasurementAreaStyle::Signed, "Signed area");
    ui.add(egui::Slider::new(&mut measurement.snap_radius, 4.0..=30.0).text("Snap radius (pt)"));
    ui.checkbox(&mut measurement.show_labels, "Show labels");
    if measurement != state.measurement {
        state.set_measurement(measurement);
    }
}

fn analysis_controls(ui: &mut Ui, icons: &mut Icons, state: &mut PlotState) {
    let clicked_filter = filter_grid(ui, icons, state, 4);
    if let Some(filter) = clicked_filter {
        let enabled = state.pipeline().is_filter_enabled(filter);
        state.set_filter(filter, !enabled);
        state.analysis_filter = (!enabled).then_some(filter);
    }
    let selected = state
        .analysis_filter
        .filter(|filter| state.pipeline().is_filter_enabled(*filter))
        .or_else(|| {
            FilterKind::ALL
                .iter()
                .copied()
                .find(|filter| state.pipeline().is_filter_enabled(*filter))
        });
    if let Some(filter) = selected {
        filter_parameters_row(ui, state, filter);
    }
    ui.separator();
    ui.label(RichText::new("Transforms").strong());
    if let Some(transform) = transform_grid(ui, icons, state, 4) {
        state.set_transform(if state.pipeline().transform == Some(transform) {
            None
        } else {
            Some(transform)
        });
    }
}

fn filter_grid(ui: &mut Ui, icons: &mut Icons, state: &PlotState, columns: usize) -> Option<FilterKind> {
    let mut clicked = None;
    egui::Grid::new(ui.scope_id().with("analysis-filter-grid"))
        .num_columns(columns)
        .spacing([ANALYSIS_GAP, ANALYSIS_GAP])
        .show(ui, |ui| {
            for (index, filter) in FilterKind::ALL.iter().enumerate() {
                let enabled = state.pipeline().is_filter_enabled(*filter);
                let tooltip = format!("{}\n{}", filter.label(), filter_description(*filter));
                if analysis_cell(ui, icons, filter_icon(*filter), &tooltip, enabled).clicked() {
                    clicked = Some(*filter);
                }
                if (index + 1) % columns == 0 {
                    ui.end_row();
                }
            }
            if !FilterKind::ALL.len().is_multiple_of(columns) {
                ui.end_row();
            }
        });
    clicked
}

fn transform_grid(ui: &mut Ui, icons: &mut Icons, state: &PlotState, columns: usize) -> Option<TransformKind> {
    let mut clicked = None;
    egui::Grid::new(ui.scope_id().with("analysis-transform-grid"))
        .num_columns(columns)
        .spacing([ANALYSIS_GAP, ANALYSIS_GAP])
        .show(ui, |ui| {
            for (index, transform) in TransformKind::ALL.iter().enumerate() {
                let active = state.pipeline().transform == Some(*transform);
                let tooltip = format!("{}\n{}", transform.label(), transform_description(*transform));
                if analysis_cell(ui, icons, transform_icon(*transform), &tooltip, active).clicked() {
                    clicked = Some(*transform);
                }
                if (index + 1) % columns == 0 {
                    ui.end_row();
                }
            }
            if !TransformKind::ALL.len().is_multiple_of(columns) {
                ui.end_row();
            }
        });
    clicked
}

/// The parameters of one selected filter, as text-entry boxes in one row.
fn filter_parameters_row(ui: &mut Ui, state: &mut PlotState, filter: FilterKind) {
    let mut settings = state.pipeline().filter_settings;
    let mut changed = false;
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        match filter {
            FilterKind::SavitzkyGolay => {
                changed |= parameter_usize(ui, "Window", &mut settings.savgol_window, 5..=31, 2.0);
                changed |= parameter_usize(ui, "Order", &mut settings.savgol_order, 1..=5, 1.0);
            }
            FilterKind::MovingAverage => {
                changed |= parameter_usize(ui, "Window", &mut settings.moving_window, 3..=31, 2.0);
            }
            FilterKind::Gaussian => {
                changed |= parameter_f64(ui, "Sigma", &mut settings.gaussian_sigma, 0.5..=10.0, 0.1);
            }
            FilterKind::Median => {
                changed |= parameter_usize(ui, "Window", &mut settings.median_window, 3..=31, 2.0);
            }
            FilterKind::LowPass => {
                changed |= parameter_f64(ui, "Alpha", &mut settings.lowpass_alpha, 0.01..=1.0, 0.01);
            }
            FilterKind::Notch => {
                changed |= parameter_f64(ui, "Frequency", &mut settings.notch_frequency, 0.01..=0.45, 0.005);
                changed |= parameter_f64(ui, "Q", &mut settings.notch_q, 1.0..=50.0, 0.5);
            }
            _ => {}
        }
    });
    if changed {
        state.pipeline_mut().filter_settings = settings;
    }
}

fn parameter_usize(
    ui: &mut Ui,
    label: &str,
    value: &mut usize,
    range: std::ops::RangeInclusive<usize>,
    speed: f64,
) -> bool {
    let label = ui.label(label);
    ui.add(egui::DragValue::new(value).range(range).speed(speed).fixed_decimals(0))
        .labelled_by(label.id)
        .changed()
}

fn parameter_f64(ui: &mut Ui, label: &str, value: &mut f64, range: std::ops::RangeInclusive<f64>, speed: f64) -> bool {
    let label = ui.label(label);
    ui.add(egui::DragValue::new(value).range(range).speed(speed))
        .labelled_by(label.id)
        .changed()
}

fn analysis_cell(ui: &mut Ui, icons: &mut Icons, icon: &str, tooltip: &str, active: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(ANALYSIS_CELL), Sense::click());
    let fill = if active {
        ui.visuals().selection.bg_fill
    } else if response.hovered() {
        ui.visuals().widgets.hovered.weak_bg_fill
    } else {
        Color32::TRANSPARENT
    };
    ui.painter()
        .rect_filled(rect, crisol_ui_kit::style::get(ui.ctx()).item(), fill);
    let color = if active || response.hovered() {
        ui.visuals().text_color()
    } else {
        ui.visuals().weak_text_color()
    };
    icons.paint(ui, icon, rect.center(), ANALYSIS_GLYPH, color);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, active, tooltip));
    response.on_hover_text(tooltip)
}

fn filter_icon(filter: FilterKind) -> &'static str {
    match filter {
        FilterKind::SavitzkyGolay => "lucide-waves",
        FilterKind::MovingAverage => "lucide-chart-line",
        FilterKind::Gaussian => "lucide-bell",
        FilterKind::Median => "lucide-bar-chart-3",
        FilterKind::LowPass => "lucide-filter",
        FilterKind::Notch => "lucide-radio-tower",
        _ => "lucide-filter",
    }
}

fn filter_description(filter: FilterKind) -> &'static str {
    match filter {
        FilterKind::SavitzkyGolay => "Polynomial smoothing that keeps peaks and the local line shape.",
        FilterKind::MovingAverage => "Centered mean over a short window; a gentle smoother.",
        FilterKind::Gaussian => "Gaussian-weighted mean; soft, symmetric smoothing.",
        FilterKind::Median => "Removes impulsive spikes while keeping steps and edges.",
        FilterKind::LowPass => "First-order exponential smoother that follows slow changes.",
        FilterKind::Notch => "Band-stop filter that rejects one chosen frequency.",
        _ => "Filter the visible series.",
    }
}

fn transform_icon(transform: TransformKind) -> &'static str {
    match transform {
        TransformKind::Fft => "lucide-audio-waveform",
        TransformKind::InverseFft => "lucide-refresh-ccw",
        TransformKind::PowerSpectrum => "lucide-chart-no-axes-column",
        TransformKind::Autocorrelation => "lucide-repeat-2",
        TransformKind::CrossCorrelation => "lucide-git-compare",
        TransformKind::HilbertEnvelope => "lucide-activity",
        TransformKind::Cepstrum => "lucide-audio-lines",
        _ => "lucide-audio-waveform",
    }
}

fn transform_description(transform: TransformKind) -> &'static str {
    match transform {
        TransformKind::Fft => "Magnitude spectrum of the first visible series.",
        TransformKind::InverseFft => "Rebuilds a signal from its frequency spectrum.",
        TransformKind::PowerSpectrum => "One-sided power spectral density.",
        TransformKind::Autocorrelation => "Similarity of the series with itself by lag.",
        TransformKind::CrossCorrelation => "Similarity between the first two series by lag.",
        TransformKind::HilbertEnvelope => "Magnitude envelope of the analytic signal.",
        TransformKind::Cepstrum => "Spectrum of the log spectrum; exposes periodic structure.",
        _ => "Transform the first visible series.",
    }
}
