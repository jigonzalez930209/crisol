//! Build molecules in 3D.
//!
//! Run with `cargo run -p crisol-mol3d --features gpu --example builder3d`; without
//! `--features gpu` the atoms are drawn by the CPU painter.
//!
//! Draw: click empty space for an atom, click a hydrogen to grow, drag from an atom to
//! bond. Drag empty space to orbit, Shift-drag to pan, scroll to zoom.

use std::sync::Arc;

use crisol_mol3d::Mol3dBuilder;
use crisol_sciform::SciForm;
use eframe::egui;

/// Samples per pixel of the window: smooth edges for everything egui paints.
const MULTISAMPLING: u16 = 4;

fn main() -> eframe::Result {
    let mut builder = Mol3dBuilder::new(Default::default()).with_engine(Arc::new(SciForm::default()));
    builder.view.style.show_axes = false;
    eframe::run_native(
        "crisol builder3d",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default().with_inner_size([900.0, 640.0]),
            // Four samples per pixel smooth the edges of the painted atoms and bonds.
            multisampling: MULTISAMPLING,
            // With the `gpu` feature the atoms are ray-traced spheres and cylinders.
            #[cfg(feature = "gpu")]
            renderer: eframe::Renderer::Wgpu,
            ..Default::default()
        },
        Box::new(move |_cc| {
            #[cfg_attr(not(feature = "gpu"), allow(unused_mut))]
            let mut builder = builder;
            #[cfg(feature = "gpu")]
            crisol_mol3d::gpu::enable(&mut builder.view, _cc.wgpu_render_state.as_ref(), MULTISAMPLING);
            Ok(Box::new(App { builder }))
        }),
    )
}

struct App {
    builder: Mol3dBuilder,
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ui, |ui| {
            self.builder.toolbar(ui);
            self.builder.show(ui);
        });
    }
}
