//! Pixel parity tests comparing the egui canvas against Chrome oracle screenshots.
#![cfg(feature = "egui")]
#![allow(missing_docs, clippy::expect_used)]

use std::path::Path;

use crisol_circuit::editor::{CircuitEditor, EditorOptions};
use crisol_circuit::layout::build_layout;
use crisol_circuit::render::{ThemeMode, ViewportController};
use crisol_circuit::ui::{CanvasRenderOptions, UiPalette, drawn_bounds, paint_circuit_canvas};
use egui_kittest::Harness;
use serde::Deserialize;

#[derive(Deserialize)]
struct Scenario {
    name: String,
    theme: String,
    width: u32,
    height: u32,
    dsl: String,
    #[serde(default)]
    actions: Vec<ScenarioAction>,
}

#[derive(Deserialize)]
struct ScenarioAction {
    click: Option<String>,
    wheel: Option<f64>,
    x: Option<f64>,
    y: Option<f64>,
}

/// The most common pixel.
fn background(image: &image::RgbaImage) -> image::Rgba<u8> {
    let mut counts = std::collections::HashMap::new();
    for pixel in image.pixels() {
        *counts.entry(*pixel).or_insert(0_usize) += 1;
    }
    let most = counts.into_iter().max_by_key(|(_, count)| *count);
    most.expect("an image").0
}

fn rmse_rgb(a: &image::RgbaImage, b: &image::RgbaImage) -> f64 {
    let mut sum_sq = 0.0_f64;
    let count = (a.width() as f64) * (a.height() as f64) * 3.0;
    for (pa, pb) in a.pixels().zip(b.pixels()) {
        for (&ca, &cb) in pa.0.iter().take(3).zip(pb.0.iter().take(3)) {
            let da = f64::from(ca) / 255.0;
            let db = f64::from(cb) / 255.0;
            let diff = da - db;
            sum_sq += diff * diff;
        }
    }
    (sum_sq / count.max(1.0)).sqrt()
}

#[test]
fn canvas_matches_chrome_pixel_oracle_scenarios() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let scenarios_path = manifest_dir.join("parity/pixels/scenarios.json");
    let scenarios_json = std::fs::read_to_string(&scenarios_path).expect("read scenarios.json");
    let scenarios: Vec<Scenario> = serde_json::from_str(&scenarios_json).expect("parse scenarios.json");

    assert_eq!(scenarios.len(), 6);

    for scenario in scenarios {
        let mut editor = CircuitEditor::new(Default::default());
        editor.mount(&EditorOptions {
            initial_dsl: Some(scenario.dsl.clone()),
            width: Some(f64::from(scenario.width)),
            height: Some(f64::from(scenario.height)),
            ..EditorOptions::default()
        });
        let mut show_params = false;
        if scenario.name.contains("params") || scenario.dsl.contains('{') {
            show_params = true;
        }
        editor.set_show_params(show_params);

        let graph = build_layout(editor.ast());
        let bounds = drawn_bounds(&graph, show_params);
        let mut vc = ViewportController::new(editor.viewport());
        vc.resize(f64::from(scenario.width), f64::from(scenario.height));
        vc.zoom_to_fit(bounds, f64::from(scenario.width), f64::from(scenario.height), 40.0);
        editor.set_viewport(vc.state());

        for action in &scenario.actions {
            if let Some(target) = &action.click {
                editor.select(target);
            }
            if let Some(delta_y) = action.wheel {
                let mut vc = ViewportController::new(editor.viewport());
                // The wheel step of the reference editor, and of `CircuitEditorUi`.
                let factor = if delta_y < 0.0 { 1.08 } else { 1.0 / 1.08 };
                vc.zoom(factor, action.x.unwrap_or(0.0), action.y.unwrap_or(0.0));
                editor.set_viewport(vc.state());
            }
        }

        let theme_mode = if scenario.theme == "dark" {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        };
        let options = CanvasRenderOptions {
            theme_mode,
            show_params,
            show_grid: true,
            // The stubs at open junctions are ours; the reference has none.
            interactive: false,
            ..CanvasRenderOptions::default()
        };

        let bg_color = UiPalette::for_mode(theme_mode).bg;
        let mut harness = Harness::builder()
            .with_size(egui::vec2(scenario.width as f32, scenario.height as f32))
            .with_pixels_per_point(1.0)
            .with_context_setup(move |ctx| {
                ctx.all_styles_mut(|s| {
                    s.spacing.window_margin = egui::Margin::ZERO;
                    s.visuals.panel_fill = bg_color;
                });
            })
            .build_ui(|ui| {
                // The whole window: the harness leaves a margin around `ui`.
                let window = ui.ctx().content_rect();
                let mut whole = ui.new_child(egui::UiBuilder::new().max_rect(window));
                whole.set_clip_rect(window);
                paint_circuit_canvas(&mut whole, &editor, &options);
            });
        harness.run();

        let rendered = harness.render().expect("render egui frame");
        let oracle_path = manifest_dir
            .join("tests/fixtures/pixels")
            .join(format!("{}.png", scenario.name));
        let oracle = image::open(&oracle_path).expect("open oracle png").to_rgba8();

        assert_eq!(
            rendered.dimensions(),
            oracle.dimensions(),
            "{}: dimension mismatch",
            scenario.name
        );

        let bg_rendered = background(&rendered);
        let bg_oracle = background(&oracle);
        for (c, (&cr, &co)) in bg_rendered.0.iter().take(3).zip(bg_oracle.0.iter().take(3)).enumerate() {
            let diff = (i16::from(cr) - i16::from(co)).abs();
            assert!(
                diff <= 4,
                "{}: background channel {c} mismatch: rendered={cr} oracle={co}",
                scenario.name,
            );
        }

        let non_bg = rendered
            .pixels()
            .filter(|p| p.0[0] != bg_rendered.0[0] || p.0[1] != bg_rendered.0[1] || p.0[2] != bg_rendered.0[2])
            .count();
        assert!(
            non_bg > 500,
            "{}: expected circuit geometry (> 500 non-bg pixels), got {non_bg}",
            scenario.name
        );

        let rmse = rmse_rgb(&rendered, &oracle);
        // What is left is the font: the reference draws Fira Code.
        assert!(rmse < 0.06, "{}: RMSE {rmse:.4} exceeded threshold", scenario.name);
    }
}
