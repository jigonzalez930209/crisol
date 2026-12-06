#![allow(missing_docs)]

use crisol_circuit::grid::{CatalogFilter, catalog_categories, default_catalog, filter_catalog, grid_row_status};
use crisol_circuit::parser::parse_boukamp;

#[test]
fn default_catalog_entries_all_parse_and_validate() {
    let items = default_catalog();
    assert!(items.len() >= 10);
    for item in &items {
        assert!(
            parse_boukamp(&item.dsl).is_ok(),
            "{}: failed to parse {}",
            item.id,
            item.dsl
        );
        let status = grid_row_status(&item.dsl, false);
        assert!(
            !status.parse_error && !status.has_errors,
            "{}: unexpected validation error",
            item.id
        );
    }

    let cats = catalog_categories(&items);
    assert!(cats.iter().any(|c| c == "Electrochemistry"));
    assert!(cats.iter().any(|c| c == "Diffusion"));

    let randles = filter_catalog(
        &items,
        &CatalogFilter {
            query: "randles".to_owned(),
            category: None,
        },
    );
    assert!(randles.len() >= 2);
}

#[cfg(feature = "egui")]
#[test]
fn grid_view_renders_and_loads_selected_circuit() {
    use crisol_circuit::ui::{CircuitEditorUi, EditorPreset};
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    let mut harness = Harness::builder()
        .with_size(egui::vec2(1000.0, 700.0))
        .with_pixels_per_point(1.0)
        .build_ui_state(
            |ui, app: &mut CircuitEditorUi| {
                app.show(ui);
            },
            CircuitEditorUi::new(EditorPreset::Extended, Some("R0")),
        );
    harness.state_mut().grid_view_open = true;
    harness.run();

    // Click the "Cole-Cole" card's button or label if visible, or filter to "Cole-Cole" first.
    harness.state_mut().grid_state.filter.query = "Cole-Cole".to_owned();
    harness.run();

    harness.get_by_label("Load Circuit").click();
    harness.run();

    assert!(!harness.state().grid_view_open);
    assert!(harness.state().editor.value().contains("CC1"));
}
