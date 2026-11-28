//! Helpers for the core-check target matrix.

use std::error::Error;
use std::path::{Path, PathBuf};

use crate::util;

pub fn wasmtime_path() -> Option<PathBuf> {
    if util::have("wasmtime", &["--version"]) {
        return Some("wasmtime".into());
    }
    let home = std::env::var_os("HOME")?;
    let path = PathBuf::from(home).join(".wasmtime/bin/wasmtime");
    path.is_file().then_some(path)
}

pub fn core_version() -> String {
    std::fs::read_to_string(util::root().join("crates/crisol-core/Cargo.toml"))
        .ok()
        .and_then(|text| {
            text.lines()
                .find_map(|line| line.trim().strip_prefix("version = \""))
                .and_then(|value| value.strip_suffix('"'))
                .map(str::to_owned)
        })
        .unwrap_or_default()
}

pub fn branch_percent(text: &str) -> Option<f64> {
    let line = text.lines().find(|line| line.trim_start().starts_with("TOTAL"))?;
    line.split_whitespace()
        .filter_map(|token| token.strip_suffix('%').and_then(|value| value.parse::<f64>().ok()))
        .next_back()
}

pub fn package_contents(root: &Path) -> Result<(), Box<dyn Error>> {
    let list = util::capture("cargo", &["package", "--list", "-p", "crisol-core", "--allow-dirty"])
        .ok_or("cargo package --list failed")?;
    let mut failures = Vec::new();
    for line in list.lines() {
        let path = line.trim();
        if path.starts_with("target/") || path.starts_with("docs-site/") || path.ends_with(".png") {
            failures.push(path.to_owned());
        }
    }
    let _ = root;
    if failures.is_empty() {
        println!("core-check: package contents clean ({} files)", list.lines().count());
        Ok(())
    } else {
        Err(format!("core-check: unexpected packaged files {failures:?}").into())
    }
}
