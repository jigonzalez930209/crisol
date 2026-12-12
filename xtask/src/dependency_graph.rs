//! `cargo xtask dependency-graph`: no upward edges between crates.
//!
//! The layers follow the split: the core at the bottom, the headless math and UI
//! primitives next, the views and host above them, the application, and finally the
//! language bindings. Optional dependencies are ignored because they are the seams an
//! upper layer uses to opt into a lower one (the host's optional `ui` feature, for
//! example); a non-optional edge that points up would create a cycle or force the
//! lower crate to link the upper one.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

use crate::util;

/// The crate layers, from the bottom (0) to the top.
pub const LAYERS: [&[&str]; 5] = [
    &["crisol-core", "crisol-chem-core", "crisol-extension-sdk"],
    &[
        "crisol-plot-core",
        "crisol-ui-kit",
        "crisol-window",
        "crisol-dialogs",
        "crisol-extensions",
        "crisol-chem-model",
        "crisol-sciform",
        "crisol-geo",
    ],
    &[
        "crisol-plot-render",
        "crisol-plot",
        "crisol-viewer",
        "crisol-chem2d",
        "crisol-mol3d",
        "crisol-circuit",
        "crisol-host",
    ],
    &["crisol", "crisol-agent", "crisol-remote", "crisol-c", "crisol-headless"],
    &["crisol-python", "xtask"],
];

/// The layer of `name`, or `None` when the crate is new and has no layer yet.
pub fn layer(name: &str) -> Option<usize> {
    LAYERS.iter().position(|crates| crates.contains(&name))
}

/// Check one edge. Returns a message when it points from a lower layer to a higher one.
pub fn violation(from: &str, to: &str) -> Option<String> {
    match (layer(from), layer(to)) {
        (Some(from_layer), Some(to_layer)) if from_layer < to_layer => Some(format!(
            "{from} (layer {from_layer}) must not depend on {to} (layer {to_layer})"
        )),
        (None, _) => Some(format!(
            "{from} has no layer; add it to `LAYERS` in xtask/src/dependency_graph.rs"
        )),
        (_, None) => Some(format!(
            "{to} has no layer; add it to `LAYERS` in xtask/src/dependency_graph.rs"
        )),
        _ => None,
    }
}

pub fn run() -> Result<(), Box<dyn Error>> {
    let metadata =
        util::capture("cargo", &["metadata", "--no-deps", "--format-version", "1"]).ok_or("cargo metadata failed")?;
    let value: serde_json::Value = serde_json::from_str(&metadata)?;
    let packages = value
        .get("packages")
        .and_then(serde_json::Value::as_array)
        .ok_or("cargo metadata has no packages")?;

    let mut edges: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut failures = Vec::new();
    for package in packages {
        let Some(name) = package.get("name").and_then(serde_json::Value::as_str) else {
            continue;
        };
        if layer(name).is_none() {
            failures.push(format!(
                "{name} has no layer; add it to `LAYERS` in xtask/src/dependency_graph.rs"
            ));
            continue;
        }
        let mut dependencies = BTreeSet::new();
        if let Some(list) = package.get("dependencies").and_then(serde_json::Value::as_array) {
            for dependency in list {
                let Some(dependency_name) = dependency.get("name").and_then(serde_json::Value::as_str) else {
                    continue;
                };
                let optional = dependency
                    .get("optional")
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(false);
                if optional || !dependency_name.starts_with("crisol") || dependency_name == name {
                    continue;
                }
                dependencies.insert(dependency_name.to_owned());
                if let Some(failure) = violation(name, dependency_name) {
                    failures.push(failure);
                }
            }
        }
        edges.insert(name.to_owned(), dependencies);
    }

    if failures.is_empty() {
        let count: usize = edges.values().map(BTreeSet::len).sum();
        println!(
            "dependency-graph: PASS ({} crates, {count} upward-checked edges)",
            edges.len()
        );
        Ok(())
    } else {
        for failure in &failures {
            eprintln!("dependency-graph: {failure}");
        }
        Err(format!("dependency-graph: {} violation(s)", failures.len()).into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_layer_is_declared_and_ordered() {
        assert_eq!(layer("crisol-core"), Some(0));
        assert_eq!(layer("crisol-plot-core"), Some(1));
        assert_eq!(layer("crisol-host"), Some(2));
        assert_eq!(layer("crisol"), Some(3));
        assert_eq!(layer("crisol-python"), Some(4));
        assert_eq!(layer("not-a-crate"), None);
    }

    #[test]
    fn an_upward_edge_is_a_violation_and_a_downward_edge_is_not() {
        assert!(violation("crisol-core", "crisol-plot-core").is_some());
        assert!(violation("crisol-python", "crisol-core").is_none());
        assert!(violation("crisol-host", "crisol").is_some());
    }
}
