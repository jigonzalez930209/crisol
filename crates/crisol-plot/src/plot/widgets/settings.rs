//! The analysis menu and the chart-settings dialog.

use egui::{RichText, Ui};

use super::super::{FilterKind, MeasurementAreaStyle, MeasurementMode, PlotState, TransformKind};

/// The filters and transforms shown by the analysis icon.
pub(super) fn analysis_menu(ui: &mut Ui, state: &mut PlotState) {
    ui.set_min_width(260.0);
    ui.label(RichText::new("Filters").strong());
    for filter in FilterKind::ALL {
        let mut enabled = state.pipeline().is_filter_enabled(filter);
        if ui.checkbox(&mut enabled, filter.label()).changed() {
            state.pipeline_mut().set_filter(filter, enabled);
        }
        if enabled {
            ui.indent(("filter-params", filter), |ui| filter_parameters(ui, state, filter));
        }
    }
    ui.separator();
    ui.label(RichText::new("Transforms").strong());
    transform_radios(ui, state);
    ui.separator();
    if ui.button("Clear analysis").clicked() {
        state.clear_analysis();
    }
    ui.label(
        RichText::new(
            "Filters apply to every visible series. Transforms use the first series; \
             cross-correlation uses the first two.",
        )
        .small()
        .weak(),
    );
}

/// The chart-settings dialog opened by the gear icon.
pub(super) fn dialog(ctx: &egui::Context, id: egui::Id, state: &mut PlotState) {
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
                analysis_controls(ui, state);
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
    ui.selectable_value(&mut measurement.mode, MeasurementMode::Rectangle, "Rectangle");
    ui.selectable_value(&mut measurement.mode, MeasurementMode::CurveSegment, "Curve vs chord");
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

fn analysis_controls(ui: &mut Ui, state: &mut PlotState) {
    for filter in FilterKind::ALL {
        let mut enabled = state.pipeline().is_filter_enabled(filter);
        if ui.checkbox(&mut enabled, filter.label()).changed() {
            state.pipeline_mut().set_filter(filter, enabled);
        }
        if enabled {
            ui.indent(("filter-params", filter), |ui| filter_parameters(ui, state, filter));
        }
    }
    ui.separator();
    ui.label(RichText::new("Transforms").strong());
    transform_radios(ui, state);
}

/// The parameters of one enabled filter, shown inline where the filter is selected.
fn filter_parameters(ui: &mut Ui, state: &mut PlotState, filter: FilterKind) {
    let mut settings = state.pipeline().filter_settings;
    let mut changed = false;
    match filter {
        FilterKind::SavitzkyGolay => {
            changed |= ui
                .add(
                    egui::Slider::new(&mut settings.savgol_window, 5..=31)
                        .step_by(2.0)
                        .text("Window"),
                )
                .changed();
            changed |= ui
                .add(egui::Slider::new(&mut settings.savgol_order, 1..=5).text("Order"))
                .changed();
        }
        FilterKind::MovingAverage => {
            changed |= ui
                .add(
                    egui::Slider::new(&mut settings.moving_window, 3..=31)
                        .step_by(2.0)
                        .text("Window"),
                )
                .changed();
        }
        FilterKind::Gaussian => {
            changed |= ui
                .add(egui::Slider::new(&mut settings.gaussian_sigma, 0.5..=10.0).text("Sigma"))
                .changed();
        }
        FilterKind::Median => {
            changed |= ui
                .add(
                    egui::Slider::new(&mut settings.median_window, 3..=31)
                        .step_by(2.0)
                        .text("Window"),
                )
                .changed();
        }
        FilterKind::LowPass => {
            changed |= ui
                .add(egui::Slider::new(&mut settings.lowpass_alpha, 0.01..=1.0).text("Alpha"))
                .changed();
        }
        FilterKind::Notch => {
            changed |= ui
                .add(egui::Slider::new(&mut settings.notch_frequency, 0.01..=0.45).text("Frequency (cycles/sample)"))
                .changed();
            changed |= ui
                .add(egui::Slider::new(&mut settings.notch_q, 1.0..=50.0).text("Q (higher is narrower)"))
                .changed();
        }
        _ => {}
    }
    if changed {
        state.pipeline_mut().filter_settings = settings;
    }
}

fn transform_radios(ui: &mut Ui, state: &mut PlotState) {
    let current = state.pipeline().transform;
    for transform in TransformKind::ALL {
        if ui.radio(current == Some(transform), transform.label()).clicked() {
            state.set_transform(if current == Some(transform) {
                None
            } else {
                Some(transform)
            });
        }
    }
}
