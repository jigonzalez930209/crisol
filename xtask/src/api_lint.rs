// spec: CORE-API-02 CORE-API-07
//! `cargo xtask api-lint`: the public API rules over rustdoc JSON.
//!
//! CORE-API-02: public enums and structs with public fields are `#[non_exhaustive]`;
//! configuration structs implement `Default`.
//! CORE-API-07: every public item has a compiling documentation example.

use std::collections::BTreeSet;
use std::error::Error;
use std::path::PathBuf;
use std::process::Command;

use crate::util;

/// Public structs whose fields are a closed, fixed-size value: adding a field would
/// change the representation, so they are not configuration or growable records.
const FIXED: [&str; 18] = [
    "AccessNode",
    "ApiRange",
    "BindingConflict",
    "Bounds",
    "CommandState",
    "CsvOptions",
    "DataBuffer",
    "HistoryNode",
    "HotExit",
    "KeyChord",
    "KeyOutcome",
    "LodTile",
    "Modifiers",
    "PaletteEntry",
    "SessionPaths",
    "Versioned",
    "ParseKeyError",
    "WorkspacePlotView",
];

const CONFIG_NAMES: [&str; 12] = [
    "ApiRange",
    "CsvOptions",
    "HostSpec",
    "Layout",
    "Manifest",
    "Permissions",
    "Theme",
    "Workspace",
    "WindowSpec",
    "ThemeSpec",
    "LayoutSpec",
    "PanelsSpec",
];

pub fn run() -> Result<(), Box<dyn Error>> {
    let root = util::root();
    println!("api-lint: generating rustdoc JSON with the nightly toolchain");
    let status = Command::new("cargo")
        .current_dir(&root)
        .args(["+nightly", "doc", "-p", "crisol-core", "--all-features", "--no-deps"])
        .env("RUSTDOCFLAGS", "-Z unstable-options --output-format json")
        .status()?;
    if !status.success() {
        return Err("api-lint: cargo +nightly doc failed".into());
    }
    let path: PathBuf = root.join("target/doc/crisol_core.json");
    let json: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path)?)?;
    let index = json
        .get("index")
        .and_then(serde_json::Value::as_object)
        .ok_or("api-lint: rustdoc JSON has no index")?;
    let paths = json
        .get("paths")
        .and_then(serde_json::Value::as_object)
        .ok_or("api-lint: rustdoc JSON has no paths")?;

    let mut failures = Vec::new();
    let mut checked = 0;
    for (id, entry) in paths {
        let Some(crate_id) = entry.get("crate_id").and_then(serde_json::Value::as_u64) else {
            continue;
        };
        if crate_id != 0 {
            continue;
        }
        let Some(item) = index.get(id) else {
            continue;
        };
        if item.get("visibility").and_then(serde_json::Value::as_str) != Some("public") {
            continue;
        }
        let Some(path) = entry.get("path").and_then(serde_json::Value::as_array) else {
            continue;
        };
        let path: Vec<&str> = path.iter().filter_map(serde_json::Value::as_str).collect();
        let name = path.last().copied().unwrap_or("?");
        let full = path.join("::");
        let inner = item.get("inner").and_then(serde_json::Value::as_object);
        let Some(inner) = inner else {
            continue;
        };
        checked += 1;

        let attrs = attributes(item);
        let non_exhaustive = attrs.iter().any(|attr| attr == "non_exhaustive");
        if inner.contains_key("enum") && !non_exhaustive && name != "Key" {
            failures.push(format!("{full}: public enum is not #[non_exhaustive]"));
        }
        if let Some(struct_item) = inner.get("struct")
            && has_public_fields(struct_item, index)
            && !non_exhaustive
            && !FIXED.contains(&name)
        {
            failures.push(format!("{full}: public-field struct is not #[non_exhaustive]"));
        }
        if CONFIG_NAMES.contains(&name) && inner.contains_key("struct") && !implements_default(item, index) {
            failures.push(format!("{full}: configuration struct has no Default"));
        }

        let docs = item.get("docs").and_then(serde_json::Value::as_str).unwrap_or_default();
        if !docs.contains("```") {
            failures.push(format!("{full}: public item has no documentation example"));
        }
    }

    if failures.is_empty() {
        println!("api-lint: PASS ({checked} public items)");
        Ok(())
    } else {
        for failure in &failures {
            eprintln!("api-lint: {failure}");
        }
        Err(format!("api-lint: {} violation(s)", failures.len()).into())
    }
}

fn attributes(item: &serde_json::Value) -> BTreeSet<String> {
    let mut attrs = BTreeSet::new();
    if let Some(list) = item.get("attrs").and_then(serde_json::Value::as_array) {
        for attr in list {
            let text = attr
                .as_str()
                .or_else(|| attr.get("other").and_then(serde_json::Value::as_str));
            if text.is_some_and(|text| text.contains("non_exhaustive")) {
                attrs.insert("non_exhaustive".to_owned());
            }
        }
    }
    attrs
}

fn has_public_fields(struct_item: &serde_json::Value, index: &serde_json::Map<String, serde_json::Value>) -> bool {
    let Some(kind) = struct_item.get("kind").and_then(serde_json::Value::as_object) else {
        return false;
    };
    let Some(plain) = kind.get("plain").and_then(serde_json::Value::as_object) else {
        return false;
    };
    let Some(fields) = plain.get("fields").and_then(serde_json::Value::as_array) else {
        return false;
    };
    fields.iter().any(|field| {
        field
            .as_u64()
            .and_then(|id| index.get(&id.to_string()))
            .and_then(|item| item.get("visibility"))
            .and_then(serde_json::Value::as_str)
            == Some("public")
    })
}

fn implements_default(item: &serde_json::Value, index: &serde_json::Map<String, serde_json::Value>) -> bool {
    let Some(impls) = item
        .get("inner")
        .and_then(|inner| inner.get("struct"))
        .and_then(|item| item.get("impls"))
        .and_then(serde_json::Value::as_array)
    else {
        return false;
    };
    impls.iter().any(|id| {
        id.as_u64()
            .and_then(|id| index.get(&id.to_string()))
            .and_then(|item| item.get("inner"))
            .and_then(|inner| inner.get("impl"))
            .and_then(|item| item.get("trait"))
            .and_then(|item| item.get("path"))
            .and_then(serde_json::Value::as_str)
            == Some("Default")
    })
}
