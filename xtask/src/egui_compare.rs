//! `cargo xtask egui-compare <base revision>`: what an egui upgrade changes.
//!
//! Builds the documentation scenes twice, from the base revision and from the working
//! tree, each with its own `Cargo.lock`. Both builds draw every scene and time its frames
//! on the software renderer. The committed snapshot references are never read or written.
//!
//! It fails when a pixel changes or when a frame gets slower by more than [`LIMIT`] twice.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::util;

const DRIVER: &str = "examples/egui_compare.rs";
/// A frame may take this much longer before it counts as slower.
const LIMIT: f64 = 1.10;
/// Differences below this many microseconds are timer noise, whatever their ratio.
const FLOOR: f64 = 20.0;
const ROUNDS: usize = 5;
/// The same renderer as `cargo xtask pixels`; see `.cargo/config.toml` for `WGPU_DEBUG`.
const ENVIRONMENT: [(&str, &str); 2] = [
    ("VK_ICD_FILENAMES", "/usr/share/vulkan/icd.d/lvp_icd.json"),
    ("WGPU_DEBUG", "0"),
];

/// Microseconds of each `scene (update|paint)`: every round, and their median.
type Rounds = BTreeMap<String, Vec<f64>>;
type Times = BTreeMap<String, f64>;

struct Side {
    egui: String,
    binary: PathBuf,
    images: PathBuf,
}

#[derive(Debug, PartialEq)]
enum Change {
    OnlyInBase,
    OnlyInNew,
    Size,
    Pixels { count: usize, strongest: u8 },
}

pub fn run(revision: &str) -> Result<(), Box<dyn Error>> {
    let root = util::root().canonicalize()?;
    let output = root.join("target/egui-compare");
    let commit = util::capture("git", &["rev-parse", "--verify", &format!("{revision}^{{commit}}")])
        .ok_or_else(|| format!("egui-compare: `{revision}` is not a revision"))?;
    let tree = output.join("base-tree");
    remove_tree(&root, &tree)?;
    for name in ["base", "new"] {
        let directory = output.join(name);
        if directory.exists() {
            fs::remove_dir_all(directory)?;
        }
    }
    fs::create_dir_all(&output)?;

    let path = tree.to_string_lossy().into_owned();
    util::run_in(
        &root,
        "git",
        &["worktree", "add", "--detach", &path, commit.trim()],
        &[],
    )?;
    // Built one after the other: two release builds at once can exhaust the memory.
    let sides = fs::copy(root.join(DRIVER), tree.join(DRIVER))
        .map_err(Into::into)
        .and_then(|_| build(&tree, &output, "base"))
        .and_then(|base| Ok((base, build(&root, &output, "new")?)));
    remove_tree(&root, &tree)?;
    let (base, new) = sides?;
    println!(
        "egui-compare: egui {} ({revision}) against egui {}",
        base.egui, new.egui
    );

    println!("egui-compare: drawing the scenes with both versions");
    let draw = |side: &Side| {
        drive(side, &["render", &side.images.to_string_lossy()])
            .map(drop)
            .map_err(|error| error.to_string())
    };
    std::thread::scope(|scope| {
        let other = scope.spawn(|| draw(&base));
        draw(&new)?;
        other
            .join()
            .unwrap_or_else(|_| Err("egui-compare: the base thread stopped".to_owned()))
    })?;
    let (total, changes) = compare_images(&base.images, &new.images)?;

    let (before, after) = measure(&base, &new, &[])?;
    let suspects = slower(&before, &after);
    let confirmed = if suspects.is_empty() {
        suspects
    } else {
        println!("egui-compare: measuring {} slower time(s) again", suspects.len());
        let scenes: BTreeSet<&str> = suspects.iter().filter_map(|key| key.split(' ').next()).collect();
        let (before, after) = measure(&base, &new, &scenes.into_iter().collect::<Vec<_>>())?;
        let again = slower(&before, &after);
        suspects.into_iter().filter(|key| again.contains(key)).collect()
    };

    let report = output.join("report.html");
    fs::write(
        &report,
        html(&base, &new, revision, total, &changes, &before, &after, &confirmed),
    )?;
    println!("egui-compare: {total} images, {} changed", changes.len());
    for (name, change) in &changes {
        println!("  {name}: {}", describe(change));
    }
    println!("egui-compare: {} times, {} slower", before.len(), confirmed.len());
    for key in &confirmed {
        println!("  {key}: {:.0} µs -> {:.0} µs", before[key], after[key]);
    }
    println!("egui-compare: report in {}", report.display());
    if changes.is_empty() && confirmed.is_empty() {
        println!("egui-compare: PASS");
        Ok(())
    } else {
        Err("egui-compare: review the changes in the report".into())
    }
}

/// Remove the base checkout, also one that an interrupted run left behind.
fn remove_tree(root: &Path, tree: &Path) -> Result<(), Box<dyn Error>> {
    if tree.exists() {
        let path = tree.to_string_lossy();
        util::run_in(root, "git", &["worktree", "remove", "--force", &path], &[])?;
    }
    util::run_in(root, "git", &["worktree", "prune"], &[])
}

fn build(tree: &Path, output: &Path, name: &str) -> Result<Side, Box<dyn Error>> {
    // Never share this directory between the trees: cargo gives a crate the same name in
    // both, takes the base build for a fresh one, and the base is compared with itself.
    let target = output.join(format!("build-{name}"));
    util::run_in(
        tree,
        "cargo",
        &[
            "build",
            "--release",
            "--locked",
            "--example",
            "egui_compare",
            "--target-dir",
            &target.to_string_lossy(),
        ],
        &[],
    )?;
    let binary = output.join(format!("driver-{name}"));
    fs::copy(target.join("release/examples/egui_compare"), &binary)?;
    Ok(Side {
        egui: locked_version(&fs::read_to_string(tree.join("Cargo.lock"))?, "egui").ok_or("Cargo.lock has no egui")?,
        binary,
        images: output.join(name),
    })
}

fn locked_version(lock: &str, package: &str) -> Option<String> {
    let (_, rest) = lock.split_once(&format!("name = \"{package}\"\nversion = \""))?;
    rest.split_once('"').map(|(version, _)| version.to_owned())
}

fn drive(side: &Side, arguments: &[&str]) -> Result<String, Box<dyn Error>> {
    let output = Command::new(&side.binary)
        .args(arguments)
        .envs(ENVIRONMENT)
        .stderr(std::process::Stdio::inherit())
        .output()?;
    if !output.status.success() {
        return Err(format!("egui-compare: the egui {} driver failed", side.egui).into());
    }
    Ok(String::from_utf8(output.stdout)?)
}

/// Time both sides in alternating rounds, so a busy moment does not hit only one.
fn measure(base: &Side, new: &Side, scenes: &[&str]) -> Result<(Times, Times), Box<dyn Error>> {
    let mut arguments = vec!["time"];
    arguments.extend(scenes);
    let (mut before, mut after) = (Rounds::new(), Rounds::new());
    for round in 0..ROUNDS {
        println!("egui-compare: timing round {} of {ROUNDS}", round + 1);
        if round % 2 == 0 {
            add_round(&mut before, &drive(base, &arguments)?)?;
            add_round(&mut after, &drive(new, &arguments)?)?;
        } else {
            add_round(&mut after, &drive(new, &arguments)?)?;
            add_round(&mut before, &drive(base, &arguments)?)?;
        }
    }
    Ok((medians(before), medians(after)))
}

/// The median, not the best: a round that got the processor's boost clock is up to a third
/// faster, and only one of the sides may get it.
fn medians(rounds: Rounds) -> Times {
    let median = |mut times: Vec<f64>| {
        times.sort_by(f64::total_cmp);
        times.get(times.len() / 2).copied()
    };
    rounds
        .into_iter()
        .filter_map(|(key, times)| Some((key, median(times)?)))
        .collect()
}

fn add_round(rounds: &mut Rounds, text: &str) -> Result<(), Box<dyn Error>> {
    for line in text.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        let [scene, update, paint] = fields[..] else {
            return Err(format!("egui-compare: unexpected driver line `{line}`").into());
        };
        for (kind, value) in [("update", update), ("paint", paint)] {
            rounds
                .entry(format!("{scene} {kind}"))
                .or_default()
                .push(value.parse()?);
        }
    }
    Ok(())
}

fn slower(before: &Times, after: &Times) -> Vec<String> {
    before
        .iter()
        .filter(|(key, old)| {
            after
                .get(*key)
                .is_some_and(|new| *new > *old * LIMIT && new - *old > FLOOR)
        })
        .map(|(key, _)| key.clone())
        .collect()
}

/// The number of images on either side, and those that differ.
fn compare_images(base: &Path, new: &Path) -> Result<(usize, BTreeMap<String, Change>), Box<dyn Error>> {
    let names = |directory: &Path| -> Result<BTreeSet<String>, Box<dyn Error>> {
        Ok(util::files_with_extension(directory, "png")?
            .iter()
            .map(|file| util::relative(directory, file))
            .collect())
    };
    let (old, now) = (names(base)?, names(new)?);
    let mut changes = BTreeMap::new();
    let all: BTreeSet<&String> = old.union(&now).collect();
    for name in &all {
        let change = if !now.contains(*name) {
            Some(Change::OnlyInBase)
        } else if !old.contains(*name) {
            Some(Change::OnlyInNew)
        } else {
            compare_pixels(&decode(&base.join(name))?, &decode(&new.join(name))?)
        };
        if let Some(change) = change {
            changes.insert((*name).clone(), change);
        }
    }
    if all.is_empty() {
        return Err("egui-compare: the drivers drew nothing".into());
    }
    Ok((all.len(), changes))
}

type Image = (u32, u32, Vec<u8>);

/// Width, height, and RGBA bytes.
fn decode(path: &Path) -> Result<Image, Box<dyn Error>> {
    let mut reader = png::Decoder::new(std::io::BufReader::new(fs::File::open(path)?)).read_info()?;
    let mut pixels = vec![0; reader.output_buffer_size().ok_or("image too large")?];
    let info = reader.next_frame(&mut pixels)?;
    if (info.color_type, info.bit_depth) != (png::ColorType::Rgba, png::BitDepth::Eight) {
        return Err(format!("{} is not 8-bit RGBA", path.display()).into());
    }
    pixels.truncate(info.buffer_size());
    Ok((info.width, info.height, pixels))
}

fn compare_pixels(old: &Image, new: &Image) -> Option<Change> {
    if (old.0, old.1) != (new.0, new.1) {
        return Some(Change::Size);
    }
    let (mut count, mut strongest) = (0, 0);
    for (a, b) in old.2.chunks_exact(4).zip(new.2.chunks_exact(4)) {
        let difference = a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0);
        count += usize::from(difference > 0);
        strongest = strongest.max(difference);
    }
    (count > 0).then_some(Change::Pixels { count, strongest })
}

fn describe(change: &Change) -> String {
    match change {
        Change::OnlyInBase => "only in the base".to_owned(),
        Change::OnlyInNew => "only in the new version".to_owned(),
        Change::Size => "the size changed".to_owned(),
        Change::Pixels { count, strongest } => format!("{count} pixels, up to {strongest}/255"),
    }
}

#[allow(clippy::too_many_arguments)]
fn html(
    base: &Side,
    new: &Side,
    revision: &str,
    total: usize,
    changes: &BTreeMap<String, Change>,
    before: &Times,
    after: &Times,
    confirmed: &[String],
) -> String {
    let revision = revision.replace('&', "&amp;").replace('<', "&lt;");
    let mut page = format!(
        "<!doctype html><html lang=en><meta charset=utf-8><title>egui {old} → {now}</title><style>\
         body{{font:15px system-ui;margin:2rem;color-scheme:light dark}}td,th{{padding:.2rem .8rem;text-align:right}}\
         td:first-child,th:first-child{{text-align:left}}.slow{{color:#d1242f;font-weight:600}}\
         .row{{display:grid;grid-template-columns:repeat(3,1fr);gap:1rem}}img{{width:100%;display:block}}\
         .diff{{position:relative;isolation:isolate}}.diff img+img{{position:absolute;inset:0;mix-blend-mode:difference}}\
         .diff{{filter:brightness(4)}}</style>\
         <h1>egui {old} → {now}</h1><p>Base: <code>{revision}</code>. {total} images, {} changed. {} times, {} slower.</p>",
        changes.len(),
        before.len(),
        confirmed.len(),
        old = base.egui,
        now = new.egui,
    );
    if !changes.is_empty() {
        page.push_str("<h2>Changed images</h2><p>Base, new, and their difference (four times brighter).</p>");
    }
    for (name, change) in changes {
        let _ = write!(page, "<h3>{name}</h3><p>{}</p><div class=row>", describe(change));
        let old = format!("<img alt=\"base\" src=\"base/{name}\">");
        let now = format!("<img alt=\"new\" src=\"new/{name}\">");
        let _ = match change {
            Change::OnlyInBase => write!(page, "{old}"),
            Change::OnlyInNew => write!(page, "{now}"),
            Change::Size => write!(page, "{old}{now}"),
            Change::Pixels { .. } => write!(page, "{old}{now}<div class=diff>{old}{now}</div>"),
        };
        page.push_str("</div>");
    }
    page.push_str(
        "<h2>Frame times</h2><p>Median of the rounds, software renderer. Update runs the interface; paint \
         tessellates and draws it.</p><table><tr><th>Scene<th>Base µs<th>New µs<th>Change</tr>",
    );
    for (key, old) in before {
        let Some(now) = after.get(key) else { continue };
        let class = if confirmed.contains(key) { " class=slow" } else { "" };
        let change = (now / old - 1.0) * 100.0;
        let _ = write!(
            page,
            "<tr{class}><td>{key}<td>{old:.0}<td>{now:.0}<td>{change:+.1} %</tr>"
        );
    }
    page.push_str("</table></html>");
    page
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pixels_are_compared_exactly() {
        let old = (2, 1, vec![0, 0, 0, 255, 9, 9, 9, 255]);
        assert_eq!(compare_pixels(&old, &old), None);
        let new = (2, 1, vec![0, 0, 0, 255, 9, 12, 9, 255]);
        let change = Change::Pixels { count: 1, strongest: 3 };
        assert_eq!(compare_pixels(&old, &new), Some(change));
        assert_eq!(compare_pixels(&old, &(1, 2, old.2.clone())), Some(Change::Size));
    }

    #[test]
    fn slower_needs_the_ratio_and_the_floor() {
        let times = |a, b, c| Times::from([("a".to_owned(), a), ("b".to_owned(), b), ("c".to_owned(), c)]);
        // a: +12 %; b: +50 % but 5 µs; c: +9 %.
        let found = slower(&times(1000.0, 10.0, 1000.0), &times(1120.0, 15.0, 1090.0));
        assert_eq!(found, ["a"]);
    }

    #[test]
    fn one_fast_round_does_not_change_the_time() -> Result<(), Box<dyn Error>> {
        let mut rounds = Rounds::new();
        for line in ["plot\t270.0\t900.0\n", "plot\t201.0\t910.0\n", "plot\t272.0\t905.0\n"] {
            add_round(&mut rounds, line)?;
        }
        assert!(add_round(&mut rounds, "plot 1").is_err());
        let times = medians(rounds);
        assert_eq!(times.get("plot update"), Some(&270.0));
        assert_eq!(times.get("plot paint"), Some(&905.0));
        Ok(())
    }

    #[test]
    fn the_locked_version_is_that_of_the_exact_package() {
        let lock = "name = \"egui-wgpu\"\nversion = \"1.0.0\"\n\nname = \"egui\"\nversion = \"0.38.1\"\n";
        assert_eq!(locked_version(lock, "egui").as_deref(), Some("0.38.1"));
    }
}
