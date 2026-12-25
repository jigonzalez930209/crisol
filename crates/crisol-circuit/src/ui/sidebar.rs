//! Right-hand sidebar panels: DSL editor, diagnostics, and export (`Extended` preset).

use egui::{CornerRadius, RichText, Stroke};

use super::dsl_editor::show_dsl_editor;
use super::palette::UiPalette;
use super::plugins::{CircuitEditorUi, SidebarTab};
use crate::domain::{Severity, circuit_to_json};
use crate::export::{sanitize_dsl_filename, standalone_svg};
use crate::parser::{SerializeOptions, serialize_with};
use crate::render::{DslPreviewOptions, render_dsl_preview_svg};

/// Draw the right sidebar panel.
pub fn show_sidebar(ui: &mut egui::Ui, app: &mut CircuitEditorUi, palette: &UiPalette) {
    let frame = egui::Frame::new()
        .fill(palette.surface)
        .stroke(Stroke::new(1.0, palette.border))
        .inner_margin(egui::Margin::same(10));

    frame.show(ui, |ui| {
        ui.set_min_size(ui.available_size());
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
        ui.horizontal(|ui| {
            if app.config.plugins.dsl_panel && ui.selectable_label(app.sidebar_tab == SidebarTab::Dsl, "DSL").clicked()
            {
                app.sidebar_tab = SidebarTab::Dsl;
            }
            if app.config.plugins.diagnostics_panel {
                let diag = app.editor.validation();
                let label = if diag.issues.is_empty() {
                    "Diagnostics".to_owned()
                } else {
                    format!("Diagnostics ({})", diag.issues.len())
                };
                if ui
                    .selectable_label(app.sidebar_tab == SidebarTab::Diagnostics, label)
                    .clicked()
                {
                    app.sidebar_tab = SidebarTab::Diagnostics;
                }
            }
            if app.config.plugins.export_panel
                && ui
                    .selectable_label(app.sidebar_tab == SidebarTab::Export, "Export")
                    .clicked()
            {
                app.sidebar_tab = SidebarTab::Export;
            }
        });
        ui.separator();

        match app.sidebar_tab {
            SidebarTab::Dsl if app.config.plugins.dsl_panel => show_dsl_tab(ui, app, palette),
            SidebarTab::Diagnostics if app.config.plugins.diagnostics_panel => {
                show_diagnostics_tab(ui, app, palette);
            }
            SidebarTab::Export if app.config.plugins.export_panel => {
                show_export_tab(ui, app, palette);
            }
            _ => {
                ui.label(RichText::new("No panel enabled").color(palette.text_muted));
            }
        }
    });
}

fn show_dsl_tab(ui: &mut egui::Ui, app: &mut CircuitEditorUi, palette: &UiPalette) {
    show_dsl_editor(ui, app, palette);
}

fn show_diagnostics_tab(ui: &mut egui::Ui, app: &mut CircuitEditorUi, palette: &UiPalette) {
    let diag = app.editor.validation();
    if diag.issues.is_empty() {
        ui.label(RichText::new("No validation issues.").color(palette.ok));
        return;
    }

    egui::ScrollArea::vertical().show(ui, |ui| {
        for issue in &diag.issues {
            let (badge, color, bg) = match issue.severity {
                Severity::Error => ("ERROR", palette.error, palette.error_bg),
                Severity::Warning => ("WARN", palette.warn, palette.warn_bg),
            };
            let frame = egui::Frame::new()
                .fill(bg)
                .stroke(Stroke::new(1.0, color))
                .corner_radius(CornerRadius::same(4))
                .inner_margin(egui::Margin::same(6));
            frame.show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(badge).small().strong().color(color));
                    if let (Some(kind), Some(id)) = (&issue.element_kind, issue.element_id) {
                        let name = format!("{kind}{id}");
                        if ui.small_button(&name).clicked() {
                            app.editor.select(&name);
                        }
                    }
                });
                let msg = issue.message.replace('→', "->");
                ui.label(RichText::new(msg).small().color(palette.text));
            });
            ui.add_space(4.0);
        }
    });
}

fn show_export_tab(ui: &mut egui::Ui, app: &mut CircuitEditorUi, palette: &UiPalette) {
    let dsl = app.editor.value();
    let svg = render_dsl_preview_svg(
        &serialize_with(app.editor.ast(), SerializeOptions::with_params()),
        &DslPreviewOptions {
            theme_mode: app.config.theme_mode,
            color_mode: app.config.color_mode,
            connection_style: app.config.connection_style,
            show_params: app.config.show_params,
            ..DslPreviewOptions::default()
        },
    )
    .map(|svg| standalone_svg(&svg))
    .unwrap_or_default();
    let json = circuit_to_json(app.editor.ast(), true);

    ui.horizontal_wrapped(|ui| {
        if ui.button("Copy DSL").clicked() {
            ui.ctx().copy_text(dsl.clone());
            app.status_message = Some("Copied DSL".to_owned());
        }
        if ui.button("Copy SVG").clicked() {
            ui.ctx().copy_text(svg.clone());
            app.status_message = Some("Copied SVG".to_owned());
        }
        if ui.button("Copy JSON").clicked() {
            ui.ctx().copy_text(json.clone());
            app.status_message = Some("Copied JSON".to_owned());
        }
    });

    ui.horizontal_wrapped(|ui| {
        if ui.button("Download SVG").clicked() {
            let filename = sanitize_dsl_filename(&dsl, "svg");
            app.trigger_export(&filename, svg.as_bytes());
        }
        #[cfg(feature = "png")]
        if ui.button("Download PNG").clicked() {
            let filename = sanitize_dsl_filename(&dsl, "png");
            match crate::export::render_circuit_png(&svg, 2.0) {
                Ok(png_bytes) => app.trigger_export(&filename, &png_bytes),
                Err(err) => app.status_message = Some(format!("PNG error: {err}")),
            }
        }
    });

    if let Some(msg) = &app.status_message {
        ui.label(RichText::new(msg).small().color(palette.ok));
    }

    ui.separator();
    ui.label(RichText::new("DSL").small().strong().color(palette.text_muted));
    let mut dsl_ro = dsl;
    ui.add(
        egui::TextEdit::multiline(&mut dsl_ro)
            .hint_text("DSL export")
            .font(egui::TextStyle::Monospace)
            .desired_rows(2)
            .desired_width(f32::INFINITY),
    );
    ui.label(RichText::new("SVG").small().strong().color(palette.text_muted));
    let mut svg_ro = svg;
    egui::ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
        ui.add(
            egui::TextEdit::multiline(&mut svg_ro)
                .hint_text("SVG export")
                .font(egui::TextStyle::Monospace)
                .desired_rows(6)
                .desired_width(f32::INFINITY),
        );
    });
}
