//! Checks of the reference library's extra API surface (`check_extras`).

use super::*;

pub(super) fn check_extras(c: &mut Checker, extras: &Value) {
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
