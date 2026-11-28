//! `cargo xtask baseline [--compare]`: freeze and compare the 0.1.3 quality baseline.

use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::Path;
use std::process::Command;

use crate::util;

const DIRECTORY: &str = "target/baseline";

#[derive(Debug, Default)]
struct Baseline {
    version: String,
    commit: String,
    tests: BTreeMap<String, String>,
    snapshots: BTreeMap<String, String>,
    wasm_bytes: u64,
    benchmarks: String,
}

pub fn run(compare: bool, skip_benches: bool, record_wasm: bool, record_snapshots: bool) -> Result<(), Box<dyn Error>> {
    if record_snapshots {
        return record_snapshot_hashes();
    }
    if record_wasm {
        return record_wasm_size();
    }
    if compare {
        compare_with_saved()
    } else {
        capture(skip_benches)
    }
}

// spec: BASE-01
fn record_snapshot_hashes() -> Result<(), Box<dyn Error>> {
    let root = util::root();
    let directory = root.join(DIRECTORY);
    let mut baseline = read_json(&directory)?;
    baseline.snapshots.clear();
    for directory in ["tests/snapshots", "crates/crisol-plot/tests/snapshots"] {
        for file in util::files_with_extension(&root.join(directory), "png")? {
            baseline
                .snapshots
                .insert(util::relative(&root, &file), util::sha256_file(&file)?);
        }
    }
    write_json(&directory, &baseline)?;
    println!("baseline: recorded {} snapshot hashes", baseline.snapshots.len());
    Ok(())
}

fn record_wasm_size() -> Result<(), Box<dyn Error>> {
    let root = util::root();
    let directory = root.join(DIRECTORY);
    let mut baseline = read_json(&directory)?;
    baseline.wasm_bytes = wasm_size(&root);
    fs::write(directory.join("wasm-size.txt"), format!("{}\n", baseline.wasm_bytes))?;
    write_json(&directory, &baseline)?;
    println!("baseline: recorded wasm {} bytes", baseline.wasm_bytes);
    Ok(())
}

fn capture(skip_benches: bool) -> Result<(), Box<dyn Error>> {
    let root = util::root();
    let directory = root.join(DIRECTORY);
    fs::create_dir_all(&directory)?;

    println!("baseline: recording the test matrix (this runs the whole workspace suite)");
    let output = Command::new("cargo")
        .args(["test", "--workspace", "--no-fail-fast"])
        .output()?;
    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    fs::write(directory.join("tests.log"), &text)?;
    if !output.status.success() {
        return Err("baseline: the workspace suite failed; fix it before freezing the baseline".into());
    }
    let tests = parse_tests(&text);
    println!("baseline: {} test results", tests.len());

    let mut snapshots = BTreeMap::new();
    for directory in ["tests/snapshots", "crates/crisol-plot/tests/snapshots"] {
        for file in util::files_with_extension(&root.join(directory), "png")? {
            snapshots.insert(util::relative(&root, &file), util::sha256_file(&file)?);
        }
    }
    println!("baseline: {} snapshot hashes", snapshots.len());

    let tree = util::capture("cargo", &["tree", "--workspace", "-e", "normal"]).unwrap_or_default();
    fs::write(directory.join("cargo-tree.txt"), &tree)?;

    let wasm_bytes = wasm_size(&root);
    fs::write(directory.join("wasm-size.txt"), format!("{wasm_bytes}\n"))?;

    let benchmarks = if skip_benches {
        "skipped by --skip-benches\n".to_owned()
    } else {
        // spec: ROB-03
        println!("baseline: running the benchmarks (criterion --quick)");
        let output = Command::new("cargo")
            .args(["bench", "--workspace", "--", "--quick"])
            .output()?;
        let text = format!(
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        text
    };
    fs::write(directory.join("benchmarks.log"), &benchmarks)?;

    let baseline = Baseline {
        version: package_version(&root)?,
        commit: util::capture("git", &["rev-parse", "HEAD"])
            .map(|text| text.trim().to_owned())
            .unwrap_or_default(),
        tests,
        snapshots,
        wasm_bytes,
        benchmarks: benchmarks.lines().take(200).collect::<Vec<_>>().join("\n"),
    };
    write_json(&directory, &baseline)?;
    println!("baseline: saved under {}", directory.display());
    Ok(())
}

// spec: BASE-02, ROB-03
fn compare_with_saved() -> Result<(), Box<dyn Error>> {
    let root = util::root();
    let directory = root.join(DIRECTORY);
    let saved = read_json(&directory)?;

    println!("baseline: running the workspace suite for comparison");
    let output = Command::new("cargo")
        .args(["test", "--workspace", "--no-fail-fast"])
        .output()?;
    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    fs::write(directory.join("tests-compare.log"), &text)?;
    if !output.status.success() {
        return Err("baseline: the workspace suite failed during comparison".into());
    }
    let current = parse_tests(&text);

    let mut failures = Vec::new();
    let mut warnings = Vec::new();
    let current = normalize(current);
    for (name, status) in normalize(saved.tests.clone()).iter() {
        match current.get(name) {
            None => failures.push(format!("test disappeared: {name}")),
            Some(now) if now == status => {}
            Some(now) if now == "ok" => {}
            Some(now) if now == "ignored" => {
                if status == "ok" {
                    failures.push(format!("test passed to ignored: {name}"));
                }
            }
            Some(now) if now == "FAILED" => failures.push(format!("test failed: {name}")),
            Some(now) => failures.push(format!("test changed from {status} to {now}: {name}")),
        }
    }

    for (path, hash) in &saved.snapshots {
        let file = root.join(path);
        if !file.is_file() {
            failures.push(format!("snapshot disappeared: {path}"));
            continue;
        }
        let now = util::sha256_file(&file)?;
        if &now != hash {
            failures.push(format!("snapshot changed: {path}"));
        }
    }

    let wasm = wasm_size(&root);
    if saved.wasm_bytes > 0 {
        let limit = saved.wasm_bytes + saved.wasm_bytes / 50;
        if wasm > limit {
            failures.push(format!(
                "wasm grew from {} to {} bytes (limit {})",
                saved.wasm_bytes, wasm, limit
            ));
        }
    } else {
        warnings.push("the baseline has no wasm size; build the package to compare it".to_owned());
    }

    for warning in &warnings {
        println!("baseline: warning: {warning}");
    }
    if failures.is_empty() {
        println!(
            "baseline: PASS ({} tests, {} snapshots, wasm {} bytes)",
            saved.tests.len(),
            saved.snapshots.len(),
            wasm
        );
        Ok(())
    } else {
        for failure in &failures {
            eprintln!("baseline: {failure}");
        }
        Err(format!("baseline: {} regression(s)", failures.len()).into())
    }
}

/// Compare by scenario name, not by the binary or module that hosts it: moving a test
/// from the UI into the core is the point of the extraction. Doc-test line numbers are
/// stripped for the same reason.
fn normalize(tests: BTreeMap<String, String>) -> BTreeMap<String, String> {
    let mut normalized = BTreeMap::new();
    for (key, status) in tests {
        let name = key.rsplit('|').next().unwrap_or(&key);
        let name = name.split(" (line ").next().unwrap_or(name);
        let name = name.rsplit("::").next().unwrap_or(name).to_owned();
        normalized.insert(name, status);
    }
    normalized
}

fn parse_tests(text: &str) -> BTreeMap<String, String> {
    let mut tests = BTreeMap::new();
    let mut binary = String::from("workspace");
    for line in text.lines() {
        if let Some(rest) = line.trim_start().strip_prefix("Running ") {
            binary = rest.split(" (target/").next().unwrap_or(rest).trim().to_owned();
            continue;
        }
        if line.starts_with("   Doc-tests ") {
            binary = "doc-tests".to_owned();
            continue;
        }
        let Some(rest) = line.strip_prefix("test ") else {
            continue;
        };
        let Some((name, status)) = rest.split_once(" ... ") else {
            continue;
        };
        let status = status.trim();
        if status.starts_with("ok") || status == "ok" {
            tests.insert(format!("{binary}|{name}"), "ok".to_owned());
        } else if status.starts_with("ignored") {
            tests.insert(format!("{binary}|{name}"), "ignored".to_owned());
        } else if status.starts_with("FAILED") {
            tests.insert(format!("{binary}|{name}"), "FAILED".to_owned());
        }
    }
    tests
}

fn wasm_size(root: &Path) -> u64 {
    [
        "crates/crisol-wasm/pkg/crisol_wasm_bg.wasm",
        "target/wasm32-unknown-unknown/release/crisol_wasm.wasm",
    ]
    .iter()
    .find_map(|path| fs::metadata(root.join(path)).ok().map(|metadata| metadata.len()))
    .unwrap_or(0)
}

fn package_version(root: &Path) -> Result<String, Box<dyn Error>> {
    let text = fs::read_to_string(root.join("Cargo.toml"))?;
    for line in text.lines() {
        if let Some(version) = line.trim().strip_prefix("version = \"")
            && let Some(version) = version.strip_suffix('"')
        {
            return Ok(version.to_owned());
        }
    }
    Err("the workspace manifest has no version".into())
}

fn write_json(directory: &Path, baseline: &Baseline) -> Result<(), Box<dyn Error>> {
    let value = serde_json::json!({
        "version": baseline.version,
        "commit": baseline.commit,
        "tests": baseline.tests,
        "snapshots": baseline.snapshots,
        "wasm_bytes": baseline.wasm_bytes,
        "benchmarks": baseline.benchmarks,
    });
    fs::write(directory.join("baseline.json"), serde_json::to_string_pretty(&value)?)?;
    Ok(())
}

fn read_json(directory: &Path) -> Result<Baseline, Box<dyn Error>> {
    let text = fs::read_to_string(directory.join("baseline.json"))?;
    let value: serde_json::Value = serde_json::from_str(&text)?;
    let mut tests = BTreeMap::new();
    if let Some(object) = value.get("tests").and_then(serde_json::Value::as_object) {
        for (name, status) in object {
            if let Some(status) = status.as_str() {
                tests.insert(name.clone(), status.to_owned());
            }
        }
    }
    let mut snapshots = BTreeMap::new();
    if let Some(object) = value.get("snapshots").and_then(serde_json::Value::as_object) {
        for (path, hash) in object {
            if let Some(hash) = hash.as_str() {
                snapshots.insert(path.clone(), hash.to_owned());
            }
        }
    }
    Ok(Baseline {
        version: value
            .get("version")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        commit: value
            .get("commit")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        tests,
        snapshots,
        wasm_bytes: value.get("wasm_bytes").and_then(serde_json::Value::as_u64).unwrap_or(0),
        benchmarks: value
            .get("benchmarks")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_owned(),
    })
}
