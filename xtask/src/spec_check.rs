//! `cargo xtask spec-check`: every active requirement in `docs/CORE_SPEC.md` has a test.
//!
//! A test cites a requirement with `// spec: CORE-DEP-01` or by naming it in a test
//! function. Only the requirements active for the current phase are required (§11).

use std::error::Error;
use std::fs;
use std::path::Path;

use crate::util;

/// Requirements active from phase 1. Phase 2+ IDs are added here as their tests land.
const ACTIVE: &[&str] = &[
    "BASE-01",
    "BASE-02",
    "CORE-DEP-01",
    "CORE-DEP-02",
    "CORE-DEP-03",
    "CORE-DEP-04",
    "CORE-DEP-05",
    "CORE-DEP-06",
    "CORE-API-01",
    "CORE-API-02",
    "CORE-API-03",
    "CORE-API-07",
    "CORE-API-04",
    "CORE-API-05",
    "CORE-API-06",
    "CORE-DET-01",
    "CORE-DET-02",
    "CORE-DET-03",
    "CORE-DET-05",
    "CORE-DET-04",
    "CORE-KEY-01",
    "CORE-KEY-02",
    "CORE-KEY-03",
    "CORE-KEY-04",
    "PIX-01",
    "PIX-02",
    "PIX-03",
    "PIX-04",
    "PIX-05",
    "PIX-ENV-01",
    "PIX-ENV-02",
    "PIX-ENV-03",
    "PIX-ENV-04",
    "PIX-COL-01",
    "PIX-COL-02",
    "PIX-MET-01",
    "PIX-MET-02",
    "PLAT-01",
    "PLAT-02",
    "PLAT-03",
    "PLAT-04",
    "PLAT-05",
    "PLAT-06",
    "PLAT-07",
    "SWAP-01",
    "SWAP-02",
    "SWAP-03",
    "SWAP-04",
    "SWAP-05",
    "PLAT-08",
    "ROB-01",
    "ROB-02",
    "ROB-03",
    "ROB-04",
    "ROB-05",
    "REL-01",
    "REL-02",
    "REL-03",
    "REL-04",
    "REL-05",
];

pub fn run() -> Result<(), Box<dyn Error>> {
    let root = util::root();
    let mut cited = Vec::new();
    for directory in ["tests", "src", "crates", "xtask", ".github"] {
        for extension in ["rs", "yml", "yaml", "sh"] {
            for file in util::files_with_extension(&root.join(directory), extension)? {
                if in_target(&file) {
                    continue;
                }
                let text = fs::read_to_string(&file).unwrap_or_default();
                for id in ACTIVE {
                    let comment = text.lines().any(|line| line.contains("spec:") && line.contains(id));
                    if comment || mentions_test(&text, id) {
                        cited.push(id.to_owned());
                    }
                }
            }
        }
    }
    cited.sort();
    cited.dedup();
    let missing: Vec<&str> = ACTIVE
        .iter()
        .copied()
        .filter(|id| !cited.iter().any(|cited| cited == id))
        .collect();
    if missing.is_empty() {
        println!(
            "spec-check: PASS ({} active requirements cited, {} tests/citations)",
            ACTIVE.len(),
            cited.len()
        );
        Ok(())
    } else {
        for id in &missing {
            eprintln!("spec-check: {id} has no test citing it");
        }
        Err(format!("spec-check: {} requirement(s) without a test", missing.len()).into())
    }
}

fn in_target(path: &Path) -> bool {
    path.components().any(|component| component.as_os_str() == "target")
}

/// A test function named after the requirement, lowercased and hyphen-free.
fn mentions_test(text: &str, id: &str) -> bool {
    let needle = id.to_ascii_lowercase().replace('-', "_");
    text.contains(&format!("fn {needle}"))
}
