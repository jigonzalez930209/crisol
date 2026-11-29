//! `cargo xtask docs-check`: version audit, skill freshness, and runnable doc examples.

use std::error::Error;

use crate::util;

pub fn run() -> Result<(), Box<dyn Error>> {
    let root = util::root();
    let site = root.join("docs-site");
    util::run_in(&site, "python3", &["scripts/check-docs.py"], &[])?;
    util::run_in(&site, "python3", &["scripts/build-skill.py", "--check"], &[])?;
    util::run_in(&site, "bash", &["scripts/check-examples.sh"], &[])?;
    println!("docs-check: PASS (versions, links, examples, and skill references)");
    Ok(())
}
