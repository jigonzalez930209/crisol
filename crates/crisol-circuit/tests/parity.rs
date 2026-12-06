//! Byte-for-byte parity with the reference TypeScript library (velo-circuit).
//!
//! `tests/fixtures/parity.json.gz` is produced by `parity/generate.mjs` from the reference
//! build. Every case runs through the same public functions here; values compare as
//! normalised JSON, SVG text compares exactly (or by FNV-1a hash for the bulk corpus).

#![allow(clippy::expect_used, clippy::indexing_slicing, clippy::panic)]

use std::collections::HashSet;
use std::io::Read;

use crisol_circuit::domain::{
    CircuitNode, EditableGraph, NodeContent, ValidationIssue, circuit_from_json, circuit_to_json,
};
use crisol_circuit::export::{DownloadCircuitSvgOptions, build_download_circuit_svg, sanitize_dsl_filename};
use crisol_circuit::js;
use crisol_circuit::layout::{LayoutOptions, build_layout, build_layout_with, compute_bounds};
use crisol_circuit::parser::{
    CircuitParserAdapter, ElementRegistry, LintResult, ParamFormat, SerializeOptions, StrictOptions, ValidateOptions,
    apply_strict_mode, build_ast_diagnostics, element_kind_physical_bounds, invalid_parameter_reason,
    lint_dsl_document, parameter_count, parse_boukamp, resolve_circuit_params, serialize, serialize_with, tokenize,
    validate, validate_with,
};
use crisol_circuit::render::{
    ConnectionStyle, DslPreviewOptions, InfiniteGridOptions, InteractionOverlay, OverlayKind, RenderOptions,
    RenderTheme, SvgLength, SvgRenderOptions, SymbolColorMode, ThemeCssOptions, ThemeMode, ViewportController,
    build_editor_svg_shell, build_element_stroke_css, build_infinite_grid_layer, build_junction_dot,
    build_parallel_symbol, build_preview_theme_css, build_series_symbol, build_svg_element_symbol, build_theme_css,
    collect_invalid_element_ids, export_svg_with_styles, render_circuit, render_circuit_ex, render_dsl_preview_svg,
    render_dsl_to_svg, zoom_level_label,
};
use crisol_circuit::{ElementKind, domain::ViewportState};
use serde_json::{Value, json};

fn load() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/parity.json.gz");
    let file = std::fs::File::open(path).expect("fixture");
    let mut text = String::new();
    flate2::read::GzDecoder::new(file)
        .read_to_string(&mut text)
        .expect("gzip");
    serde_json::from_str(&text).expect("json")
}

/// Numbers as f64; the generator's `{ "$num": "NaN" }` as null (what serde_json writes).
fn norm(value: &Value) -> Value {
    match value {
        Value::Number(n) => json!(n.as_f64()),
        Value::Array(items) => Value::Array(items.iter().map(norm).collect()),
        Value::Object(map) if map.contains_key("$num") => Value::Null,
        Value::Object(map) => Value::Object(map.iter().map(|(k, v)| (k.clone(), norm(v))).collect()),
        other => other.clone(),
    }
}

fn val<T: serde::Serialize>(value: &T) -> Value {
    norm(&serde_json::to_value(value).expect("serialize"))
}

fn fnv(text: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

struct Checker {
    failures: Vec<String>,
    checks: usize,
}

impl Checker {
    fn value(&mut self, case: &str, field: &str, got: Value, want: &Value) {
        self.checks += 1;
        let want = norm(want);
        if got != want {
            self.failures.push(format!(
                "[{case:?}] {field}\n   got: {}\n  want: {}",
                clip(&got.to_string()),
                clip(&want.to_string())
            ));
        }
    }

    fn text(&mut self, case: &str, field: &str, got: &str, want: &Value, hashed: bool) {
        self.checks += 1;
        let want = want.as_str().unwrap_or_default();
        let ok = if hashed { fnv(got) == want } else { got == want };
        if !ok {
            let detail = if hashed {
                format!("hash mismatch; got text: {}", clip(got))
            } else {
                let at = got.bytes().zip(want.bytes()).take_while(|(a, b)| a == b).count();
                let from = at.saturating_sub(80);
                format!(
                    "first difference at byte {at}\n   got: …{}\n  want: …{}",
                    clip(got.get(from..).unwrap_or(got)),
                    clip(want.get(from..).unwrap_or(want))
                )
            };
            self.failures.push(format!("[{case:?}] {field}: {detail}"));
        }
    }
}

fn clip(text: &str) -> String {
    let short: String = text.chars().take(400).collect();
    if short.len() < text.len() {
        format!("{short}…")
    } else {
        short
    }
}

fn result_value<T: serde::Serialize, E: serde::Serialize>(result: &Result<T, E>) -> Value {
    match result {
        Ok(v) => val(v),
        Err(e) => val(e),
    }
}

fn lint_value(lint: &LintResult) -> Value {
    json!({
        "parse": lint.parse.as_ref().map_or(Value::Null, result_value),
        "diagnostics": val(&lint.diagnostics),
    })
}

fn without_ids(diagnostics: Value) -> Value {
    match diagnostics {
        Value::Array(items) => Value::Array(
            items
                .into_iter()
                .map(|mut d| {
                    if let Value::Object(map) = &mut d {
                        map.remove("id");
                    }
                    d
                })
                .collect(),
        ),
        other => other,
    }
}

fn graph_value(graph: &EditableGraph) -> Value {
    let nodes: Vec<Value> = graph
        .nodes()
        .iter()
        .map(|n| {
            let reference = match &n.content {
                NodeContent::Junction => "parallel/0".to_owned(),
                NodeContent::Circuit(CircuitNode::Element(e)) => format!("{}@{}", e.name(), e.param_offset),
                NodeContent::Circuit(c) => format!("{}/{}", c.type_name(), c.children().len()),
            };
            let ports: Vec<Value> = n.ports.iter().map(|p| json!([p.id, val(&p.side), p.x, p.y])).collect();
            json!([n.node_id, reference, n.visual_x, n.visual_y, n.width, n.height, ports])
        })
        .collect();
    let connections: Vec<Value> = graph
        .connections
        .iter()
        .map(|c| json!([c.id, c.from_node_id, c.from_port_id, c.to_node_id, c.to_port_id]))
        .collect();
    norm(&json!({ "nodes": nodes, "connections": connections, "rootNodeId": graph.root_node_id }))
}

fn svg_variants(dsl: &str) -> Vec<(&'static str, String)> {
    let render = |o: SvgRenderOptions| render_dsl_to_svg(dsl, &o).unwrap_or_default();
    let preview = |o: DslPreviewOptions| render_dsl_preview_svg(dsl, &o).unwrap_or_default();
    vec![
        ("renderDslToSvg", render(SvgRenderOptions::default())),
        (
            "renderDslToSvgPreview",
            render(SvgRenderOptions {
                preview: true,
                ..Default::default()
            }),
        ),
        (
            "renderDslToSvgPreviewParams",
            render(SvgRenderOptions {
                preview: true,
                show_params: true,
                connection_style: ConnectionStyle::Orthogonal,
                ..Default::default()
            }),
        ),
        (
            "renderDslToSvgNoLabels",
            render(SvgRenderOptions {
                show_labels: false,
                width: Some(SvgLength::Number(640.0)),
                height: Some(SvgLength::from("auto")),
                ..Default::default()
            }),
        ),
        ("previewLight", preview(DslPreviewOptions::default())),
        (
            "previewDarkBicolor",
            preview(DslPreviewOptions {
                theme_mode: ThemeMode::Dark,
                color_mode: SymbolColorMode::Bicolor,
                show_params: true,
                ..Default::default()
            }),
        ),
        (
            "previewOrthogonal",
            preview(DslPreviewOptions {
                connection_style: ConnectionStyle::Orthogonal,
                width: Some(SvgLength::Number(320.0)),
                height: Some(SvgLength::Number(200.0)),
                show_labels: Some(false),
                ..Default::default()
            }),
        ),
        (
            "downloadSvg",
            build_download_circuit_svg(dsl, DownloadCircuitSvgOptions::default()).unwrap_or_default(),
        ),
        (
            "downloadSvgDarkTopo",
            build_download_circuit_svg(
                dsl,
                DownloadCircuitSvgOptions {
                    theme_mode: ThemeMode::Dark,
                    show_params: false,
                },
            )
            .unwrap_or_default(),
        ),
    ]
}

fn check_case(c: &mut Checker, case: &Value) {
    let dsl = case["dsl"].as_str().expect("dsl");
    c.value(
        dsl,
        "tokenize",
        result_value(&tokenize(js::trim(dsl))),
        &case["tokenize"],
    );
    let parsed = parse_boukamp(dsl);
    c.value(dsl, "parse", result_value(&parsed), &case["parse"]);
    c.value(dsl, "lint", lint_value(&lint_dsl_document(dsl)), &case["lint"]);
    c.value(
        dsl,
        "sanitize",
        json!({ "svg": sanitize_dsl_filename(dsl, "svg"), "dsl": sanitize_dsl_filename(dsl, ".txt") }),
        &case["sanitize"],
    );
    let adapter = CircuitParserAdapter::default();
    let adapted = match adapter.parse(dsl) {
        Ok(out) => json!({
            "diagnostics": val(&out.diagnostics),
            "editorDiagnostics": without_ids(val(&out.editor_diagnostics)),
        }),
        Err(fail) => json!({ "error": val(&fail.error), "diagnostics": val(&fail.diagnostics) }),
    };
    c.value(dsl, "adapter", adapted, &case["adapter"]);

    let Ok(ast) = parsed else { return };
    c.value(
        dsl,
        "serialize",
        json!({
            "plain": serialize(&ast),
            "params": serialize_with(&ast, SerializeOptions::with_params()),
            "bracket": serialize_with(&ast, SerializeOptions { show_params: true, param_format: ParamFormat::Bracket }),
        }),
        &case["serialize"],
    );
    let strict_adapter = CircuitParserAdapter::new(StrictOptions {
        strict: true,
        ..StrictOptions::default()
    });
    c.value(
        dsl,
        "validate",
        json!({
            "full": val(&validate(&ast)),
            "strict": val(&validate_with(&ast, ValidateOptions::strict())),
            "editor": val(&validate_with(&ast, ValidateOptions::editor())),
            "adapter": val(&adapter.validate(&ast)),
            "strictAdapter": val(&strict_adapter.validate(&ast)),
            "applyStrict": val(&apply_strict_mode(&validate(&ast))),
        }),
        &case["validate"],
    );
    let registry = ElementRegistry::from_circuit(&ast);
    c.value(
        dsl,
        "registry",
        norm(&json!({
            "entries": val(&registry.entries()),
            "total": registry.total_params(),
            "names": registry.param_names(),
            "flat": val(&registry.flat_param_vector(&ast)),
            "count": parameter_count(&ast),
        })),
        &case["registry"],
    );
    let external: Vec<f64> = (0..registry.total_params())
        .map(|i| if i % 3 == 0 { f64::NAN } else { i as f64 + 0.5 })
        .collect();
    c.value(
        dsl,
        "resolve",
        json!({
            "none": val(&resolve_circuit_params(&ast, None)),
            "external": val(&resolve_circuit_params(&ast, Some(&external))),
        }),
        &case["resolve"],
    );
    let built = build_ast_diagnostics(&ast, None);
    let mut built_value = val(&built);
    if let Value::Object(map) = &mut built_value
        && let Some(d) = map.remove("diagnostics")
    {
        map.insert("diagnostics".to_owned(), without_ids(d));
    }
    c.value(dsl, "diagnostics", built_value, &case["diagnostics"]);
    let mut invalid: Vec<String> = collect_invalid_element_ids(&ast, None).into_iter().collect();
    invalid.sort();
    c.value(dsl, "invalidIds", json!(invalid), &case["invalidIds"]);

    let graph = build_layout(&ast);
    c.value(dsl, "layout", graph_value(&graph), &case["layout"]);
    let custom = build_layout_with(
        &ast,
        LayoutOptions {
            horizontal_spacing: 37.0,
            vertical_spacing: 11.5,
            element_width: 64.0,
            element_height: 30.0,
            padding: 7.0,
            ..LayoutOptions::default()
        },
    );
    c.value(dsl, "layoutCustom", graph_value(&custom), &case["layoutCustom"]);
    c.value(dsl, "bounds", val(&compute_bounds(&graph)), &case["bounds"]);
    c.text(dsl, "json", &circuit_to_json(&ast, false), &case["json"], false);
    if let Some(want) = case["jsonPretty"].as_str() {
        c.text(dsl, "jsonPretty", &circuit_to_json(&ast, true), &json!(want), false);
    }

    let hashed = case["svgHashed"].as_bool().unwrap_or(true);
    for (name, svg) in svg_variants(dsl) {
        c.text(dsl, &format!("svg.{name}"), &svg, &case["svg"][name], hashed);
    }
    let invalid_ids = collect_invalid_element_ids(&ast, None);
    let editor = render_circuit(
        &graph,
        &SvgRenderOptions {
            selected_node_ids: HashSet::from(["node-1".to_owned()]),
            invalid_element_ids: invalid_ids,
            show_params: true,
            ..Default::default()
        },
    );
    c.text(dsl, "renderCircuit", &editor, &case["renderCircuit"], hashed);
    let ex = render_circuit_ex(
        &graph,
        &RenderOptions {
            width: 800.0,
            height: 600.0,
            theme_mode: Some(ThemeMode::Dark),
            show_handles: true,
            selected_node_ids: HashSet::from(["node-1".to_owned()]),
            focused_node_id: Some("node-2".to_owned()),
            overlays: Some(vec![
                InteractionOverlay {
                    kind: OverlayKind::Error,
                    node_id: "node-1".to_owned(),
                    x: 1.0,
                    y: 2.5,
                    width: 80.0,
                    height: 40.0,
                },
                InteractionOverlay {
                    kind: OverlayKind::Focus,
                    node_id: "node-2".to_owned(),
                    x: 3.0,
                    y: 4.0,
                    width: 5.0,
                    height: 6.0,
                },
            ]),
            ..Default::default()
        },
    );
    c.text(dsl, "renderEx", &ex, &case["renderEx"], hashed);
    let styled = export_svg_with_styles(
        &render_dsl_to_svg(dsl, &SvgRenderOptions::default()).unwrap_or_default(),
        &RenderTheme::default_theme(),
        ThemeCssOptions {
            theme_mode: ThemeMode::Light,
            ..ThemeCssOptions::default()
        },
    );
    c.text(dsl, "exportStyles", &styled, &case["exportStyles"], hashed);
}

fn check_extras(c: &mut Checker, extras: &Value) {
    for probe in extras["numbers"].as_array().expect("numbers") {
        let value = match &probe["value"] {
            Value::Object(m) => match m["$num"].as_str() {
                Some("Infinity") => f64::INFINITY,
                Some("-Infinity") => f64::NEG_INFINITY,
                _ => f64::NAN,
            },
            v => v.as_f64().expect("number"),
        };
        c.text(
            "number",
            &probe["text"].to_string(),
            &js::number_to_string(value),
            &probe["text"],
            false,
        );
    }
    for probe in extras["exponentials"].as_array().expect("exp") {
        let value = probe["value"].as_f64().expect("number");
        c.text(
            "toExponential",
            &value.to_string(),
            &js::to_exponential(value, 4),
            &probe["text"],
            false,
        );
    }
    for entry in extras["physical"].as_array().expect("physical") {
        let Some(kind) = ElementKind::from_code(entry["kind"].as_str().expect("kind")) else {
            continue;
        };
        c.value(
            kind.code(),
            "bounds",
            val(&element_kind_physical_bounds(kind)),
            &entry["bounds"],
        );
        for sample in entry["samples"].as_array().expect("samples") {
            let params: Vec<f64> = sample["params"]
                .as_array()
                .expect("params")
                .iter()
                .map(|v| v.as_f64().unwrap_or(f64::NAN))
                .collect();
            c.value(
                kind.code(),
                "reason",
                json!(invalid_parameter_reason(kind, &params)),
                &sample["reason"],
            );
        }
    }
    let mut issue = ValidationIssue::error(crisol_circuit::domain::IssueKind::DuplicateId, "dup");
    issue.path = Some("root.series[0]".to_owned());
    let warning = ValidationIssue::warning(crisol_circuit::domain::IssueKind::NoDcPath, "w");
    c.value(
        "extras",
        "formatIssue",
        json!([issue.format(), warning.format()]),
        &extras["formatIssue"],
    );
    c.value(
        "extras",
        "themes",
        json!({
            "light": val(&RenderTheme::light()),
            "dark": val(&RenderTheme::dark()),
            "default": val(&RenderTheme::default_theme()),
        }),
        &extras["themes"],
    );
    let css = &extras["themeCss"];
    c.text(
        "css",
        "editorDark",
        &build_theme_css(&RenderTheme::dark(), ThemeCssOptions::default()),
        &css["editorDark"],
        false,
    );
    c.text(
        "css",
        "editorLightBicolor",
        &build_theme_css(
            &RenderTheme::light(),
            ThemeCssOptions {
                color_mode: SymbolColorMode::Bicolor,
                theme_mode: ThemeMode::Light,
            },
        ),
        &css["editorLightBicolor"],
        false,
    );
    c.text(
        "css",
        "preview",
        &build_preview_theme_css(
            &RenderTheme::light(),
            ThemeCssOptions {
                theme_mode: ThemeMode::Light,
                ..ThemeCssOptions::default()
            },
        ),
        &css["preview"],
        false,
    );
    c.text(
        "css",
        "strokes",
        &build_element_stroke_css(ThemeMode::Light, ".x"),
        &css["strokes"],
        false,
    );
    let theme = RenderTheme::default_theme();
    for kind in ElementKind::ALL {
        c.text(
            "symbol",
            kind.code(),
            &build_svg_element_symbol(kind, &theme),
            &extras["symbols"][kind.code()],
            false,
        );
    }
    c.text(
        "symbol",
        "parallel",
        &build_parallel_symbol(&theme),
        &extras["parallelSymbol"],
        false,
    );
    c.text(
        "symbol",
        "series",
        &build_series_symbol(&theme),
        &extras["seriesSymbol"],
        false,
    );
    c.text(
        "symbol",
        "junction",
        &build_junction_dot(1.5, 2.0, &theme),
        &extras["junctionDot"],
        false,
    );
    let vp = |pan_x, pan_y, zoom, width, height| ViewportState {
        pan_x,
        pan_y,
        zoom,
        width,
        height,
    };
    let grids = [
        build_infinite_grid_layer(
            &vp(0.0, 0.0, 1.0, 800.0, 600.0),
            &RenderTheme::light(),
            InfiniteGridOptions::default(),
        ),
        build_infinite_grid_layer(
            &vp(-33.5, 17.25, 1.7, 640.0, 480.0),
            &RenderTheme::dark(),
            InfiniteGridOptions {
                step: 25.0,
                margin: None,
            },
        ),
        build_infinite_grid_layer(
            &vp(120.0, -80.0, 0.35, 300.0, 200.0),
            &theme,
            InfiniteGridOptions {
                step: 10.0,
                margin: Some(5.0),
            },
        ),
    ];
    for (i, grid) in grids.iter().enumerate() {
        c.text("grid", &i.to_string(), grid, &extras["infiniteGrid"][i], false);
    }
    c.text(
        "shell",
        "editor",
        &build_editor_svg_shell(800.0, 600.0, &RenderTheme::dark()),
        &extras["editorShell"],
        false,
    );
    let labels: Vec<String> = [0.1, 0.333, 1.0, 1.005, 2.5, 4.999].map(zoom_level_label).to_vec();
    c.value("zoom", "labels", json!(labels), &extras["zoomLabels"]);
    let mut ctl = ViewportController::new(ViewportState::default());
    let bounds = |width, height, min_x, min_y| crisol_circuit::layout::LayoutBounds {
        width,
        height,
        min_x,
        min_y,
    };
    let steps = vec![
        ctl.pan(10.0, -5.0),
        ctl.zoom(1.1, 400.0, 300.0),
        ctl.zoom(100.0, 10.0, 10.0),
        ctl.zoom(0.0001, 0.0, 0.0),
        ctl.zoom_to_fit(bounds(400.0, 120.0, 20.0, 20.0), 800.0, 600.0, 40.0),
        ctl.zoom_to_fit(bounds(10.0, 10.0, 0.0, 0.0), 800.0, 600.0, 10.0),
        ctl.center_on(100.0, 50.0),
        ctl.resize(1024.0, 768.0),
        ctl.reset(),
    ];
    c.value("viewport", "steps", val(&steps), &extras["viewport"]);
    let from_json = [
        circuit_from_json(
            r#"{"version":1,"dsl":"R0","ast":{"type":"series","children":[{"type":"element","kind":"R","id":3,"paramOffset":0},{"type":"parallel","children":[{"type":"element","kind":"C"}]}]}}"#,
        ),
        circuit_from_json("not json"),
        circuit_from_json(r#"{"version":1}"#),
    ];
    c.value("json", "fromJson", val(&from_json), &extras["fromJson"]);
}

#[test]
fn matches_the_reference_library() {
    let data = load();
    assert_eq!(data["extras"]["version"], crisol_circuit::REFERENCE_VERSION);
    let mut c = Checker {
        failures: Vec::new(),
        checks: 0,
    };
    check_extras(&mut c, &data["extras"]);
    let cases = data["cases"].as_array().expect("cases");
    for case in cases {
        check_case(&mut c, case);
    }
    if !c.failures.is_empty() {
        let shown: Vec<&String> = c.failures.iter().take(25).collect();
        let report: Vec<&str> = shown.iter().map(|s| s.as_str()).collect();
        panic!(
            "{} of {} parity checks over {} cases failed:\n\n{}",
            c.failures.len(),
            c.checks,
            cases.len(),
            report.join("\n\n")
        );
    }
    eprintln!("{} parity checks over {} cases passed", c.checks, cases.len());
}
