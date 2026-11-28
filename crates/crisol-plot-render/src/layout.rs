//! Chart layout: ranges, ticks, text, series, and legend as renderer primitives.

use crisol_core::color::Rgba;
use crisol_core::data::Bounds;
use crisol_plot_core::axis::{Scale, TickRules, ticks};
use crisol_plot_core::math_text::to_unicode_math;
use crisol_plot_core::spec::{MarkerSpec, PlotSpec, PlotTheme, SeriesKind, SeriesSpec};
use crisol_plot_core::transform::{ScreenPoint, ScreenRect, Transform};

use crate::RenderError;
use crate::scene::{Anchor, Prim};
use crate::text;

pub(crate) struct Scene {
    pub prims: Vec<Prim>,
}

const TICK_SPACING: f32 = 54.0;

pub(crate) fn build(spec: &PlotSpec) -> Result<Scene, RenderError> {
    let font = text::font()?;
    let theme = spec.theme.clone().unwrap_or_default();
    let width = spec.width as f32;
    let height = spec.height as f32;
    let title_room = if spec.title.is_some() { 28.0 } else { 10.0 };
    let x_label_room = if spec.x_label.is_some() { 20.0 } else { 6.0 };
    let y_label_room = if spec.y_label.is_some() { 16.0 } else { 6.0 };
    let plot = ScreenRect::from_min_max(
        ScreenPoint::new(56.0 + y_label_room, title_room + 8.0),
        ScreenPoint::new(width - 22.0, height - 34.0 - x_label_room),
    );
    if !plot.is_positive() {
        return Err(RenderError::Empty);
    }
    let (x0, x1, y0, y1) = ranges(spec);
    let view = Bounds::from_corners(
        [spec.x_scale.forward(x0), spec.y_scale.forward(y0)],
        [spec.x_scale.forward(x1), spec.y_scale.forward(y1)],
    );
    let view = sanitize_view(view, spec.x_scale, spec.y_scale);
    let transform = Transform {
        frame: plot,
        view,
        x_scale: spec.x_scale,
        y_scale: spec.y_scale,
        y2: None,
    };
    let mut scene = Scene { prims: Vec::new() };
    scene.prims.push(Prim::Rect {
        rect: ScreenRect::from_min_size(ScreenPoint::ZERO, width, height),
        fill: theme.background,
        stroke: None,
    });
    scene.prims.push(Prim::Rect {
        rect: plot,
        fill: theme.plot_background,
        stroke: None,
    });
    let x_ticks = ticks(
        spec.x_scale,
        view.min_x,
        view.max_x,
        plot.width(),
        TICK_SPACING,
        TickRules::default(),
    );
    let y_ticks = ticks(
        spec.y_scale,
        view.min_y,
        view.max_y,
        plot.height(),
        TICK_SPACING * 0.8,
        TickRules::default(),
    );
    if spec.grid {
        for tick in x_ticks.iter().filter(|tick| tick.major) {
            let x = transform.scaled_to_screen(tick.value, view.min_y).x;
            scene
                .prims
                .push(Prim::vline(x, plot.top(), plot.bottom(), 1.0, theme.grid));
        }
        for tick in y_ticks.iter().filter(|tick| tick.major) {
            let y = transform.scaled_to_screen(view.min_x, tick.value).y;
            scene
                .prims
                .push(Prim::hline(plot.left(), plot.right(), y, 1.0, theme.grid));
        }
    }
    for (index, series) in spec.series.iter().enumerate() {
        draw_series(&mut scene, spec, series, &transform, &theme, index);
    }
    scene.prims.push(Prim::Rect {
        rect: plot,
        fill: Rgba::TRANSPARENT,
        stroke: Some((1.0, theme.axis)),
    });
    let tick_size = 11.0_f32;
    for tick in &x_ticks {
        if !tick.major {
            continue;
        }
        let x = transform.scaled_to_screen(tick.value, view.min_y).x;
        scene
            .prims
            .push(Prim::vline(x, plot.bottom(), plot.bottom() + 4.0, 1.0, theme.axis));
        scene.prims.push(Prim::Text {
            pos: ScreenPoint::new(x, plot.bottom() + 7.0),
            text: tick.label.clone(),
            size: tick_size,
            color: theme.text,
            anchor: Anchor::Center,
        });
    }
    for tick in &y_ticks {
        if !tick.major {
            continue;
        }
        let y = transform.scaled_to_screen(view.min_x, tick.value).y;
        scene
            .prims
            .push(Prim::hline(plot.left() - 4.0, plot.left(), y, 1.0, theme.axis));
        scene.prims.push(Prim::Text {
            pos: ScreenPoint::new(plot.left() - 7.0, y - tick_size * 0.5),
            text: tick.label.clone(),
            size: tick_size,
            color: theme.text,
            anchor: Anchor::Right,
        });
    }
    if let Some(title) = &spec.title {
        scene.prims.push(Prim::Text {
            pos: ScreenPoint::new(plot.center().x, 6.0),
            text: to_unicode_math(title),
            size: 16.0,
            color: theme.text,
            anchor: Anchor::Center,
        });
    }
    if let Some(label) = &spec.x_label {
        scene.prims.push(Prim::Text {
            pos: ScreenPoint::new(plot.center().x, height - 18.0),
            text: to_unicode_math(label),
            size: 12.0,
            color: theme.text,
            anchor: Anchor::Center,
        });
    }
    if let Some(label) = &spec.y_label {
        scene.prims.push(Prim::Text {
            pos: ScreenPoint::new(4.0, plot.top()),
            text: to_unicode_math(label),
            size: 12.0,
            color: theme.text,
            anchor: Anchor::Left,
        });
    }
    if spec.legend {
        legend(&mut scene, spec, &theme, plot, &font);
    }
    Ok(scene)
}

fn ranges(spec: &PlotSpec) -> (f64, f64, f64, f64) {
    let mut x_range = (f64::INFINITY, f64::NEG_INFINITY);
    let mut y_range = (f64::INFINITY, f64::NEG_INFINITY);
    for series in &spec.series {
        for point in &series.points {
            x_range.0 = x_range.0.min(point[0]);
            x_range.1 = x_range.1.max(point[0]);
            y_range.0 = y_range.0.min(point[1]);
            y_range.1 = y_range.1.max(point[1]);
        }
        if matches!(series.kind, SeriesKind::Bars | SeriesKind::Area) {
            y_range.0 = y_range.0.min(series.baseline);
            y_range.1 = y_range.1.max(series.baseline);
        }
    }
    let (x0, x1) = spec.x_range.map_or(x_range, |range| (range[0], range[1]));
    let (y0, y1) = spec.y_range.map_or(y_range, |range| (range[0], range[1]));
    (expand(x0, x1), expand(y0, y1)).to_quad()
}

fn expand(min: f64, max: f64) -> (f64, f64) {
    if !min.is_finite() || !max.is_finite() {
        return (-1.0, 1.0);
    }
    if (max - min).abs() < f64::EPSILON {
        let pad = if max == 0.0 { 1.0 } else { max.abs() * 0.1 };
        return (min - pad, max + pad);
    }
    (min, max)
}

trait Quad {
    fn to_quad(self) -> (f64, f64, f64, f64);
}

impl Quad for ((f64, f64), (f64, f64)) {
    fn to_quad(self) -> (f64, f64, f64, f64) {
        (self.0.0, self.0.1, self.1.0, self.1.1)
    }
}

fn sanitize_view(mut view: Bounds, x_scale: Scale, y_scale: Scale) -> Bounds {
    if !view.is_valid() || view.width() <= 0.0 || view.height() <= 0.0 {
        view = Bounds::from_corners([0.0, 0.0], [1.0, 1.0]);
    }
    if !view.min_x.is_finite() || !view.max_x.is_finite() {
        view.min_x = 0.0;
        view.max_x = 1.0;
    }
    if !view.min_y.is_finite() || !view.max_y.is_finite() {
        view.min_y = 0.0;
        view.max_y = 1.0;
    }
    if matches!(x_scale, Scale::Log10) && view.max_x <= 0.0 {
        view.min_x = 0.0;
        view.max_x = 1.0;
    }
    if matches!(y_scale, Scale::Log10) && view.max_y <= 0.0 {
        view.min_y = 0.0;
        view.max_y = 1.0;
    }
    view
}

fn color_for(series: &SeriesSpec, theme: &PlotTheme, index: usize) -> Rgba {
    series.color.unwrap_or_else(|| theme.series_color(index))
}

fn translucent(color: Rgba, opacity: f32) -> Rgba {
    let [r, g, b, a] = color.to_array();
    let alpha = (f32::from(a) * opacity.clamp(0.0, 1.0)).round() as u8;
    Rgba::from_rgba_unmultiplied(r, g, b, alpha)
}

fn draw_series(
    scene: &mut Scene,
    spec: &PlotSpec,
    series: &SeriesSpec,
    transform: &Transform,
    theme: &PlotTheme,
    index: usize,
) {
    let color = color_for(series, theme, index);
    let screen: Vec<ScreenPoint> = series.points.iter().map(|point| transform.to_screen(*point)).collect();
    let width = series.width.max(0.5);
    match series.kind {
        SeriesKind::Line => {
            push_line(scene, &screen, width, color);
            if let Some(marker) = series.marker {
                markers(scene, &screen, marker, width + 2.0, color);
            }
        }
        SeriesKind::Step => {
            let mut stepped = Vec::with_capacity(screen.len() * 2);
            for (index, point) in screen.iter().enumerate() {
                stepped.push(*point);
                if let Some(next) = screen.get(index + 1) {
                    stepped.push(ScreenPoint::new(next.x, point.y));
                }
            }
            push_line(scene, &stepped, width, color);
        }
        SeriesKind::Scatter => {
            markers(
                scene,
                &screen,
                series.marker.unwrap_or(MarkerSpec::Circle),
                width + 2.0,
                color,
            );
        }
        SeriesKind::Area => {
            let base = transform
                .to_screen([series.points.first().map_or(0.0, |p| p[0]), series.baseline])
                .y;
            let mut polygon = screen.clone();
            if let Some(last) = screen.last() {
                polygon.push(ScreenPoint::new(last.x, base));
            }
            if let Some(first) = screen.first() {
                polygon.push(ScreenPoint::new(first.x, base));
            }
            scene.prims.push(Prim::Polygon {
                points: polygon,
                fill: translucent(color, series.fill_opacity),
                stroke: None,
            });
            push_line(scene, &screen, width, color);
        }
        SeriesKind::Bars => {
            let step = bar_width(series);
            for (point, position) in series.points.iter().zip(&screen) {
                let x = transform.to_screen([point[0] - step * 0.5, point[1]]).x;
                let right = transform.to_screen([point[0] + step * 0.5, point[1]]).x;
                let base = transform.to_screen([point[0], series.baseline]).y;
                scene.prims.push(Prim::Rect {
                    rect: ScreenRect::from_min_max(ScreenPoint::new(x, position.y), ScreenPoint::new(right, base)),
                    fill: translucent(color, series.fill_opacity.max(0.3)),
                    stroke: Some((width, color)),
                });
            }
        }
        _ => {}
    }
    let _ = spec;
}

fn bar_width(series: &SeriesSpec) -> f64 {
    if let Some(width) = series.bar_width {
        return width;
    }
    let mut smallest = f64::INFINITY;
    for pair in series.points.windows(2) {
        let delta = (pair[1][0] - pair[0][0]).abs();
        if delta > 0.0 {
            smallest = smallest.min(delta);
        }
    }
    if smallest.is_finite() { smallest * 0.8 } else { 0.8 }
}

fn push_line(scene: &mut Scene, points: &[ScreenPoint], width: f32, color: Rgba) {
    if points.len() >= 2 {
        scene.prims.push(Prim::Line {
            points: points.to_vec(),
            width,
            color,
        });
    }
}

fn markers(scene: &mut Scene, points: &[ScreenPoint], marker: MarkerSpec, radius: f32, color: Rgba) {
    for point in points {
        match marker {
            MarkerSpec::Circle => scene.prims.push(Prim::Circle {
                center: *point,
                radius,
                fill: color,
                stroke: None,
            }),
            MarkerSpec::Ring => scene.prims.push(Prim::Circle {
                center: *point,
                radius,
                fill: Rgba::TRANSPARENT,
                stroke: Some((1.5, color)),
            }),
            MarkerSpec::Square => scene.prims.push(Prim::Rect {
                rect: ScreenRect::from_min_max(
                    ScreenPoint::new(point.x - radius, point.y - radius),
                    ScreenPoint::new(point.x + radius, point.y + radius),
                ),
                fill: color,
                stroke: None,
            }),
            MarkerSpec::Diamond => scene.prims.push(Prim::Polygon {
                points: vec![
                    ScreenPoint::new(point.x, point.y - radius),
                    ScreenPoint::new(point.x + radius, point.y),
                    ScreenPoint::new(point.x, point.y + radius),
                    ScreenPoint::new(point.x - radius, point.y),
                ],
                fill: color,
                stroke: None,
            }),
            MarkerSpec::Triangle => scene.prims.push(Prim::Polygon {
                points: vec![
                    ScreenPoint::new(point.x, point.y - radius),
                    ScreenPoint::new(point.x + radius, point.y + radius),
                    ScreenPoint::new(point.x - radius, point.y + radius),
                ],
                fill: color,
                stroke: None,
            }),
            MarkerSpec::Cross => {
                scene.prims.push(Prim::Line {
                    points: vec![
                        ScreenPoint::new(point.x - radius, point.y - radius),
                        ScreenPoint::new(point.x + radius, point.y + radius),
                    ],
                    width: 1.5,
                    color,
                });
                scene.prims.push(Prim::Line {
                    points: vec![
                        ScreenPoint::new(point.x + radius, point.y - radius),
                        ScreenPoint::new(point.x - radius, point.y + radius),
                    ],
                    width: 1.5,
                    color,
                });
            }
            MarkerSpec::Plus => {
                scene
                    .prims
                    .push(Prim::hline(point.x - radius, point.x + radius, point.y, 1.5, color));
                scene
                    .prims
                    .push(Prim::vline(point.x, point.y - radius, point.y + radius, 1.5, color));
            }
            _ => {}
        }
    }
}

fn legend(scene: &mut Scene, spec: &PlotSpec, theme: &PlotTheme, plot: ScreenRect, font: &ab_glyph::FontRef<'_>) {
    let entries: Vec<&SeriesSpec> = spec.series.iter().filter(|series| series.legend).collect();
    if entries.is_empty() {
        return;
    }
    let label_width = entries
        .iter()
        .map(|series| text::width(font, &series.name, 11.0))
        .fold(0.0_f32, f32::max);
    let row = 16.0;
    let width = 30.0 + label_width;
    let height = row * entries.len() as f32 + 8.0;
    let rect = ScreenRect::from_min_size(ScreenPoint::new(plot.left() + 8.0, plot.top() + 8.0), width, height);
    scene.prims.push(Prim::Rect {
        rect,
        fill: theme.plot_background,
        stroke: Some((1.0, theme.axis)),
    });
    for (row_index, series) in entries.iter().enumerate() {
        let y = rect.top() + 4.0 + row_index as f32 * row;
        let color = color_for(
            series,
            theme,
            spec.series.iter().position(|item| item == *series).unwrap_or(0),
        );
        scene
            .prims
            .push(Prim::hline(rect.left() + 5.0, rect.left() + 20.0, y + 6.0, 2.0, color));
        scene.prims.push(Prim::Text {
            pos: ScreenPoint::new(rect.left() + 25.0, y),
            text: to_unicode_math(&series.name),
            size: 11.0,
            color: theme.text,
            anchor: Anchor::Left,
        });
    }
}
