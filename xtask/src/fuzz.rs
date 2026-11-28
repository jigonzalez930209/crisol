// spec: ROB-01
//! `cargo xtask fuzz --time N`: run every parser target.

use std::error::Error;

use crate::util;

const TARGETS: [&str; 7] = ["csv", "workbook", "query", "persist", "keybindings", "spec", "plot"];

pub fn run(seconds: u64) -> Result<(), Box<dyn Error>> {
    if !util::have("cargo", &["fuzz", "--version"]) {
        return Err("cargo-fuzz is missing; run `cargo install cargo-fuzz --locked`".into());
    }
    let root = util::root();
    for target in TARGETS {
        println!("fuzz: {target} for {seconds}s");
        util::run_in(
            &root.join("fuzz"),
            "cargo",
            &[
                "+nightly",
                "fuzz",
                "run",
                target,
                "--",
                &format!("-max_total_time={seconds}"),
            ],
            &[],
        )?;
    }
    println!("fuzz: PASS ({} targets)", TARGETS.len());
    Ok(())
}
