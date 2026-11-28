//! `cargo xtask headless`: the per-crate, GPU-free test set for CI.
//!
//! These crates never link egui, eframe, or a paint stack through their default
//! features, so the job needs no X server, Vulkan, or browser. The second headless
//! application (`crisol-headless`) is part of the set and is also run end to end.

use std::error::Error;

use crate::util;

/// Packages whose default build is headless.
pub const PACKAGES: [&str; 8] = [
    "crisol-core",
    "crisol-plot-core",
    "crisol-plot-render",
    "crisol-host",
    "crisol-agent",
    "crisol-remote",
    "crisol-extensions",
    "crisol-headless",
];

pub fn run() -> Result<(), Box<dyn Error>> {
    guard()?;
    let mut arguments = vec!["test"];
    for package in PACKAGES {
        arguments.extend(["-p", package]);
    }
    util::run("cargo", &arguments, &[])?;
    app()?;
    println!("headless: PASS ({} packages, no GPU or window)", PACKAGES.len());
    Ok(())
}

/// Run the second independent headless application on its fixture.
pub fn app() -> Result<(), Box<dyn Error>> {
    let root = util::root();
    let fixture = root.join("crates/crisol-headless/fixtures/report.json");
    let output = root.join("target/headless-report.svg");
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)?;
    }
    util::run(
        "cargo",
        &[
            "run",
            "-q",
            "-p",
            "crisol-headless",
            "--",
            &fixture.to_string_lossy(),
            "--out",
            &output.to_string_lossy(),
        ],
        &[],
    )?;
    let bytes = std::fs::metadata(&output)?.len();
    if bytes == 0 {
        return Err("headless: the report is empty".into());
    }
    println!("headless: crisol-headless wrote {bytes} bytes");
    Ok(())
}

/// No default build in the set may link the UI stack.
pub fn guard() -> Result<(), Box<dyn Error>> {
    let mut failures = Vec::new();
    for package in PACKAGES {
        let tree = util::capture("cargo", &["tree", "-p", package, "-e", "normal"]).ok_or("cargo tree failed")?;
        for line in tree.lines() {
            let name = line
                .trim_start_matches(|character: char| {
                    character.is_whitespace() || matches!(character, '├' | '└' | '─' | '│')
                })
                .split_whitespace()
                .next()
                .unwrap_or_default();
            if matches!(
                name,
                "egui" | "eframe" | "epaint" | "emath" | "ecolor" | "winit" | "wgpu" | "glow"
            ) {
                failures.push(format!("{package} pulls {name}"));
            }
        }
    }
    if failures.is_empty() {
        println!("headless: PASS (no egui, eframe, winit, wgpu, or glow in the default graph)");
        Ok(())
    } else {
        for failure in &failures {
            eprintln!("headless: {failure}");
        }
        Err(format!("headless: {} UI dependency edge(s)", failures.len()).into())
    }
}
