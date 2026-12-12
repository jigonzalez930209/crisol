//! A structure drawn in 2D and built in 3D side by side.
//!
//! Run with `cargo run -p crisol-chem2d --example studio`. Draw on the left and the model
//! is shaped on the right; edit on the right and the drawing follows.

use std::sync::Arc;

use crisol_chem2d::{Chem2dEditor, ChemDocument, DocumentId, LinkUpdate, StructureLink};
use crisol_mol3d::Mol3dBuilder;
use crisol_sciform::SciForm;
use eframe::egui;

/// Samples per pixel of the window: smooth edges for everything egui paints.
const MULTISAMPLING: u16 = 4;

fn main() -> eframe::Result {
    let engine = SciForm::default();
    let mut editor = Chem2dEditor::new(ChemDocument::new(DocumentId::new(1), "structure"));
    // Alanine, to start with something that has a hand.
    if let Err(error) = editor.insert_smiles("C[C@H](N)C(=O)O", [0.0, 0.0]) {
        return Err(eframe::Error::AppCreation(Box::new(error)));
    }
    let mut builder = Mol3dBuilder::new(Default::default()).with_engine(Arc::new(engine));
    builder.view.style.show_axes = false;
    let app = Studio {
        editor,
        builder,
        link: StructureLink::new(),
        engine,
        smiles: String::new(),
        fit: true,
        error: None,
    };
    eframe::run_native(
        "crisol studio",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default().with_inner_size([1280.0, 720.0]),
            // Four samples per pixel smooth the edges of the painted atoms and bonds.
            multisampling: MULTISAMPLING,
            renderer: eframe::Renderer::Wgpu,
            ..Default::default()
        },
        Box::new(move |cc| {
            let mut app = app;
            // The 3D model is ray-traced on the GPU when wgpu is up.
            crisol_mol3d::gpu::enable(&mut app.builder.view, cc.wgpu_render_state.as_ref(), MULTISAMPLING);
            Ok(Box::new(app))
        }),
    )
}

struct Studio {
    editor: Chem2dEditor,
    builder: Mol3dBuilder,
    link: StructureLink,
    engine: SciForm,
    smiles: String,
    /// Frame the next model shown.
    fit: bool,
    error: Option<String>,
}

impl eframe::App for Studio {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        match self.link.sync(
            &mut self.editor,
            self.builder.molecule(),
            self.builder.revision(),
            &self.engine,
        ) {
            Ok(LinkUpdate::Model(model)) => {
                self.builder.set_molecule(model);
                self.link.model_shown(self.builder.revision());
                self.error = None;
            }
            Ok(_) => {}
            Err(error) => self.error = Some(error.to_string()),
        }
        let half = ui.available_width() / 2.0;
        egui::Panel::left("drawing").exact_size(half).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label("SMILES");
                let entered = ui.text_edit_singleline(&mut self.smiles).lost_focus()
                    && ui.input(|input| input.key_pressed(egui::Key::Enter));
                if entered && self.editor.insert_smiles(&self.smiles, [0.0, 0.0]).is_err() {
                    self.error = Some(format!("cannot read {}", self.smiles));
                }
                if let Some(error) = &self.error {
                    ui.colored_label(ui.visuals().error_fg_color, error);
                }
            });
            self.editor.show(ui);
        });
        egui::CentralPanel::default().show(ui, |ui| {
            self.builder.toolbar(ui);
            let shown = self.builder.show(ui);
            if self.fit && !self.builder.molecule().atoms.is_empty() {
                self.builder.view.fit(shown.response.rect);
                self.fit = false;
                ui.ctx().request_repaint();
            }
        });
    }
}
