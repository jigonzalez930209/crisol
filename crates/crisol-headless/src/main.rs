//! `crisol-report`: render the first plot in a HostSpec to a file.

use std::error::Error;
use std::fs;
use std::path::PathBuf;

use crisol_headless::render_host_spec;
use crisol_plot_render::Format;

fn main() -> Result<(), Box<dyn Error>> {
    let mut arguments = std::env::args().skip(1);
    let mut input = None;
    let mut output = PathBuf::from("report.svg");
    let mut format = Format::Svg;
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--out" => output = PathBuf::from(arguments.next().ok_or("--out needs a path")?),
            "--png" => format = Format::Png,
            "--pdf" => format = Format::Pdf,
            "--svg" => format = Format::Svg,
            other if other.starts_with('-') => return Err(format!("unknown option `{other}`").into()),
            other => input = Some(PathBuf::from(other)),
        }
    }
    let input = input.ok_or("usage: crisol-report <spec.json> [--out report.svg] [--png|--pdf]")?;
    let json = fs::read_to_string(&input)?;
    let report = render_host_spec(&json, format)?;
    fs::write(&output, &report.bytes)?;
    println!(
        "crisol-headless {}: {} ({} widgets, {} plots) -> {} ({} bytes)",
        env!("CARGO_PKG_VERSION"),
        report.title,
        report.widgets,
        report.plots,
        output.display(),
        report.bytes.len()
    );
    Ok(())
}
