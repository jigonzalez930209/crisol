//! Repository tasks: scaffold an application, run the checks, refresh snapshots.
//!
//! ```bash
//! cargo xtask new ../my-app
//! cargo xtask check
//! cargo xtask core-check
//! cargo xtask baseline
//! cargo xtask golden --verify
//! cargo xtask spec-check
//! cargo xtask doctor
//! cargo xtask wasm
//! cargo xtask pixels
//! ```

use std::env;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

mod api_lint;
mod baseline;
mod core_check;
mod dependency_graph;
mod docs;
mod doctor;
mod egui_check;
mod egui_compare;
mod fuzz;
mod golden;
mod headless;
mod module_tree;
mod perf;
mod pixels;
mod scaffold;
mod semver;
mod spec_check;
mod style_lint;
mod util;
mod wasm;
fn main() -> Result<(), Box<dyn Error>> {
    let mut arguments = env::args().skip(1);
    let Some(task) = arguments.next() else {
        usage();
        return Ok(());
    };
    match task.as_str() {
        "new" => new(arguments),
        "new-extension" => scaffold::extension(arguments),
        "check" => check(&arguments.collect::<Vec<_>>()),
        "api-lint" => api_lint::run(),
        "module-tree" => module_tree::run(),
        "dependency-graph" => dependency_graph::run(),
        "docs-check" => docs::run(),
        "perf" => {
            let options: Vec<String> = arguments.collect();
            perf::run(
                options.iter().any(|argument| argument == "--record"),
                options.iter().any(|argument| argument == "--quick"),
            )
        }
        "egui-check" => egui_check::run(),
        "egui-compare" => {
            let revision = arguments.next().ok_or("egui-compare needs the base revision")?;
            egui_compare::run(&revision)
        }
        "headless" => headless::run(),
        "core-check" => {
            let options: Vec<String> = arguments.collect();
            core_check::run(options.iter().any(|argument| argument == "--allow-missing"))
        }
        "baseline" => {
            let options: Vec<String> = arguments.collect();
            baseline::run(
                options.iter().any(|argument| argument == "--compare"),
                options.iter().any(|argument| argument == "--skip-benches"),
                options.iter().any(|argument| argument == "--record-wasm"),
                options.iter().any(|argument| argument == "--record-snapshots"),
            )
        }
        "golden" => golden_command(arguments.collect::<Vec<_>>()),
        "spec-check" => spec_check::run(),
        "doctor" => doctor::run(),
        "wasm" => {
            let options: Vec<String> = arguments.collect();
            wasm::run(options.iter().any(|argument| argument == "--size-report"))
        }
        "pixels" => {
            let options: Vec<String> = arguments.collect();
            pixels::run(options.iter().any(|argument| argument == "--local"))
        }
        "fuzz" => {
            let options: Vec<String> = arguments.collect();
            let seconds = options
                .iter()
                .position(|argument| argument == "--time")
                .and_then(|index| options.get(index + 1))
                .and_then(|value| value.parse().ok())
                .unwrap_or(60);
            fuzz::run(seconds)
        }
        "snapshots" => run(&["test", "--test", "snapshots"], &[("UPDATE_SNAPSHOTS", "1")]),
        "budgets" => run(
            &[
                "test",
                "--release",
                "--test",
                "data_budget",
                "--test",
                "stream_budget",
                "--",
                "--ignored",
            ],
            &[],
        ),
        "fmt" => run(&["fmt", "--all"], &[]),
        "style-lint" => {
            let options: Vec<String> = arguments.collect();
            style_lint(options.iter().any(|argument| argument == "--staged"))
        }
        "template-check" => check_template(),
        "-h" | "--help" | "help" => {
            usage();
            Ok(())
        }
        other => Err(format!("unknown task `{other}`; use --help").into()),
    }
}

// spec: PLAT-05
fn check(arguments: &[String]) -> Result<(), Box<dyn Error>> {
    let allow_missing = arguments.iter().any(|argument| argument == "--allow-missing");
    let mut skipped = Vec::new();

    run(&["fmt", "--all", "--check"], &[])?;
    style_lint(false)?;
    module_tree::run()?;
    dependency_graph::run()?;
    run(&["clippy", "--workspace", "--all-targets", "--", "-D", "warnings"], &[])?;
    run(
        &[
            "clippy",
            "-p",
            "crisol-host",
            "-p",
            "crisol-extensions",
            "--all-features",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
        &[],
    )?;
    run(&["doc", "--workspace", "--no-deps"], &[("RUSTDOCFLAGS", "-D warnings")])?;
    run(&["test", "--workspace"], &[])?;
    run(&["test", "--test", "api_reexports"], &[])?;
    run(
        &["test", "-p", "crisol-host", "-p", "crisol-extensions", "--all-features"],
        &[],
    )?;
    check_template()?;
    egui_check::run()?;

    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    docs::run()?;
    let c_abi = root.join("crates/crisol-c/check.sh");
    util::run_step("C ABI", "bash", &[&c_abi.to_string_lossy()], &[])?;

    if util::have("python3", &["-c", "import crisol"]) {
        util::run_step("Python", "pytest", &["crates/crisol-python/tests"], &[])?;
    } else {
        util::skip("Python", "the crisol module (build it with maturin)", &mut skipped);
    }
    if util::have("go", &["version"]) {
        let go = root.join("clients/go/check.sh");
        util::run_step("Go client", "bash", &[&go.to_string_lossy()], &[])?;
    } else {
        util::skip("Go client", "go", &mut skipped);
    }
    if util::have("cargo", &["deny", "--version"]) {
        util::run_step("cargo deny", "cargo", &["deny", "check"], &[])?;
    } else if allow_missing {
        util::skip("cargo deny", "cargo-deny", &mut skipped);
    } else {
        return Err("cargo deny is missing; install it or pass --allow-missing".into());
    }
    if util::have("cargo", &["semver-checks", "--version"]) {
        semver::check(allow_missing)?;
    } else if allow_missing {
        util::skip("semver-checks", "cargo-semver-checks", &mut skipped);
    } else {
        return Err("cargo-semver-checks is missing; install it or pass --allow-missing".into());
    }
    check_msrv(allow_missing, &mut skipped)?;

    let wasm = root.join("crates/crisol-wasm");
    if util::have("wasm-pack", &["--version"]) && util::have("chromedriver", &["--version"]) {
        util::run_step_in(
            &wasm,
            "wasm tests",
            "wasm-pack",
            &["test", "--headless", "--chrome"],
            &[],
        )?;
    } else if allow_missing {
        util::skip("wasm tests", "wasm-pack + chromedriver", &mut skipped);
    } else {
        return Err("wasm tests need wasm-pack and chromedriver; install them or pass --allow-missing".into());
    }

    if skipped.is_empty() {
        Ok(())
    } else {
        println!("check: finished with skipped steps:");
        for step in &skipped {
            println!("  - {step}");
        }
        Ok(())
    }
}

fn check_msrv(allow_missing: bool, skipped: &mut Vec<String>) -> Result<(), Box<dyn Error>> {
    let installed = util::capture("rustup", &["toolchain", "list"])
        .is_some_and(|text| text.lines().any(|line| line.starts_with("1.95")));
    if !installed {
        if allow_missing {
            util::skip("MSRV 1.95", "rustup toolchain 1.95", skipped);
            return Ok(());
        }
        return Err("MSRV 1.95 is missing; run `rustup toolchain install 1.95` or pass --allow-missing".into());
    }
    util::run_step(
        "MSRV 1.95",
        "cargo",
        &["+1.95", "check", "--lib", "--all-features", "--locked"],
        &[],
    )
}

fn style_lint(staged: bool) -> Result<(), Box<dyn Error>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let found = style_lint::violations(&root)?;
    let mut violations = found;
    if staged {
        violations.extend(style_lint::staged_mixed_commit(&root)?);
    }
    if violations.is_empty() {
        println!("style-lint: no literal radii or font sizes, no crate-internal import");
        return Ok(());
    }
    for violation in &violations {
        eprintln!("{violation}");
    }
    Err(format!(
        "style-lint: {} violation(s); read values from `crisol::style`, import through `crisol::core`, and keep PNG updates in their own commit",
        violations.len()
    )
    .into())
}

fn golden_command(arguments: Vec<String>) -> Result<(), Box<dyn Error>> {
    let mut from: Option<String> = None;
    let mut verify = false;
    let mut manifest = false;
    let mut iterator = arguments.into_iter();
    while let Some(argument) = iterator.next() {
        match argument.as_str() {
            "--from" => from = Some(iterator.next().ok_or("--from needs a revision")?),
            "--verify" => verify = true,
            "--manifest" => manifest = true,
            other => return Err(format!("unknown golden option `{other}`").into()),
        }
    }
    if let Some(rev) = from {
        return golden::from(&rev);
    }
    if manifest {
        let commit = util::capture("git", &["rev-parse", "v0.1.3"])
            .map(|text| text.trim().to_owned())
            .ok_or("tag v0.1.3 is missing")?;
        golden::write_manifest_from_current("v0.1.3", &commit)?;
        return golden::verify();
    }
    if verify {
        return golden::verify();
    }
    Err("golden needs --verify, --manifest, or --from <rev>".into())
}

fn usage() {
    println!(
        "cargo xtask <task>\n\
         \n\
         new <path> [--name <crate>] [--title <title>]  create an application from templates/app\n\
         new-extension <path> [--name <crate>] [--title <title>] [--id <id>]  create a typed wasm extension\n\
         check [--allow-missing]                        fmt, style-lint, module-tree, clippy, doc, tests, template, docs examples, C ABI, clients, deny, MSRV\n\
         core-check [--allow-missing]                   the core guard, feature matrix, wasm, docs, deny, dry-run publish\n\
         headless                                       test the GPU-free crates and run the second headless app\n\
         egui-check                                     headless crates must not pull egui, eframe, or the paint stack\n\
         egui-compare <rev>                             images and frame times against another revision\n\
         api-lint                                       public API rules over rustdoc JSON\n\
         module-tree                                    every .rs file under src/ is reached by a mod declaration\n\
         dependency-graph                               no upward edges between crisol crates\n\
         docs-check                                     version audit, skill, and runnable docs examples\n\
         perf [--record] [--quick]                      benchmark and wasm-size dashboard\n\
         baseline [--compare] [--skip-benches]          freeze or compare the 0.1.3 quality baseline\n\
         golden --from <rev> | --verify | --manifest    regenerate from the published tag or verify the hashes\n\
         spec-check                                     every active CORE_SPEC requirement has a test\n\
         doctor                                         report missing tools and how to install them\n\
         wasm [--size-report]                           build the web package and its .tgz\n\
         pixels [--local]                               run the snapshot suite in the reference container\n\
         fuzz [--time N]                                run every parser target for N seconds\n\
         budgets                                        run the ignored performance budgets in release mode\n\
         style-lint [--staged]                          reject literal radii/font sizes and mixed PNG commits\n\
         snapshots                                      update the PNG references\n\
         template-check                                 generate the starter app and check it\n\
         fmt                                            format the workspace"
    );
}

fn new(mut arguments: impl Iterator<Item = String>) -> Result<(), Box<dyn Error>> {
    let Some(destination) = arguments.next() else {
        return Err("new needs a destination directory".into());
    };
    let mut name = None;
    let mut title = None;
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--name" => name = Some(arguments.next().ok_or("--name needs a value")?),
            "--title" => title = Some(arguments.next().ok_or("--title needs a value")?),
            other => return Err(format!("unknown option `{other}`").into()),
        }
    }

    let destination = PathBuf::from(destination);
    if destination.exists() {
        return Err(format!("{} already exists", destination.display()).into());
    }
    let crate_name = name.unwrap_or_else(|| default_name(&destination));
    validate_name(&crate_name)?;
    let app_title = title.unwrap_or_else(|| default_title(&crate_name));

    let template = Path::new(env!("CARGO_MANIFEST_DIR")).join("../templates/app");
    if !template.is_dir() {
        return Err(format!("template not found at {}", template.display()).into());
    }
    let workbench = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize()?;
    copy_tree(&template, &destination)?;
    // The template manifest configures cargo-generate; a generated app does not use it.
    let template_manifest = destination.join("cargo-generate.toml");
    if template_manifest.is_file() {
        fs::remove_file(template_manifest)?;
    }
    for license in ["LICENSE-APACHE", "LICENSE-MIT"] {
        let source = workbench.join(license);
        if source.is_file() {
            fs::copy(&source, destination.join(license))?;
        }
    }
    let workbench_path = workbench.to_string_lossy().replace('\\', "/");
    let dependency = format!("path = \"{workbench_path}\", ");
    replace_tree(
        &destination,
        &[
            ("__APP_NAME__", &crate_name),
            ("__APP_TITLE__", &app_title),
            ("__WORKBENCH_PATH__", &workbench_path),
            ("{{project-name}}", &crate_name),
            ("{{app_title}}", &app_title),
            (
                "{% if workbench_path != \"\" %}path = \"{{workbench_path}}\", {% else %}version = \"1.19.0\", {% endif %}",
                &dependency,
            ),
            ("{{workbench_path}}", &workbench_path),
        ],
    )?;

    println!("Created {} ({app_title})", destination.display());
    println!("Next:");
    println!("  cd {}", destination.display());
    println!("  cargo run");
    Ok(())
}

fn default_name(destination: &Path) -> String {
    destination.file_name().map_or_else(
        || "my-app".to_owned(),
        |name| {
            let sanitized = sanitize(&name.to_string_lossy());
            if sanitized.is_empty() {
                "my-app".to_owned()
            } else {
                sanitized
            }
        },
    )
}

fn sanitize(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for character in name.chars() {
        if character.is_ascii_alphanumeric() {
            out.push(character.to_ascii_lowercase());
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').to_owned()
}

fn validate_name(name: &str) -> Result<(), Box<dyn Error>> {
    let valid = !name.is_empty()
        && name.chars().all(|character| {
            character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-' || character == '_'
        })
        && name.starts_with(|character: char| character.is_ascii_alphanumeric());
    if valid {
        Ok(())
    } else {
        Err(format!("`{name}` is not a valid crate name").into())
    }
}

fn default_title(name: &str) -> String {
    name.split(['-', '_'])
        .filter(|word| !word.is_empty())
        .map(|word| {
            let mut characters = word.chars();
            characters
                .next()
                .map_or_else(String::new, |first| first.to_uppercase().chain(characters).collect())
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn copy_tree(source: &Path, destination: &Path) -> Result<(), Box<dyn Error>> {
    fs::create_dir_all(destination)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let name = entry.file_name();
        let from = entry.path();
        let to = destination.join(&name);
        if entry.file_type()?.is_dir() {
            copy_tree(&from, &to)?;
        } else {
            fs::copy(&from, &to)?;
        }
    }
    Ok(())
}

fn replace_tree(directory: &Path, replacements: &[(&str, &str)]) -> Result<(), Box<dyn Error>> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            replace_tree(&path, replacements)?;
            continue;
        }
        let bytes = fs::read(&path)?;
        let Ok(text) = String::from_utf8(bytes) else {
            continue;
        };
        let mut replaced = text;
        for (from, to) in replacements {
            replaced = replaced.replace(from, to);
        }
        fs::write(&path, replaced)?;
    }
    Ok(())
}

fn check_template() -> Result<(), Box<dyn Error>> {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/template-check");
    if directory.exists() {
        fs::remove_dir_all(&directory)?;
    }
    new(vec![
        directory.display().to_string(),
        "--name".to_owned(),
        "template-check".to_owned(),
    ]
    .into_iter())?;
    run_in(&directory, &["fmt", "--check"], &[])?;
    run_in(&directory, &["clippy", "--all-targets", "--", "-D", "warnings"], &[])?;
    run_in(&directory, &["test"], &[])
}

fn run(arguments: &[&str], environment: &[(&str, &str)]) -> Result<(), Box<dyn Error>> {
    run_in(Path::new("."), arguments, environment)
}

fn run_in(directory: &Path, arguments: &[&str], environment: &[(&str, &str)]) -> Result<(), Box<dyn Error>> {
    let status = Command::new("cargo")
        .current_dir(directory)
        .args(arguments)
        .envs(environment.iter().copied())
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("cargo {} failed", arguments.join(" ")).into())
    }
}
