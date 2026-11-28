//! `cargo xtask egui-check`: egui stays in the UI layer.
//!
//! Every crate that processes data, state, specs, protocols, or services without
//! rendering must build without egui, eframe, or the paint stack. The UI crates
//! (`crisol`, `crisol-chem2d`, `crisol-mol3d`, `crisol-wasm`, the platform probe, and
//! the `ui` features of host/extensions) are the only exceptions.

use std::error::Error;

use crate::util;

const BANNED: [&str; 8] = ["egui", "eframe", "epaint", "emath", "ecolor", "winit", "wgpu", "glow"];

enum Features {
    Default,
    All,
    None,
}

struct Target {
    package: &'static str,
    features: Features,
}

const TARGETS: &[Target] = &[
    Target {
        package: "crisol-core",
        features: Features::All,
    },
    Target {
        package: "crisol-chem-core",
        features: Features::Default,
    },
    Target {
        package: "crisol-plot-core",
        features: Features::All,
    },
    Target {
        package: "crisol-plot-render",
        features: Features::All,
    },
    Target {
        package: "crisol-host",
        features: Features::Default,
    },
    Target {
        package: "crisol-extensions",
        features: Features::Default,
    },
    Target {
        package: "crisol-remote",
        features: Features::Default,
    },
    Target {
        package: "crisol-agent",
        features: Features::None,
    },
];

pub fn run() -> Result<(), Box<dyn Error>> {
    let mut failures = Vec::new();
    for target in TARGETS {
        let mut arguments = vec!["tree", "-p", target.package, "-e", "normal,build"];
        match target.features {
            Features::Default => {}
            Features::All => arguments.push("--all-features"),
            Features::None => arguments.push("--no-default-features"),
        }
        let tree = util::capture("cargo", &arguments).ok_or("cargo tree failed")?;
        if let Some(name) = banned(&tree) {
            failures.push(format!("{} pulls in {name}", target.package));
        }
    }

    let fuzz = util::capture(
        "cargo",
        &["tree", "--manifest-path", "fuzz/Cargo.toml", "-e", "normal,build"],
    )
    .ok_or("cargo tree failed for fuzz")?;
    if let Some(name) = banned(&fuzz) {
        failures.push(format!("fuzz pulls in {name}"));
    }

    if failures.is_empty() {
        println!("egui-check: PASS (egui is confined to the UI crates)");
        Ok(())
    } else {
        for failure in &failures {
            eprintln!("egui-check: {failure}");
        }
        Err(format!("egui-check: {} non-UI dependency violation(s)", failures.len()).into())
    }
}

fn banned(tree: &str) -> Option<&'static str> {
    let lower = tree.to_ascii_lowercase();
    BANNED.iter().copied().find(|name| lower.contains(name))
}
