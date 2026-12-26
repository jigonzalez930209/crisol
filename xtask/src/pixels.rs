//! `cargo xtask pixels`: the bit-exact snapshot suite in the reference container.
//!
//! PIX-ENV-04: local runs and CI use the same Ubuntu 24.04 + Mesa lavapipe image, tagged
//! with the `Cargo.lock` hash. `--local` is a convenience for a machine that already has
//! the same Mesa; it never replaces the container in CI.

use std::error::Error;

use crate::util;

const TESTS: [&str; 3] = ["snapshots", "snapshots_components", "doc_scenes"];

// spec: PIX-ENV-01, PIX-ENV-04, PIX-02
pub fn run(local: bool) -> Result<(), Box<dyn Error>> {
    let root = util::root();
    // The manifest test needs no rasterizer and fails fast on a missing @2x pair.
    util::run_in(&root, "cargo", &["test", "--test", "snapshot_manifest"], &[])?;
    if local {
        println!("pixels: running locally with the lavapipe ICD (reference is the container)");
        let mut environment = vec![("CRISOL_SNAPSHOT_SCALE", "1")];
        environment.push(("VK_ICD_FILENAMES", "/usr/share/vulkan/icd.d/lvp_icd.json"));
        run_suite(&root, &environment)?;
        let mut hidpi = vec![("CRISOL_SNAPSHOT_SCALE", "2")];
        hidpi.push(("VK_ICD_FILENAMES", "/usr/share/vulkan/icd.d/lvp_icd.json"));
        return run_suite(&root, &hidpi);
    }
    if !util::have("docker", &["--version"]) {
        return Err("pixels: docker is missing; run `cargo xtask doctor` or use --local".into());
    }
    let lock = std::fs::read(root.join("Cargo.lock"))?;
    let hash = util::sha256_bytes(&lock);
    let tag = format!("crisol-pixels:{}", &hash[..16]);
    util::run_in(
        &root,
        "docker",
        &["build", "-f", "xtask/pixels/Dockerfile", "-t", &tag, "."],
        &[],
    )?;
    for scale in ["1", "2"] {
        println!("pixels: running the reference suite at scale {scale}");
        util::run_in(
            &root,
            "docker",
            &[
                "run",
                "--rm",
                "-v",
                &format!("{}:/work", root.display()),
                "-w",
                "/work",
                "-e",
                "VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json",
                "-e",
                &format!("CRISOL_SNAPSHOT_SCALE={scale}"),
                &tag,
                "cargo",
                "test",
                "--no-fail-fast",
                "--test",
                "snapshots",
                "--test",
                "snapshots_components",
                "--test",
                "doc_scenes",
            ],
            &[],
        )?;
        util::run_in(
            &root,
            "docker",
            &[
                "run",
                "--rm",
                "-v",
                &format!("{}:/work", root.display()),
                "-w",
                "/work",
                "-e",
                "VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json",
                "-e",
                &format!("CRISOL_SNAPSHOT_SCALE={scale}"),
                &tag,
                "cargo",
                "test",
                "--no-fail-fast",
                "-p",
                "crisol-plot",
                "--test",
                "snapshots_plot",
            ],
            &[],
        )?;
    }
    Ok(())
}

fn run_suite(root: &std::path::Path, environment: &[(&str, &str)]) -> Result<(), Box<dyn Error>> {
    let mut arguments = vec!["test", "--no-fail-fast"];
    for test in TESTS {
        arguments.push("--test");
        arguments.push(test);
    }
    util::run_in(root, "cargo", &arguments, environment)?;
    util::run_in(
        root,
        "cargo",
        &["test", "-p", "crisol-plot", "--test", "snapshots_plot"],
        environment,
    )
}
