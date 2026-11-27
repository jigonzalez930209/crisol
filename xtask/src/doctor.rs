//! `cargo xtask doctor`: report missing tools and how to install them (PLAT-04).

use std::error::Error;

use crate::util;

struct Check {
    name: &'static str,
    present: bool,
    install: &'static str,
}

// spec: PLAT-04
pub fn run() -> Result<(), Box<dyn Error>> {
    println!("doctor: rustc {}", rustc_version());
    let checks = vec![
        Check {
            name: "rustup target wasm32-unknown-unknown",
            present: util::capture("rustup", &["target", "list", "--installed"])
                .is_some_and(|text| text.lines().any(|line| line.trim() == "wasm32-unknown-unknown")),
            install: "rustup target add wasm32-unknown-unknown",
        },
        Check {
            name: "rustup toolchain 1.95",
            present: util::capture("rustup", &["toolchain", "list"])
                .is_some_and(|text| text.lines().any(|line| line.starts_with("1.95"))),
            install: "rustup toolchain install 1.95 --profile minimal --component rustfmt,clippy",
        },
        Check {
            name: "wasm-pack",
            present: util::have("wasm-pack", &["--version"]),
            install: "cargo install wasm-pack --locked",
        },
        Check {
            name: "wasm-bindgen-cli (matching Cargo.lock)",
            present: wasm_bindgen_matches(),
            install: "cargo install wasm-bindgen-cli --version <Cargo.lock version> --locked",
        },
        Check {
            name: "chromedriver",
            present: util::have("chromedriver", &["--version"]),
            install: "apt-get install chromium-driver  # or the package for your system",
        },
        Check {
            name: "cargo-deny",
            present: util::have("cargo", &["deny", "--version"]),
            install: "cargo install cargo-deny --locked",
        },
        Check {
            name: "cargo-semver-checks",
            present: util::have("cargo", &["semver-checks", "--version"]),
            install: "cargo install cargo-semver-checks --locked",
        },
        Check {
            name: "vulkan lavapipe (Mesa software rasterizer)",
            present: std::path::Path::new("/usr/share/vulkan/icd.d/lvp_icd.json").is_file(),
            install: "apt-get install mesa-vulkan-drivers vulkan-tools",
        },
        Check {
            name: "docker (reference pixel container)",
            present: util::have("docker", &["--version"]),
            install: "install Docker Engine: https://docs.docker.com/engine/install/",
        },
    ];

    let mut missing = 0;
    for check in &checks {
        if check.present {
            println!("doctor: ok      {}", check.name);
        } else {
            missing += 1;
            println!("doctor: MISSING {} -> {}", check.name, check.install);
        }
    }
    if missing == 0 {
        println!("doctor: everything needed is installed");
        Ok(())
    } else {
        Err(format!("doctor: {missing} tool(s) missing; install them with the commands above").into())
    }
}

fn rustc_version() -> String {
    util::capture("rustc", &["--version"])
        .unwrap_or_else(|| "not found".to_owned())
        .trim()
        .to_owned()
}

fn wasm_bindgen_matches() -> bool {
    let Some(lock) = std::fs::read_to_string(util::root().join("Cargo.lock")).ok() else {
        return false;
    };
    let mut expected = None;
    let mut lines = lock.lines();
    while let Some(line) = lines.next() {
        if line == "name = \"wasm-bindgen\"" {
            for next in lines.by_ref() {
                if let Some(version) = next.strip_prefix("version = \"") {
                    expected = version.strip_suffix('"').map(str::to_owned);
                    break;
                }
                if next.starts_with('[') {
                    break;
                }
            }
            break;
        }
    }
    let Some(expected) = expected else {
        return false;
    };
    util::capture("wasm-bindgen", &["--version"]).is_some_and(|version| version.trim().ends_with(&expected))
}
