//! `cargo xtask core-check`: the core dependency guard, feature matrix, and targets.
//!
//! Covers CORE-DEP-01/02/03/06, CORE-API-01/04/07, PLAT-01, and the package contents.

use std::error::Error;
use std::fs;
use std::path::Path;

use crate::util;

const FEATURES: [&str; 17] = [
    "serde",
    "storage",
    "state",
    "data",
    "csv",
    "workbook",
    "arrow",
    "parquet",
    "sqlite",
    "ring",
    "channel",
    "conformance",
    "spec",
    "protocol",
    "extensions",
    "agent",
    "schema",
];

/// Dependencies that may appear directly with the default features (CORE-DEP-02).
const DEFAULT_ALLOWED: [&str; 4] = ["crisol-core", "serde", "serde_json", "thiserror"];

/// Crates and type families the core must never depend on (CORE-DEP-01, CORE-API-01).
const BANNED: [&str; 8] = ["egui", "eframe", "epaint", "emath", "ecolor", "winit", "wgpu", "glow"];

// spec: CORE-DEP-03, PLAT-01, PLAT-05
pub fn run(allow_missing: bool) -> Result<(), Box<dyn Error>> {
    let root = util::root();
    let mut skipped = Vec::new();

    // spec: CORE-DEP-06
    util::run("cargo", &["fmt", "--all", "--check"], &[])?;
    crate::api_lint::run()?;
    util::run(
        "cargo",
        &[
            "clippy",
            "-p",
            "crisol-core",
            "--all-targets",
            "--all-features",
            "--",
            "-D",
            "warnings",
        ],
        &[],
    )?;
    util::run("cargo", &["test", "-p", "crisol-core", "--all-features"], &[])?;
    util::run("cargo", &["check", "-p", "crisol-core", "--no-default-features"], &[])?;
    util::run("cargo", &["check", "-p", "crisol-core", "--all-features"], &[])?;
    // PLAT-02: without native threads the core still builds and never reaches file I/O.
    util::run(
        "cargo",
        &[
            "check",
            "-p",
            "crisol-core",
            "--no-default-features",
            "--features",
            "serde,data,storage",
        ],
        &[],
    )?;
    threads_guard(&root)?;

    // CORE-DEP-03: each heavy feature alone, plus none and all.
    for feature in FEATURES {
        util::run(
            "cargo",
            &[
                "check",
                "-p",
                "crisol-core",
                "--no-default-features",
                "--features",
                feature,
            ],
            &[],
        )?;
    }

    dependency_guard(&root, "--all-features")?;
    for feature in FEATURES {
        dependency_guard(&root, feature)?;
    }
    default_dependencies()?;
    api_guard(&root)?;

    util::run(
        "cargo",
        &["test", "-p", "crisol-core", "--doc"],
        &[("RUSTDOCFLAGS", "-D warnings")],
    )?;
    util::run(
        "cargo",
        &["doc", "-p", "crisol-core", "--no-deps"],
        &[("RUSTDOCFLAGS", "-D warnings")],
    )?;

    if target_installed("wasm32-wasip2") {
        util::run(
            "cargo",
            &["test", "-p", "crisol-core", "--target", "wasm32-wasip2", "--no-run"],
            &[],
        )?;
        if util::have("wasmtime", &["--version"]) {
            util::run(
                "cargo",
                &["test", "-p", "crisol-core", "--target", "wasm32-wasip2"],
                &[],
            )?;
        }
    } else {
        missing(
            "wasm32-wasip2",
            "rustup target add wasm32-wasip2",
            allow_missing,
            &mut skipped,
        )?;
    }

    if target_installed("wasm32-unknown-unknown") {
        // PLAT-01: every feature that admits wasm (everything except sqlite).
        util::run(
            "cargo",
            &[
                "check",
                "-p",
                "crisol-core",
                "--target",
                "wasm32-unknown-unknown",
                "--no-default-features",
                "--features",
                "serde,storage,state,data,csv,workbook,arrow,parquet,ring,channel,conformance,spec,protocol,extensions,agent,schema",
            ],
            &[],
        )?;
    } else {
        missing(
            "wasm check",
            "rustup target add wasm32-unknown-unknown",
            allow_missing,
            &mut skipped,
        )?;
    }

    if toolchain_installed("1.95") {
        util::run(
            "cargo",
            &["+1.95", "check", "-p", "crisol-core", "--all-features", "--locked"],
            &[],
        )?;
    } else {
        missing(
            "MSRV 1.95",
            "rustup toolchain install 1.95",
            allow_missing,
            &mut skipped,
        )?;
    }

    if util::have("cargo", &["deny", "--version"]) {
        // spec: CORE-DEP-04
        util::run("cargo", &["deny", "check"], &[])?;
    } else {
        missing("cargo deny", "cargo install cargo-deny", allow_missing, &mut skipped)?;
    }

    package_contents(&root)?;

    // The exhaustive color sweep is release-only; it is part of PIX-COL-01.
    util::run(
        "cargo",
        &["test", "--release", "--test", "rgba_bijection", "--", "--ignored"],
        &[],
    )?;

    // CORE-API-06: from 1.0 the semver check blocks. The local baseline is the first
    // core commit; once 0.1.3 is published, use --baseline-version 0.1.3 instead.
    if core_version().starts_with("1.") {
        if util::have("cargo", &["semver-checks", "--version"]) {
            util::run(
                "cargo",
                &[
                    "semver-checks",
                    "check-release",
                    "-p",
                    "crisol-core",
                    "--baseline-rev",
                    "a9660ce",
                    "--release-type",
                    "major",
                ],
                &[],
            )?;
        } else {
            missing(
                "semver-checks",
                "cargo install cargo-semver-checks --locked",
                allow_missing,
                &mut skipped,
            )?;
        }
    }

    if util::have("cargo", &["llvm-cov", "--version"]) {
        // spec: ROB-05
        util::run(
            "cargo",
            &["llvm-cov", "-p", "crisol-core", "--fail-under-lines", "85"],
            &[],
        )?;
    } else {
        missing("coverage", "cargo install cargo-llvm-cov", allow_missing, &mut skipped)?;
    }
    // Branch coverage needs the nightly instrumented run; parse its summary because
    // cargo-llvm-cov has no --fail-under-branches flag.
    if util::have("cargo", &["+nightly", "llvm-cov", "--version"]) {
        let output = util::capture(
            "cargo",
            &[
                "+nightly",
                "llvm-cov",
                "-p",
                "crisol-core",
                "--branch",
                "--summary-only",
            ],
        );
        match output.and_then(|text| branch_percent(&text)) {
            Some(percent) if percent >= 75.0 => println!("core-check: branch coverage {percent:.2}%"),
            Some(percent) => return Err(format!("core-check: branch coverage {percent:.2}% < 75%").into()),
            None => return Err("core-check: could not parse branch coverage".into()),
        }
    } else {
        missing(
            "branch coverage",
            "rustup +nightly component add llvm-tools-preview",
            allow_missing,
            &mut skipped,
        )?;
    }

    if util::have("cargo", &["+nightly", "miri", "--version"]) {
        // spec: ROB-06
        util::run(
            "cargo",
            &[
                "+nightly",
                "miri",
                "test",
                "-p",
                "crisol-core",
                "--no-default-features",
                "--features",
                "serde,data",
            ],
            &[],
        )?;
    } else {
        missing(
            "miri",
            "rustup +nightly component add miri",
            allow_missing,
            &mut skipped,
        )?;
    }

    // spec: CORE-API-06
    util::run(
        "cargo",
        &["publish", "--dry-run", "-p", "crisol-core", "--allow-dirty"],
        &[],
    )?;

    if skipped.is_empty() {
        println!("core-check: PASS");
        Ok(())
    } else if allow_missing {
        println!("core-check: PASS with skipped steps (--allow-missing):");
        for step in &skipped {
            println!("  - {step}");
        }
        Ok(())
    } else {
        for step in &skipped {
            eprintln!("core-check: missing {step}");
        }
        Err(format!("core-check: {} step(s) could not run", skipped.len()).into())
    }
}

fn core_version() -> String {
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

fn branch_percent(text: &str) -> Option<f64> {
    let line = text.lines().find(|line| line.trim_start().starts_with("TOTAL"))?;
    line.split_whitespace()
        .filter_map(|token| token.strip_suffix('%').and_then(|value| value.parse::<f64>().ok()))
        .next_back()
}

fn missing(step: &str, install: &str, allow_missing: bool, skipped: &mut Vec<String>) -> Result<(), Box<dyn Error>> {
    if allow_missing {
        util::skip(step, install, skipped);
        Ok(())
    } else {
        Err(format!("core-check: {step} needs {install} (or pass --allow-missing)").into())
    }
}

fn target_installed(target: &str) -> bool {
    util::capture("rustup", &["target", "list", "--installed"])
        .is_some_and(|text| text.lines().any(|line| line.trim() == target))
}

fn toolchain_installed(toolchain: &str) -> bool {
    util::capture("rustup", &["toolchain", "list"])
        .is_some_and(|text| text.lines().any(|line| line.starts_with(toolchain)))
}

/// CORE-DEP-01: `cargo tree` never names egui or its ecosystem.
// spec: CORE-DEP-01, CORE-DEP-03
fn dependency_guard(root: &Path, feature: &str) -> Result<(), Box<dyn Error>> {
    let arguments: Vec<&str> = if feature == "--all-features" {
        vec!["tree", "-p", "crisol-core", "--all-features", "-e", "normal,build,dev"]
    } else {
        vec![
            "tree",
            "-p",
            "crisol-core",
            "--no-default-features",
            "--features",
            feature,
            "-e",
            "normal,build,dev",
        ]
    };
    let tree = util::capture("cargo", &arguments).ok_or("cargo tree failed")?;
    let lower = tree.to_ascii_lowercase();
    let mut found = Vec::new();
    for banned in BANNED {
        if lower.lines().any(|line| {
            let name = line.split_whitespace().nth(2).unwrap_or_default();
            name.trim_end_matches(|character: char| !character.is_ascii_alphanumeric() && character != '_') == banned
        }) {
            found.push(banned);
        }
    }
    // The grep in the specification is broader than a package-name match: a re-export
    // may keep the string in a feature name. Reject any line that mentions one.
    for banned in BANNED {
        if lower.contains(banned) && !found.contains(&banned) {
            found.push(banned);
        }
    }
    if found.is_empty() {
        let _ = root;
        Ok(())
    } else {
        Err(format!("core-check: {feature} pulls in {found:?}").into())
    }
}

/// CORE-DEP-02: with default features, only serde, serde_json, and thiserror.
// spec: CORE-DEP-02
fn default_dependencies() -> Result<(), Box<dyn Error>> {
    let tree = util::capture("cargo", &["tree", "-p", "crisol-core", "--depth", "1", "-e", "normal"])
        .ok_or("cargo tree failed")?;
    let mut offenders = Vec::new();
    for line in tree.lines().skip(1) {
        let name = line
            .trim_start_matches(|character: char| {
                character.is_whitespace() || matches!(character, '├' | '└' | '─' | '│')
            })
            .split_whitespace()
            .next()
            .unwrap_or_default();
        if !name.is_empty() && !DEFAULT_ALLOWED.contains(&name) {
            offenders.push(name.to_owned());
        }
    }
    if offenders.is_empty() {
        Ok(())
    } else {
        Err(format!("core-check: default dependencies include {offenders:?}; allow only {DEFAULT_ALLOWED:?}").into())
    }
}

// spec: PLAT-02
/// File timestamps, file I/O, and OS threads are native-only.
fn threads_guard(root: &Path) -> Result<(), Box<dyn Error>> {
    let mut failures = Vec::new();
    for file in util::files_with_extension(&root.join("crates/crisol-core/src"), "rs")? {
        let text = fs::read_to_string(&file)?;
        let relative = util::relative(root, &file);
        if relative.ends_with("/tests.rs") || relative.contains("/tests/") {
            continue;
        }
        for (index, line) in text.lines().enumerate() {
            let forbidden = ["std::fs", "std::time::Instant", "std::thread"];
            if !forbidden.iter().any(|needle| line.contains(needle)) {
                continue;
            }
            let window_start = index.saturating_sub(100);
            let window = text
                .lines()
                .skip(window_start)
                .take(index - window_start + 1)
                .collect::<Vec<_>>();
            if !window.iter().any(|line| {
                line.contains("#[cfg(feature = \"threads\")]")
                    || line.contains("#[cfg(all(feature = \"threads\"")
                    || line.contains("#[cfg(all(test, feature = \"threads\")")
            }) {
                failures.push(format!(
                    "{relative}:{}: native I/O outside the `threads` feature",
                    index + 1
                ));
            }
        }
    }
    if failures.is_empty() {
        Ok(())
    } else {
        for failure in &failures {
            eprintln!("core-check: {failure}");
        }
        Err(format!("core-check: {} PLAT-02 violation(s)", failures.len()).into())
    }
}

/// CORE-API-01/04: no egui type names in the public surface, and no panic macros in
/// production source.
// spec: CORE-API-01, CORE-API-04
fn api_guard(root: &Path) -> Result<(), Box<dyn Error>> {
    let mut failures = Vec::new();
    for file in util::files_with_extension(&root.join("crates/crisol-core/src"), "rs")? {
        let text = fs::read_to_string(&file)?;
        let relative = util::relative(root, &file);
        if relative.ends_with("/tests.rs") || relative.contains("/tests/") {
            continue;
        }
        for (index, line) in text.lines().enumerate() {
            let number = index + 1;
            let trimmed = line.trim_start();
            if trimmed.starts_with("pub ") || trimmed.starts_with("pub(") {
                for banned in BANNED {
                    if line.contains(banned) {
                        failures.push(format!("{relative}:{number}: public API names `{banned}`"));
                    }
                }
            }
            if trimmed.starts_with("panic!(")
                || trimmed.starts_with("todo!(")
                || trimmed.starts_with("unimplemented!(")
                || trimmed.starts_with("unreachable!(")
            {
                failures.push(format!("{relative}:{number}: panic macro in production"));
            }
        }
    }
    if failures.is_empty() {
        Ok(())
    } else {
        for failure in &failures {
            eprintln!("core-check: {failure}");
        }
        Err(format!("core-check: {} API violation(s)", failures.len()).into())
    }
}

/// The published package must not carry `target/`, docs, or test data.
fn package_contents(root: &Path) -> Result<(), Box<dyn Error>> {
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
