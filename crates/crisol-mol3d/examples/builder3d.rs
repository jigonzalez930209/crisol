//! Build molecules in 3D.
//!
//! Run with `cargo run -p crisol-mol3d --example builder3d`.
//!
//! Draw: click empty space for an atom, click a hydrogen to grow, drag from an atom to
//! bond. Drag empty space to orbit, Shift-drag to pan, scroll to zoom.

use std::sync::Arc;

use crisol_mol3d::Mol3dBuilder;
use crisol_sciform::SciForm;
use eframe::egui;

fn main() -> eframe::Result {
    let mut builder = Mol3dBuilder::new(Default::default()).with_engine(Arc::new(SciForm::default()));
    builder.view.style.show_axes = false;
    eframe::run_native(
        "crisol builder3d",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default().with_inner_size([900.0, 640.0]),
            ..Default::default()
        },
        Box::new(|_cc| Ok(Box::new(App { builder }))),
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
