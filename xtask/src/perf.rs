//! `cargo xtask perf`: record benchmarks and wasm size, then regenerate the dashboard.
//!
//! The history is committed at `docs/perf-history.json`; the docs page is generated from
//! it between the `perf:start` and `perf:end` markers. A release runs
//! `cargo xtask perf --record --quick` after building the wasm bundle, so every tag gets
//! a row without a hand edit.

use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::Path;

use crate::util;

const HISTORY: &str = "docs/perf-history.json";
const PAGE: &str = "docs-site/reference/performance.md";
const START: &str = "<!-- perf:start -->";
const END: &str = "<!-- perf:end -->";

/// The benchmark suites the dashboard tracks.
const BENCHES: [(&str, &[&str]); 1] = [(
    "plot_decimation",
    &["-p", "crisol-plot-core", "--bench", "plot_decimation"],
)];

pub fn run(record: bool, quick: bool) -> Result<(), Box<dyn Error>> {
    if record {
        record_release(quick)?;
    }
    let history = read_history()?;
    write_page(&history)?;
    println!("perf: {} release row(s); {}", history.entries.len(), PAGE);
    Ok(())
}

fn record_release(quick: bool) -> Result<(), Box<dyn Error>> {
    let root = util::root();
    let mut benchmarks = BTreeMap::new();
    for (name, arguments) in BENCHES {
        let mut command = vec!["bench"];
        command.extend(arguments);
        command.push("--");
        if quick {
            command.push("--quick");
        }
        println!("perf: cargo {}", command.join(" "));
        let output = std::process::Command::new("cargo")
            .current_dir(&root)
            .args(&command)
            .output()?;
        let text = format!(
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        if !output.status.success() {
            return Err(format!("perf: `{}` failed", command.join(" ")).into());
        }
        for (bench, milliseconds) in parse_criterion(&text) {
            let key = if bench.starts_with(&format!("{name}/")) {
                bench
            } else {
                format!("{name}/{bench}")
            };
            benchmarks.insert(key, milliseconds);
        }
    }

    let date = util::capture("date", &["-u", "+%F"]).unwrap_or_else(|| "unknown".to_owned());
    let date = date.trim().to_owned();
    let version = package_version(&root)?;
    let wasm_bytes = wasm_bytes(&root);
    let mut history = read_history()?;
    history.entries.retain(|entry| entry.version != version);
    history.entries.push(Entry {
        version,
        date,
        wasm_bytes,
        benchmarks,
    });
    history.entries.sort_by(|left, right| left.version.cmp(&right.version));
    write_history(&history)?;
    println!(
        "perf: recorded wasm {wasm_bytes} bytes and {} benchmark(s)",
        history.entries.last().map_or(0, |entry| entry.benchmarks.len())
    );
    Ok(())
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
    Err("perf: the workspace manifest has no version".into())
}

fn wasm_bytes(root: &Path) -> u64 {
    [
        "docs-site/public/demo/pkg/crisol_web_bg.wasm",
        "web/pkg/crisol_web_bg.wasm",
        "crates/crisol-wasm/pkg/crisol_wasm_bg.wasm",
        "target/wasm32-unknown-unknown/release/crisol_wasm.wasm",
        "target/wasm32-unknown-unknown/release/examples/size.wasm",
    ]
    .iter()
    .find_map(|path| fs::metadata(root.join(path)).ok().map(|metadata| metadata.len()))
    .unwrap_or(0)
}

/// Parse criterion's `name` / `time: [low mid high unit]` pairs into milliseconds.
pub fn parse_criterion(text: &str) -> BTreeMap<String, f64> {
    let mut results = BTreeMap::new();
    let mut pending = None;
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("time:") {
            let Some(name) = pending.take() else { continue };
            let Some(values) = rest
                .split_once('[')
                .and_then(|(_, rest)| rest.split_once(']'))
                .map(|(values, _)| values)
            else {
                continue;
            };
            let parts: Vec<&str> = values.split_whitespace().collect();
            if parts.len() < 4 {
                continue;
            }
            let number = parts.get(2).and_then(|value| value.parse::<f64>().ok());
            let unit = parts.get(3).copied().unwrap_or_default();
            if let Some(number) = number {
                let milliseconds = match unit {
                    "ns" => number / 1_000_000.0,
                    "µs" | "us" => number / 1_000.0,
                    "ms" => number,
                    "s" => number * 1_000.0,
                    _ => continue,
                };
                results.insert(name, milliseconds);
            }
        } else if !trimmed.is_empty() && !trimmed.contains(' ') && !trimmed.starts_with("Benchmarking") {
            pending = Some(trimmed.to_owned());
        }
    }
    results
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
struct History {
    #[serde(default)]
    entries: Vec<Entry>,
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
struct Entry {
    version: String,
    date: String,
    #[serde(default)]
    wasm_bytes: u64,
    #[serde(default)]
    benchmarks: BTreeMap<String, f64>,
}

fn read_history() -> Result<History, Box<dyn Error>> {
    let path = util::root().join(HISTORY);
    if !path.is_file() {
        return Ok(History::default());
    }
    Ok(serde_json::from_str(&fs::read_to_string(path)?)?)
}

fn write_history(history: &History) -> Result<(), Box<dyn Error>> {
    let path = util::root().join(HISTORY);
    fs::write(path, serde_json::to_string_pretty(history)? + "\n")?;
    Ok(())
}

fn write_page(history: &History) -> Result<(), Box<dyn Error>> {
    let root = util::root();
    let path = root.join(PAGE);
    let current = fs::read_to_string(&path).unwrap_or_default();
    let table = render_table(history);
    let body = if let (Some(start), Some(end)) = (current.find(START), current.find(END)) {
        format!("{}\n{table}\n{}", &current[..start + START.len()], &current[end..])
    } else {
        format!(
            "# Performance dashboard\n\nWasm size and benchmarks recorded per release. Regenerate with `cargo xtask perf --record --quick`.\n\n{START}\n{table}\n{END}\n"
        )
    };
    fs::write(path, body)?;
    Ok(())
}

fn render_table(history: &History) -> String {
    let mut output = String::from("| Release | Wasm | Plot decimation (1M points) |\n|---|---:|---:|\n");
    for entry in history.entries.iter().rev().take(12) {
        let wasm = if entry.wasm_bytes == 0 {
            "—".to_owned()
        } else {
            format!("{:.0} KB", entry.wasm_bytes as f64 / 1024.0)
        };
        let decimation = entry
            .benchmarks
            .iter()
            .find(|(name, _)| {
                name.contains("plot_decimation")
                    && !name.contains("simplify")
                    && (name.contains("thin") || name.contains("line"))
            })
            .map_or_else(|| "—".to_owned(), |(_, value)| format!("{value:.2} ms"));
        output.push_str(&format!("| `{}` | {} | {} |\n", entry.version, wasm, decimation));
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn criterion_lines_become_milliseconds() {
        let text = "plot_decimation/line_1m_900x600\n                        time:   [8.1324 ms 8.2345 ms 8.3456 ms]\n";
        let results = parse_criterion(text);
        assert_eq!(results["plot_decimation/line_1m_900x600"], 8.2345);
    }

    #[test]
    fn the_table_uses_the_latest_rows_first() {
        let history = History {
            entries: vec![Entry {
                version: "1.13.0".to_owned(),
                date: "2026-11-28".to_owned(),
                wasm_bytes: 2048,
                benchmarks: BTreeMap::from([("plot_decimation/line".to_owned(), 8.2)]),
            }],
        };
        let table = render_table(&history);
        assert!(table.contains("`1.13.0`"));
        assert!(table.contains("2 KB"));
        assert!(table.contains("8.20 ms"));
    }
}
