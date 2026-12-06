//! Responsive catalog grid view with live circuit previews (`grid/circuit-grid.ts`).

use egui::{CornerRadius, RichText, Sense, Stroke, vec2};

use super::canvas::{CanvasRenderOptions, paint_circuit_canvas};
use super::palette::UiPalette;
use crate::editor::{CircuitEditor, EditorOptions};
use crate::grid::{CatalogFilter, CircuitCatalogItem, catalog_categories, default_catalog, filter_catalog};
use crate::layout::{build_layout, compute_bounds};
use crate::render::{SymbolColorMode, ThemeMode, ViewportController};

/// State for [`show_circuit_grid`].
#[derive(Clone, Debug)]
pub struct CircuitGridState {
    /// Catalog entries.
    pub items: Vec<CircuitCatalogItem>,
    /// Active search and category filter.
    pub filter: CatalogFilter,
    /// Currently highlighted catalog item ID.
    pub selected_id: Option<String>,
    /// Minimum card width in logical pixels.
    pub card_min_width: f32,
}

impl Default for CircuitGridState {
    fn default() -> Self {
        Self {
            items: default_catalog(),
            filter: CatalogFilter::default(),
            selected_id: None,
            card_min_width: 240.0,
        }
    }
}

/// Render the catalog grid view. Returns `Some(dsl)` when the user clicks a circuit card to load it.
pub fn show_circuit_grid(
    ui: &mut egui::Ui,
    state: &mut CircuitGridState,
    theme_mode: ThemeMode,
    color_mode: SymbolColorMode,
) -> Option<String> {
    let palette = UiPalette::for_mode(theme_mode);
    let mut chosen_dsl: Option<String> = None;

    egui::Frame::new()
        .fill(palette.bg)
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Circuit Catalog").strong().color(palette.text));
                ui.add(
                    egui::TextEdit::singleline(&mut state.filter.query)
                        .hint_text("Search circuits...")
                        .desired_width(220.0),
                );
                let all_selected = state.filter.category.is_none();
                if ui.selectable_label(all_selected, "All").clicked() {
                    state.filter.category = None;
                }
                for cat in catalog_categories(&state.items) {
                    let is_sel = state.filter.category.as_deref() == Some(cat.as_str());
                    if ui.selectable_label(is_sel, &cat).clicked() {
                        state.filter.category = if is_sel { None } else { Some(cat) };
                    }
                }
            });
            ui.add_space(8.0);

            let filtered: Vec<CircuitCatalogItem> = filter_catalog(&state.items, &state.filter)
                .into_iter()
                .cloned()
                .collect();

            if filtered.is_empty() {
                ui.label(RichText::new("No circuits match the current filter.").color(palette.text_muted));
                return;
            }

            let avail_w = ui.available_width().max(240.0);
            let gap = 10.0_f32;
            let cols = ((avail_w + gap) / (state.card_min_width + gap)).floor().max(1.0) as usize;
            let card_w = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32).max(180.0);

            egui::ScrollArea::vertical().show(ui, |ui| {
                for row in filtered.chunks(cols) {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for item in row {
                            if show_catalog_card(
                                ui,
                                item,
                                card_w,
                                state.selected_id.as_deref(),
                                theme_mode,
                                color_mode,
                                &palette,
                            ) {
                                state.selected_id = Some(item.id.clone());
                                chosen_dsl = Some(item.dsl.clone());
                            }
                        }
                    });
                    ui.add_space(gap);
                }
            });
        });

    chosen_dsl
}

fn show_catalog_card(
    ui: &mut egui::Ui,
    item: &CircuitCatalogItem,
    card_w: f32,
    selected_id: Option<&str>,
    theme_mode: ThemeMode,
    color_mode: SymbolColorMode,
    palette: &UiPalette,
) -> bool {
    let is_selected = selected_id == Some(item.id.as_str());
    let border = if is_selected { palette.accent } else { palette.border };
    let mut clicked = false;

    let frame = egui::Frame::new()
        .fill(palette.surface)
        .stroke(Stroke::new(if is_selected { 2.0 } else { 1.0 }, border))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(egui::Margin::same(10));

    let resp = frame
        .show(ui, |ui| {
            ui.set_width(card_w - 22.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(&item.name).strong().color(palette.text));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(&item.category).small().color(palette.text_muted));
                });
            });
            ui.add_space(4.0);

            let preview_h = 84.0_f32;
            let preview_w = (card_w - 24.0).max(120.0);
            let mut preview_editor = CircuitEditor::new(Default::default());
            preview_editor.mount(&EditorOptions {
                initial_dsl: Some(item.dsl.clone()),
                width: Some(f64::from(preview_w)),
                height: Some(f64::from(preview_h)),
                ..EditorOptions::default()
            });
            let graph = build_layout(preview_editor.ast());
            let bounds = compute_bounds(&graph);
            let mut vc = ViewportController::new(preview_editor.viewport());
            vc.resize(f64::from(preview_w), f64::from(preview_h));
            vc.zoom_to_fit(bounds, f64::from(preview_w), f64::from(preview_h), 12.0);
            preview_editor.set_viewport(vc.state());

            let options = CanvasRenderOptions {
                theme_mode,
                color_mode,
                show_grid: false,
                show_params: false,
                interactive: false,
                ..CanvasRenderOptions::default()
            };

            ui.allocate_ui(vec2(preview_w, preview_h), |ui| {
                paint_circuit_canvas(ui, &preview_editor, &options);
            });

            ui.add_space(4.0);
            ui.label(RichText::new(&item.dsl).small().monospace().color(palette.text));
            ui.label(RichText::new(&item.description).small().color(palette.text_muted));
            let elem_count = preview_editor.element_ids().len();
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{elem_count} elements"))
                        .small()
                        .color(palette.text_muted),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Load Circuit").clicked() {
                        clicked = true;
                    }
                });
            });
        })
        .response;

    if resp.interact(Sense::click()).clicked() {
        clicked = true;
    }
    clicked
}
