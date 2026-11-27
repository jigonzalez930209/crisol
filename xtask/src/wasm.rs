//! `cargo xtask wasm`: build the web package (PLAT-03).
//!
//! One command installs the target if needed, checks the tool versions, builds with
//! `wasm-pack`, and leaves `crates/crisol-wasm/pkg` plus the `.tgz` behind.

use std::error::Error;
use std::path::Path;

use crate::util;

// spec: PLAT-03, PLAT-06
pub fn run(size_report: bool) -> Result<(), Box<dyn Error>> {
    let root = util::root();
    if !util::capture("rustup", &["target", "list", "--installed"])
        .is_some_and(|text| text.lines().any(|line| line.trim() == "wasm32-unknown-unknown"))
    {
        util::run("rustup", &["target", "add", "wasm32-unknown-unknown"], &[])?;
    }
    if !util::have("wasm-pack", &["--version"]) {
        return Err("wasm-pack is missing; run `cargo xtask doctor`".into());
    }
    util::run_in(
        &root.join("crates/crisol-wasm"),
        "wasm-pack",
        &["build", "--target", "web", "--release", "--out-name", "crisol_wasm"],
        &[],
    )?;
    util::run_in(&root.join("crates/crisol-wasm"), "wasm-pack", &["pack"], &[])?;
    report_size(&root, size_report)?;
    Ok(())
}

/// Print the UI package size and the core-only size, and enforce both budgets.
fn report_size(root: &Path, check_core: bool) -> Result<(), Box<dyn Error>> {
    let wasm = root.join("crates/crisol-wasm/pkg/crisol_wasm_bg.wasm");
    let bytes = std::fs::metadata(&wasm).map(|metadata| metadata.len()).unwrap_or(0);
    println!("wasm: {} is {bytes} bytes", wasm.display());
    let baseline = root.join("target/baseline/wasm-size.txt");
    if let Ok(text) = std::fs::read_to_string(baseline)
        && let Ok(previous) = text.trim().parse::<u64>()
        && previous > 0
    {
        let limit = previous + previous / 50;
        if bytes > limit {
            return Err(format!("wasm: {bytes} bytes exceeds the 2 % budget ({limit}) from {previous}").into());
        }
    }
    if check_core {
        util::run(
            "cargo",
            &[
                "build",
                "-p",
                "crisol-core",
                "--example",
                "size",
                "--target",
                "wasm32-unknown-unknown",
                "--release",
            ],
            &[],
        )?;
        let core = root.join("target/wasm32-unknown-unknown/release/examples/size.wasm");
        let core_bytes = std::fs::metadata(&core).map(|metadata| metadata.len()).unwrap_or(0);
        println!("wasm: core-only {} is {core_bytes} bytes", core.display());
        if core_bytes > 400 * 1024 {
            return Err(format!("wasm: the core alone is {core_bytes} bytes, over the 400 KB budget").into());
        }
    }
    Ok(())
}
