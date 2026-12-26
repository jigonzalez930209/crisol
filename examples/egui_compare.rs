//! The driver of `cargo xtask egui-compare`: draws the documentation scenes, or times
//! their frames.
//!
//! The task copies this file into the base revision, so one program runs against both
//! egui versions. Keep it on API that both have, and keep it free of comparisons: those
//! live in `xtask/src/egui_compare.rs`.
//!
//! ```bash
//! egui_compare render <directory>   # one PNG for every scene, theme, and scale
//! egui_compare time [scene…]        # `scene<TAB>update µs<TAB>paint µs`
//! ```

#[path = "scenes/scenes.rs"]
mod scenes;

use std::error::Error;
use std::path::Path;
use std::time::{Duration, Instant};

use crisol::{ThemeId, egui};
use egui_kittest::Harness;
use scenes::{Params, SCENES, STYLES, SceneApp};

const SIZE: egui::Vec2 = egui::vec2(1000.0, 700.0);
/// Frames until a scene is still; the live ones fill their window with data.
const SETTLE: usize = 30;
const UPDATES: usize = 60;
const PAINTS: usize = 8;

fn main() -> Result<(), Box<dyn Error>> {
    let mut arguments = std::env::args().skip(1);
    match arguments.next().as_deref() {
        Some("render") => render(Path::new(&arguments.next().ok_or("render needs a directory")?)),
        Some("time") => time(&arguments.collect::<Vec<_>>()),
        _ => Err("use `render <directory>` or `time [scene…]`; see `cargo xtask egui-compare`".into()),
    }
}

fn harness<'a>(scene: &str, style: &str, theme: ThemeId, scale: f32) -> Harness<'a, SceneApp> {
    let params = Params {
        scene: scene.to_owned(),
        theme,
        style: style.to_owned(),
        ..Params::default()
    };
    let mut harness = Harness::builder()
        .with_size(SIZE)
        .with_pixels_per_point(scale)
        .with_step_dt(1.0 / 60.0)
        .with_max_steps(400)
        .build_ui_state(|ui, app: &mut SceneApp| app.frame(ui), SceneApp::new(params));
    harness.run_steps(SETTLE);
    harness
}

fn render(directory: &Path) -> Result<(), Box<dyn Error>> {
    std::fs::create_dir_all(directory)?;
    let scenes = SCENES.iter().map(|scene| (*scene, "default"));
    // Every other style preset, on the scene that shows all the controls.
    let styles = STYLES.iter().skip(1).map(|style| ("components", *style));
    for (scene, style) in scenes.chain(styles) {
        for (theme_name, theme) in [("light", ThemeId::GithubLight), ("dark", ThemeId::GithubDark)] {
            for scale in [1_u8, 2] {
                let image = harness(scene, style, theme, f32::from(scale)).render()?;
                image.save(directory.join(format!("{scene}-{style}-{theme_name}@{scale}x.png")))?;
            }
        }
    }
    Ok(())
}

fn time(only: &[String]) -> Result<(), Box<dyn Error>> {
    for scene in SCENES {
        if !only.is_empty() && !only.iter().any(|name| name == scene) {
            continue;
        }
        let mut harness = harness(scene, "default", ThemeId::GithubDark, 1.0);
        harness.render()?;
        let update = median(UPDATES, || {
            let start = Instant::now();
            harness.step();
            Ok(start.elapsed())
        })?;
        let paint = median(PAINTS, || {
            // The harness keeps the image of the last frame; only a new frame is painted.
            harness.step();
            let start = Instant::now();
            harness.render()?;
            Ok(start.elapsed())
        })?;
        println!("{scene}\t{update:.1}\t{paint:.1}");
    }
    Ok(())
}

/// The median of `count` times, in microseconds.
fn median(count: usize, mut run: impl FnMut() -> Result<Duration, String>) -> Result<f64, Box<dyn Error>> {
    let mut times = (0..count).map(|_| run()).collect::<Result<Vec<_>, _>>()?;
    times.sort();
    Ok(times.get(count / 2).map_or(0.0, |time| time.as_secs_f64() * 1e6))
}
