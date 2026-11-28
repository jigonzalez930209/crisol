//! The second headless application renders a plot from a HostSpec.

use crisol_headless::{ReportError, render_host_spec};
use crisol_plot_render::Format;

fn fixture() -> &'static str {
    include_str!("../fixtures/report.json")
}

#[test]
fn a_host_spec_renders_its_plot_to_svg_and_png() {
    let svg = render_host_spec(fixture(), Format::Svg).expect("svg");
    assert_eq!(svg.title, "Headless report");
    assert_eq!(svg.plots, 1);
    assert!(svg.widgets >= 2);
    assert!(String::from_utf8_lossy(&svg.bytes).contains("<svg"));

    let png = render_host_spec(fixture(), Format::Png).expect("png");
    assert!(png.bytes.starts_with(b"\x89PNG"));
}

#[test]
fn a_spec_without_a_plot_is_rejected() {
    let error = render_host_spec(r#"{"version":1}"#, Format::Svg).expect_err("no plot");
    assert!(matches!(error, ReportError::NoPlot));
}
