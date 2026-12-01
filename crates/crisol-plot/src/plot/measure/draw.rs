//! Painting measurements and their label blocks.

use egui::{Align2, Color32, Pos2, Rect, pos2, vec2};

use super::*;
use crate::plot::scene::{Dash, Measure, Prim, Scene};
use crate::plot::transform::Transform;
use crate::plot::{Plot, PlotState};
use crisol_ui_kit::theme::Theme;

/// Draw every measurement and its labels. Returns each label box, for dragging.
pub(in crate::plot) fn paint(
    scene: &mut Scene,
    measure: &Measure,
    transform: &Transform,
    plot: &Plot<'_>,
    state: &PlotState,
    theme: &Theme,
) -> Vec<(usize, Rect)> {
    let mut labels = Vec::new();
    for (index, measurement) in state.measurements.iter().enumerate() {
        let offset = state.measurement_label_offset(index);
        match measurement {
            PlotMeasurement::Distance { start, end } => {
                let a = transform.to_screen(*start);
                let b = transform.to_screen(*end);
                if !a.is_finite() || !b.is_finite() {
                    continue;
                }
                scene.data.push(Prim::Line {
                    points: vec![a, b],
                    width: 1.5,
                    color: theme.warning,
                    dash: Dash::Dashed(5.0, 4.0),
                });
                for point in [a, b] {
                    scene.data.push(Prim::Circle {
                        center: point,
                        radius: 3.0,
                        fill: theme.warning,
                        stroke: None,
                    });
                }
                if let Some(summary) = measurement.distance_summary() {
                    let label = format!(
                        "d={}  Δx={}  Δy={}  slope={}  {}°",
                        number(summary.distance),
                        number(summary.dx),
                        number(summary.dy),
                        summary.slope.map_or_else(|| "∞".to_owned(), number),
                        number(summary.angle_deg)
                    );
                    if state.measurement.show_labels {
                        let rect = label_block(
                            scene,
                            measure,
                            pos2((a.x + b.x) * 0.5, (a.y + b.y) * 0.5) + vec2(8.0, -8.0) + offset,
                            &[label],
                            theme.warning,
                            theme,
                        );
                        labels.push((index, rect));
                    }
                }
            }
            PlotMeasurement::Area { bounds } => {
                let a = transform.to_screen([bounds.min_x, bounds.min_y]);
                let b = transform.to_screen([bounds.max_x, bounds.max_y]);
                if !a.is_finite() || !b.is_finite() {
                    continue;
                }
                let rect = Rect::from_two_pos(a, b).intersect(transform.frame);
                if rect.width() <= 0.0 || rect.height() <= 0.0 {
                    continue;
                }
                scene.data.push(Prim::Rect {
                    rect,
                    radius: 0.0,
                    fill: theme.link.gamma_multiply(0.08),
                    stroke: Some((1.0, theme.link)),
                });
                let width = bounds.max_x - bounds.min_x;
                let height = bounds.max_y - bounds.min_y;
                let mut lines = vec![format!(
                    "area={}  Δx={}  Δy={}",
                    number(width * height),
                    number(width),
                    number(height)
                )];
                let stats = region_measurements(plot, state, *bounds);
                for (index, series) in stats.iter().enumerate() {
                    if index == 4 {
                        lines.push("…".to_owned());
                        break;
                    }
                    lines.push(format!(
                        "{}: min={} max={} ∫={}",
                        series.series,
                        series
                            .min
                            .map_or_else(|| "—".to_owned(), |value| number(value.point[1])),
                        series
                            .max
                            .map_or_else(|| "—".to_owned(), |value| number(value.point[1])),
                        number(series.integral)
                    ));
                    draw_extrema(scene, measure, transform, series, theme, state.measurement.show_labels);
                }
                if state.measurement.show_labels {
                    let rect = label_block(
                        scene,
                        measure,
                        rect.left_top() + vec2(6.0, 6.0) + offset,
                        &lines,
                        theme.link,
                        theme,
                    );
                    labels.push((index, rect));
                }
            }
            PlotMeasurement::CurveArea { .. } => {
                if let Some(rect) = curve::paint(scene, measure, transform, plot, state, theme, measurement, offset) {
                    labels.push((index, rect));
                }
            }
        }
    }
    labels
}

fn draw_extrema(
    scene: &mut Scene,
    measure: &Measure,
    transform: &Transform,
    series: &SeriesMeasurement,
    theme: &Theme,
    show_labels: bool,
) {
    for (extremum, color, name) in [(series.min, theme.success, "min"), (series.max, theme.danger, "max")] {
        let Some(extremum) = extremum else {
            continue;
        };
        let position = transform.to_screen(extremum.point);
        if !position.is_finite() {
            continue;
        }
        scene.data.push(Prim::Circle {
            center: position,
            radius: 2.5,
            fill: color,
            stroke: None,
        });
        let slope = extremum.slope.map_or_else(|| "—".to_owned(), number);
        let text = format!("{name} {} · slope {slope}", number(extremum.point[1]));
        let (width, height, _) = measure.text(&text, 10.0);
        if show_labels {
            scene
                .over
                .push(measure.label(position + vec2(4.0, -height), Align2::LEFT_BOTTOM, &text, 10.0, color));
        }
        let _ = width;
    }
}

pub(super) fn label_block(
    scene: &mut Scene,
    measure: &Measure,
    at: Pos2,
    lines: &[String],
    color: Color32,
    theme: &Theme,
) -> Rect {
    let (width, height) = lines
        .iter()
        .map(|line| measure.text(line, 10.0))
        .fold((0.0_f32, 0.0_f32), |(width, height), (line_width, line_height, _)| {
            (width.max(line_width), height + line_height + 2.0)
        });
    let frame = scene.frame;
    let size = vec2(width + 10.0, height + 6.0);
    let mut origin = pos2(at.x, at.y);
    if origin.x + size.x > frame.right() - 2.0 {
        origin.x = frame.right() - size.x - 2.0;
    }
    if origin.y + size.y > frame.bottom() - 2.0 {
        origin.y = frame.bottom() - size.y - 2.0;
    }
    origin.x = origin.x.max(frame.left() + 2.0);
    origin.y = origin.y.max(frame.top() + 2.0);
    let rect = Rect::from_min_size(origin, size);
    scene.over.push(Prim::Rect {
        rect,
        radius: 3.0,
        fill: theme.surface.gamma_multiply(0.94),
        stroke: Some((1.0, color.gamma_multiply(0.6))),
    });
    let mut y = rect.top() + 3.0;
    for line in lines {
        scene
            .over
            .push(measure.label(pos2(rect.left() + 5.0, y), Align2::LEFT_TOP, line, 10.0, theme.text));
        let (_, line_height, _) = measure.text(line, 10.0);
        y += line_height + 2.0;
    }
    rect
}

/// A compact number for labels: fixed decimals for the common range, scientific
/// notation for very large or very small values, and thousands separators.
pub(super) fn number(value: f64) -> String {
    if !value.is_finite() {
        return "—".to_owned();
    }
    if value == 0.0 {
        return "0".to_owned();
    }
    let magnitude = value.abs();
    if !(1.0e-3..1.0e6).contains(&magnitude) {
        return format!("{value:.3e}");
    }
    let decimals = if magnitude >= 1000.0 {
        1
    } else if magnitude >= 10.0 {
        2
    } else {
        4
    };
    let mut text = format!("{value:.decimals$}");
    if text.contains('.') {
        text = text.trim_end_matches('0').trim_end_matches('.').to_owned();
    }
    text
}
