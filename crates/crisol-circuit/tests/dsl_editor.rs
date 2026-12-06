#![allow(missing_docs)]

use crisol_circuit::domain::ElementKind;
use crisol_circuit::dsl_editor::{
    CompletionContextKind, EquationChip, HighlightKind, apply_completion, build_equation_chips, compute_completions,
    detect_completion_context, highlight_dsl,
};
use crisol_circuit::parser::parse_boukamp;

#[test]
fn completion_context_and_apply_work_for_series_and_parallel() {
    let ctx = detect_completion_context("R0-", 3);
    assert_eq!(ctx.kind, CompletionContextKind::SeriesElement);
    let items = compute_completions("R0-", 3, None);
    assert_eq!(items.len(), ElementKind::ALL.len());

    let prefix_ctx = detect_completion_context("R0-W", 4);
    assert_eq!(prefix_ctx.kind, CompletionContextKind::ElementPrefix);
    assert_eq!(prefix_ctx.partial.as_deref(), Some("W"));
    let prefix_items = compute_completions("R0-W", 4, None);
    assert!(prefix_items.iter().all(|i| i.insert_text.starts_with('W')));
    assert!(prefix_items.len() >= 3);

    if let Some(first) = prefix_items.first() {
        let (next, cursor) = apply_completion("R0-W", first);
        assert!(next.starts_with("R0-W"));
        assert!(cursor <= next.len());
    }

    let after = detect_completion_context("R0{10}", 6);
    assert_eq!(after.kind, CompletionContextKind::AfterElement);
    let ops = compute_completions("R0{10}", 6, None);
    assert_eq!(ops.len(), 2);

    let par = detect_completion_context("R0-p(", 5);
    assert_eq!(par.kind, CompletionContextKind::ParallelElement);

    let param = detect_completion_context("R0{10", 5);
    assert_eq!(param.kind, CompletionContextKind::ParamBlock);
}

#[test]
fn highlight_dsl_produces_expected_token_kinds() {
    let spans = highlight_dsl("R0{10}-p(C1{1e-5},W2)");
    assert!(spans.iter().any(|s| s.kind == HighlightKind::Element));
    assert!(spans.iter().any(|s| s.kind == HighlightKind::ElementId));
    assert!(spans.iter().any(|s| s.kind == HighlightKind::Number));
    assert!(spans.iter().any(|s| s.kind == HighlightKind::Operator));
    assert!(spans.iter().any(|s| s.kind == HighlightKind::Parallel));
    assert!(spans.iter().any(|s| s.kind == HighlightKind::ParamDelimiter));
    assert!(spans.iter().any(|s| s.kind == HighlightKind::Punctuation));

    let err_spans = highlight_dsl("@bad");
    assert_eq!(err_spans.len(), 1);
    assert_eq!(err_spans.first().map(|s| s.kind), Some(HighlightKind::Error));
}

#[test]
fn find_element_dsl_span_locates_elements_with_and_without_params() {
    use crisol_circuit::dsl_editor::find_element_dsl_span;

    let dsl = "R0{10}-p(R1{100},C1{1e-5})-W2";
    let r1 = find_element_dsl_span(dsl, "R1");
    assert_eq!(r1.and_then(|(s, e)| dsl.get(s..e)), Some("R1{100}"));

    let c1 = find_element_dsl_span(dsl, "C1");
    assert_eq!(c1.and_then(|(s, e)| dsl.get(s..e)), Some("C1{1e-5}"));

    let w2 = find_element_dsl_span(dsl, "W2");
    assert_eq!(w2.and_then(|(s, e)| dsl.get(s..e)), Some("W2"));

    assert_eq!(find_element_dsl_span(dsl, "L9"), None);
}

#[test]
fn equation_chips_flatten_nested_ast() {
    let Ok(ast) = parse_boukamp("R0{10}-p(R1{100},C1{1e-5})") else {
        unreachable!("valid DSL");
    };
    let chips = build_equation_chips(&ast);
    assert_eq!(chips.len(), 7);
    assert!(matches!(chips.first(), Some(EquationChip::Element { id, .. }) if id == "R0"));
    assert_eq!(chips.get(1), Some(&EquationChip::SeriesOp));
    assert_eq!(chips.get(2), Some(&EquationChip::ParallelOpen));
    assert_eq!(chips.get(4), Some(&EquationChip::ParallelComma));
    assert_eq!(chips.get(6), Some(&EquationChip::ParallelClose));
}

#[cfg(feature = "egui")]
#[test]
fn dsl_editor_renders_text_and_chips_modes() {
    use crisol_circuit::ui::{CircuitEditorUi, DslEditorMode, EditorPreset};
    use egui_kittest::Harness;

    let mut harness = Harness::builder()
        .with_size(egui::vec2(1000.0, 650.0))
        .with_pixels_per_point(1.0)
        .build_ui_state(
            |ui, app: &mut CircuitEditorUi| {
                app.show(ui);
            },
            CircuitEditorUi::new(EditorPreset::Extended, Some("R0{10}-p(R1{100},C1{1e-5})")),
        );
    harness.run();

    harness.state_mut().dsl_editor.mode = DslEditorMode::EquationChips;
    harness.run();
    assert_eq!(harness.state().editor.element_ids(), vec!["R0", "R1", "C1"]);
}
