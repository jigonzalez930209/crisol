//! Headless renderer integration tests.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use crisol_plot_core::axis::Scale;
use crisol_plot_core::spec::{MarkerSpec, PlotSpec, SeriesSpec};
use crisol_plot_render::{RenderError, render_pdf, render_png, render_svg};

fn wave() -> Vec<[f64; 2]> {
    (0..200)
        .map(|index| {
            let x = f64::from(index) * 0.05;
            [x, (x * 1.7).sin() * 2.0 + x * 0.2]
        })
        .collect()
}

#[test]
fn a_line_chart_renders_a_png() {
    let spec = PlotSpec::new(400, 260)
        .title("Signal")
        .x_label("time")
        .y_label("voltage")
        .series(SeriesSpec::line("v", wave()));
    let bytes = render_png(&spec).expect("png");
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    let mut reader = decoder.read_info().expect("header");
    let mut buffer = vec![0; reader.output_buffer_size().expect("buffer")];
    let info = reader.next_frame(&mut buffer).expect("frame");
    assert_eq!((info.width, info.height), (400, 260));
}

#[test]
fn the_svg_contains_the_title_axes_and_path() {
    let spec = PlotSpec::new(320, 200)
        .title("Signal")
        .series(SeriesSpec::line("v", wave()));
    let svg = render_svg(&spec).expect("svg");
    assert!(svg.starts_with("<svg "));
    assert!(svg.contains("Signal"));
    assert!(svg.contains("<polyline"));
    assert!(svg.contains("</svg>"));
}

#[test]
fn every_series_kind_renders() {
    let points = vec![[0.0, 1.0], [1.0, 3.0], [2.0, 2.0]];
    let spec = PlotSpec::new(500, 300)
        .series(SeriesSpec::line("line", points.clone()).marker(MarkerSpec::Diamond))
        .series(SeriesSpec::scatter("dots", points.clone()).marker(MarkerSpec::Circle))
        .series(SeriesSpec::area("area", points.clone()))
        .series(SeriesSpec::step("step", points.clone()))
        .series(SeriesSpec::bars("bars", points));
    assert!(!render_png(&spec).expect("png").is_empty());
    let svg = render_svg(&spec).expect("svg");
    assert!(svg.contains("<polygon"));
    assert!(svg.contains("<circle"));
}

#[test]
fn log_axes_and_an_empty_legend_do_not_fail() {
    let points: Vec<[f64; 2]> = (1..50)
        .map(|index| {
            let x = f64::from(index);
            [x, 1000.0 / x]
        })
        .collect();
    let mut spec = PlotSpec::new(480, 320)
        .scale(Scale::Log10, Scale::Log10)
        .series(SeriesSpec::line("decay", points));
    spec.legend = false;
    assert!(!render_png(&spec).expect("png").is_empty());
    assert!(render_svg(&spec).expect("svg").contains("<polyline"));
}

#[test]
fn invalid_specs_are_rejected_before_rendering() {
    let mut spec = PlotSpec::new(100, 100);
    spec.series.push(SeriesSpec::default());
    assert!(matches!(render_png(&spec), Err(RenderError::Spec(_))));
    spec.series.clear();
    spec.width = 0;
    assert!(matches!(render_svg(&spec), Err(RenderError::Spec(_))));
}

#[test]
fn different_data_produces_different_pixels() {
    let a = PlotSpec::new(300, 200).series(SeriesSpec::line("a", vec![[0.0, 0.0], [1.0, 1.0]]));
    let b = PlotSpec::new(300, 200).series(SeriesSpec::line("a", vec![[0.0, 1.0], [1.0, 0.0]]));
    assert_ne!(render_png(&a).expect("a"), render_png(&b).expect("b"));
}

#[test]
fn a_pdf_embeds_the_font_and_draws_text() {
    let spec = PlotSpec::new(400, 260)
        .title("Signal")
        .series(SeriesSpec::line("v", wave()));
    let pdf = render_pdf(&spec).expect("pdf");
    let text = String::from_utf8_lossy(&pdf);
    assert!(text.starts_with("%PDF-1.4"));
    assert!(text.contains("/FontFile2"));
    assert!(text.contains("/Type0"));
    assert!(text.ends_with("%%EOF\n"));
}
