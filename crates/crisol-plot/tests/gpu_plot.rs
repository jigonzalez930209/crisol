//! The GPU data layer renders through an actual wgpu callback.

#![cfg(feature = "gpu")]
#![allow(clippy::expect_used, clippy::unwrap_used)]

use crisol_plot::egui;
use crisol_plot::plot::{Plot, Plot3D, Plot3DState, PlotState, Renderer, Series, Series3D, set_output_format};
use egui_kittest::Harness;
use egui_kittest::wgpu::{WgpuTestRenderer, create_render_state, default_wgpu_setup};

#[test]
fn the_gpu_renderer_draws_a_line_plot() {
    let render_state = create_render_state(default_wgpu_setup(), egui_wgpu::RendererOptions::PREDICTABLE);
    assert!(set_output_format(render_state.target_format));
    let renderer = WgpuTestRenderer::from_render_state(render_state);
    let data: Vec<[f64; 2]> = (0..1_000)
        .map(|index| {
            let t = index as f64 * 0.01;
            [t, (t * 2.0).sin()]
        })
        .collect();
    let mut icons = crisol_plot::Icons::new();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(420.0, 260.0))
        .with_max_steps(4)
        .renderer(renderer)
        .build_ui_state(
            move |ui, state: &mut PlotState| {
                let _ = Plot::new("gpu")
                    .renderer(Renderer::Gpu)
                    .height(240.0)
                    .series(Series::line("gpu-line", data.as_slice()))
                    .show(ui, &mut icons, state);
            },
            PlotState::default(),
        );
    harness.run();
    let image = harness.render().expect("GPU render");
    assert!(image.width() > 0 && image.height() > 0);
}

#[test]
fn the_gpu_renderer_draws_3d_surfaces() {
    let render_state = create_render_state(default_wgpu_setup(), egui_wgpu::RendererOptions::PREDICTABLE);
    assert!(set_output_format(render_state.target_format));
    let renderer = WgpuTestRenderer::from_render_state(render_state);
    let mut icons = crisol_plot::Icons::new();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(420.0, 300.0))
        .with_max_steps(4)
        .renderer(renderer)
        .build_ui_state(
            move |ui, state: &mut Plot3DState| {
                let _ = Plot3D::new("gpu3d")
                    .renderer(Renderer::Gpu)
                    .height(280.0)
                    .series(Series3D::surface_fn(
                        "surface",
                        -1.0..=1.0,
                        -1.0..=1.0,
                        [8, 8],
                        |x, y| (x * 3.0).sin() * (y * 2.0).cos(),
                    ))
                    .show(ui, &mut icons, state);
            },
            Plot3DState::default(),
        );
    harness.run();
    let image = harness.render().expect("GPU 3D render");
    assert!(image.width() > 0 && image.height() > 0);
}

#[test]
fn the_gpu_renderer_draws_filled_series() {
    let render_state = create_render_state(default_wgpu_setup(), egui_wgpu::RendererOptions::PREDICTABLE);
    assert!(set_output_format(render_state.target_format));
    let renderer = WgpuTestRenderer::from_render_state(render_state);
    let line: Vec<[f64; 2]> = (0..80)
        .map(|index| {
            let x = f64::from(index) * 0.1;
            [x, (x * 0.8).sin() * 2.0 + 3.0]
        })
        .collect();
    let bars: Vec<[f64; 2]> = (0..8)
        .map(|index| [f64::from(index), f64::from(index % 3 + 1)])
        .collect();
    let cells: Vec<[f64; 3]> = (0..64)
        .map(|index| {
            let x = f64::from(index % 8);
            let y = f64::from(index / 8);
            [x, y, (x * 0.5 + y * 0.3).sin()]
        })
        .collect();
    let mut icons = crisol_plot::Icons::new();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(480.0, 320.0))
        .with_max_steps(4)
        .renderer(renderer)
        .build_ui_state(
            move |ui, state: &mut PlotState| {
                let _ = Plot::new("gpu-fills")
                    .renderer(Renderer::Gpu)
                    .height(300.0)
                    .series(Series::area("area", line.as_slice()))
                    .series(Series::bars("bars", bars.as_slice()))
                    .series(Series::heatmap("heat", cells.as_slice()))
                    .show(ui, &mut icons, state);
            },
            PlotState::default(),
        );
    harness.run();
    let image = harness.render().expect("GPU filled render");
    assert!(image.width() > 0 && image.height() > 0);
}
