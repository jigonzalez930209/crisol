//! `cargo xtask golden [--from <rev> | --verify]`: the frozen 0.1.3 fixtures.

use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::Path;
use std::process::Command;

use crate::util;

const MANIFEST: &str = "tests/fixtures/golden-manifest.json";
const FAMILIES: [&str; 4] = ["theme", "metrics", "query", "keybindings"];

pub fn verify() -> Result<(), Box<dyn Error>> {
    let root = util::root();
    let manifest: serde_json::Value = serde_json::from_str(&fs::read_to_string(root.join(MANIFEST))?)?;
    let Some(fixtures) = manifest.get("fixtures").and_then(serde_json::Value::as_object) else {
        return Err("the golden manifest has no fixtures".into());
    };
    let mut failures = Vec::new();
    for (relative, hash) in fixtures {
        let Some(hash) = hash.as_str() else {
            failures.push(format!("{relative}: the manifest hash is not a string"));
            continue;
        };
        let path = root.join(relative);
        if !path.is_file() {
            failures.push(format!("{relative}: missing"));
            continue;
        }
        let now = util::sha256_file(&path)?;
        if now != hash {
            failures.push(format!("{relative}: hash changed"));
        }
    }
    let mut present = golden_files(&root)?;
    present.retain(|path| !fixtures.contains_key(path));
    for extra in present {
        failures.push(format!("{extra}: not listed in the manifest"));
    }
    if failures.is_empty() {
        println!(
            "golden: PASS ({} fixtures from {})",
            fixtures.len(),
            manifest
                .get("source")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("unknown source")
        );
        Ok(())
    } else {
        for failure in &failures {
            eprintln!("golden: {failure}");
        }
        Err(format!("golden: {} fixture problem(s)", failures.len()).into())
    }
}

pub fn from(rev: &str) -> Result<(), Box<dyn Error>> {
    let root = util::root();
    let commit = util::capture("git", &["rev-parse", rev]).ok_or(format!("`{rev}` is not a git revision"))?;
    let commit = commit.trim().to_owned();
    let worktree = root.join("target/golden-source");
    let _ = Command::new("git")
        .current_dir(&root)
        .args(["worktree", "remove", "--force"])
        .arg(&worktree)
        .status();
    let _ = fs::remove_dir_all(&worktree);
    util::run_in(
        &root,
        "git",
        &[
            "worktree",
            "add",
            "--detach",
            worktree.to_string_lossy().as_ref(),
            &commit,
        ],
        &[],
    )?;

    let example_source = root.join("examples/golden.rs");
    let example_target = worktree.join("examples/golden.rs");
    if let Some(parent) = example_target.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::copy(&example_source, &example_target)?;

    let version = manifest_version(&worktree.join("Cargo.toml"))?;
    if version != "0.1.3" {
        let _ = Command::new("git")
            .current_dir(&root)
            .args(["worktree", "remove", "--force"])
            .arg(&worktree)
            .status();
        return Err(format!("{rev} is Crisol {version}, not the frozen 0.1.3").into());
    }

    println!("golden: generating fixtures from {rev} ({commit})");
    let target = root.join("target/golden-build");
    util::run_in(
        &worktree,
        "cargo",
        &["run", "--quiet", "--example", "golden"],
        &[("CARGO_TARGET_DIR", target.to_string_lossy().as_ref())],
    )?;

    for family in FAMILIES {
        let source = worktree.join("tests/fixtures").join(family);
        let destination = root.join("tests/fixtures").join(family);
        fs::create_dir_all(&destination)?;
        for entry in fs::read_dir(&source)? {
            let entry = entry?;
            if entry.file_type()?.is_file() {
                fs::copy(entry.path(), destination.join(entry.file_name()))?;
            }
        }
    }

    let _ = Command::new("git")
        .current_dir(&root)
        .args(["worktree", "remove", "--force"])
        .arg(&worktree)
        .status();
    let _ = fs::remove_dir_all(&target);

    write_manifest(rev, &commit, &version)?;
    println!("golden: wrote the manifest");
    verify()
}

fn write_manifest(source: &str, commit: &str, version: &str) -> Result<(), Box<dyn Error>> {
    let root = util::root();
    let mut fixtures = BTreeMap::new();
    for relative in golden_files(&root)? {
        let path = root.join(&relative);
        fixtures.insert(relative, util::sha256_file(&path)?);
    }
    let manifest = serde_json::json!({
        "source": source,
        "commit": commit,
        "crisol_version": version,
        "fixtures": fixtures,
    });
    fs::write(
        root.join(MANIFEST),
        format!("{}\n", serde_json::to_string_pretty(&manifest)?),
    )?;
    Ok(())
}

/// Regenerate the manifest from the fixtures already in the tree, recording the tag they
/// came from. Used when the fixtures were generated by an example run at the tag.
pub fn write_manifest_from_current(source: &str, commit: &str) -> Result<(), Box<dyn Error>> {
    let version = manifest_version(&util::root().join("Cargo.toml"))?;
    write_manifest(source, commit, &version)
}

fn golden_files(root: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    let mut files = Vec::new();
    for family in FAMILIES {
        for file in util::files_with_extension(&root.join("tests/fixtures").join(family), "json")? {
            files.push(util::relative(root, &file));
        }
    }
    files.sort();
    Ok(files)
}

fn manifest_version(path: &Path) -> Result<String, Box<dyn Error>> {
    let text = fs::read_to_string(path)?;
    for line in text.lines() {
        if let Some(version) = line.trim().strip_prefix("version = \"")
            && let Some(version) = version.strip_suffix('"')
        {
            return Ok(version.to_owned());
        }
    }
    Err(format!("{} has no version", path.display()).into())
}
