#![allow(clippy::expect_used)]

//! Generate the golden fixtures from the published 0.1.3 behavior.
//!
//! Run through `cargo xtask golden --from v0.1.3`; never regenerate them from new code.
//! The output is deterministic: sorted maps and no timestamps.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crisol::commands::{Command, CommandRegistry, WhenContext};
use crisol::data::{Column, Dataset, Query};
use crisol::theme::{Theme, ThemeId};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    fs::create_dir_all(root.join("theme"))?;
    fs::create_dir_all(root.join("metrics"))?;
    fs::create_dir_all(root.join("query"))?;
    fs::create_dir_all(root.join("keybindings"))?;

    fs::write(root.join("theme/golden-0.1.3.json"), theme_json())?;
    fs::write(root.join("metrics/golden-0.1.3.json"), metrics_json())?;
    fs::write(root.join("query/golden-0.1.3.json"), query_json())?;
    fs::write(root.join("keybindings/golden.json"), keybindings_json())?;
    println!("golden: wrote fixtures under {}", root.display());
    Ok(())
}

fn theme_json() -> String {
    let mut themes = Vec::new();
    for id in ThemeId::ALL {
        let theme = Theme::for_id(id);
        let mut tokens = BTreeMap::new();
        for (name, color) in [
            ("background", theme.background),
            ("surface", theme.surface),
            ("surface_raised", theme.surface_raised),
            ("sunken", theme.sunken),
            ("text", theme.text),
            ("text_muted", theme.text_muted),
            ("accent", theme.accent),
            ("accent_text", theme.accent_text),
            ("border", theme.border),
            ("selection", theme.selection),
            ("hover", theme.hover),
            ("danger", theme.danger),
            ("warning", theme.warning),
            ("success", theme.success),
            ("done", theme.done),
            ("link", theme.link),
            ("scrollbar", theme.scrollbar),
            ("focus", theme.focus),
        ] {
            tokens.insert(
                name.to_owned(),
                format!("#{:02x}{:02x}{:02x}", color.r(), color.g(), color.b()),
            );
        }
        themes.push(serde_json::json!({
            "id": id.as_setting(),
            "mode": id.mode().as_setting(),
            "tokens": tokens,
        }));
    }
    serde_json::to_string_pretty(&themes).expect("serialize theme fixture")
}

fn metrics_json() -> String {
    let mut metrics = BTreeMap::new();
    for (name, value) in [
        ("ICON_SMALL", crisol::metrics::ICON_SMALL),
        ("ICON_MEDIUM", crisol::metrics::ICON_MEDIUM),
        ("ICON_LARGE", crisol::metrics::ICON_LARGE),
        ("TITLE_HEIGHT", crisol::metrics::TITLE_HEIGHT),
        ("TAB_HEIGHT", crisol::metrics::TAB_HEIGHT),
        ("TAB_STRIP_PADDING", crisol::metrics::TAB_STRIP_PADDING),
        ("STATUS_HEIGHT", crisol::metrics::STATUS_HEIGHT),
        ("TREE_ROW_HEIGHT", crisol::metrics::TREE_ROW_HEIGHT),
        ("TREE_INDENT", crisol::metrics::TREE_INDENT),
        ("CHEVRON_SIZE", crisol::metrics::CHEVRON_SIZE),
        ("SIDEBAR_WIDTH", crisol::metrics::SIDEBAR_WIDTH),
        ("ACTION_BUTTON", crisol::metrics::ACTION_BUTTON),
        ("TOOL_BUTTON", crisol::metrics::TOOL_BUTTON),
        ("SMALL_BUTTON", crisol::metrics::SMALL_BUTTON),
        ("WINDOW_BUTTON_WIDTH", crisol::metrics::WINDOW_BUTTON_WIDTH),
        ("WINDOW_BUTTON_HEIGHT", crisol::metrics::WINDOW_BUTTON_HEIGHT),
        ("CONTROL_HEIGHT", crisol::metrics::CONTROL_HEIGHT),
        ("MENU_ROW_HEIGHT", crisol::metrics::MENU_ROW_HEIGHT),
        ("LIST_ROW_HEIGHT", crisol::metrics::LIST_ROW_HEIGHT),
        ("RESIZE_EDGE", crisol::metrics::RESIZE_EDGE),
    ] {
        metrics.insert(name.to_owned(), serde_json::json!(value));
    }
    serde_json::to_string_pretty(&metrics).expect("serialize metrics fixture")
}

fn query_json() -> String {
    let data = Dataset::from_columns([
        Column::floats("voltage", vec![0.1, 0.4, 0.2, f64::NAN])
            .with_unit("V")
            .with_validity([true, true, true, false]),
        Column::ints("cycle", vec![1, 2, 3, 4]),
        Column::text("name", ["alpha", "beta", "gamma", "delta"]),
        Column::bools("ok", vec![true, false, true, false]),
    ]);
    let queries = [
        "voltage > 0.15",
        "cycle >= 2 && cycle < 4",
        "name == \"beta\" || name == \"gamma\"",
        "!(name == \"alpha\") && ok",
        "cycle in 1..3",
        "name in [\"delta\", \"alpha\"]",
        "voltage != null",
    ];
    let cases: Vec<serde_json::Value> = queries
        .iter()
        .map(|text| {
            let query = Query::parse(text).expect("fixture query parses");
            serde_json::json!({
                "query": text,
                "rows": query.matching_rows(&data),
            })
        })
        .collect();
    let dataset = serde_json::json!({
        "columns": [
            {"name": "voltage", "kind": "float", "unit": "V", "values": [0.1, 0.4, 0.2, null]},
            {"name": "cycle", "kind": "int", "unit": null, "values": [1, 2, 3, 4]},
            {"name": "name", "kind": "text", "unit": null, "values": ["alpha", "beta", "gamma", "delta"]},
            {"name": "ok", "kind": "bool", "unit": null, "values": [true, false, true, false]},
        ],
        "cases": cases,
    });
    serde_json::to_string_pretty(&dataset).expect("serialize query fixture")
}

fn keybindings_json() -> String {
    let mut registry = CommandRegistry::new();
    registry.register_all([
        Command::new("file.save", "Save").category("File").shortcut("Ctrl+S"),
        Command::new("file.save-as", "Save As")
            .category("File")
            .shortcut("Ctrl+Shift+S"),
        Command::new("edit.undo", "Undo").category("Edit").shortcut("Ctrl+Z"),
        Command::new("edit.redo", "Redo").category("Edit").shortcut("Ctrl+Y"),
        Command::new("workbench.palette", "Command Palette")
            .category("View")
            .shortcut("Ctrl+Shift+P"),
        Command::new("workbench.keybindings", "Keyboard Shortcuts")
            .category("View")
            .shortcut("Ctrl+K Ctrl+S"),
        Command::new("editor.paste", "Paste")
            .category("Edit")
            .shortcut("Ctrl+V")
            .when("editorFocus && !dialogOpen"),
    ]);
    registry.register(Command::new("file.duplicate", "Duplicate").shortcut("Ctrl+S"));

    let commands: Vec<serde_json::Value> = registry
        .iter()
        .map(|command| {
            serde_json::json!({
                "id": command.id.to_string(),
                "title": command.title,
                "category": command.category,
                "keys": registry.binding(&command.id).map(ToString::to_string),
                "when": command.when.to_string(),
                "enabled": command.is_enabled(),
            })
        })
        .collect();
    let bindings: Vec<serde_json::Value> = registry
        .bindings()
        .into_iter()
        .map(|(sequence, command)| serde_json::json!({"keys": sequence.to_string(), "command": command.to_string()}))
        .collect();
    let conflicts: Vec<serde_json::Value> = registry
        .conflicts()
        .iter()
        .map(|conflict| {
            serde_json::json!({
                "command": conflict.command.to_string(),
                "existing": conflict.existing.to_string(),
                "sequence": conflict.sequence.to_string(),
            })
        })
        .collect();
    let contexts = [
        WhenContext::new(),
        WhenContext::new().with("editorFocus"),
        WhenContext::new().with("editorFocus").with("dialogOpen"),
        WhenContext::new().with("hasSelection").with("dirty"),
    ];
    let palette: Vec<serde_json::Value> = contexts
        .iter()
        .map(|context| {
            let ids: Vec<String> = crisol::commands::command_palette_items(&registry, context)
                .into_iter()
                .map(|item| item.value.to_string())
                .collect();
            let mut keys: Vec<&str> = context.keys().collect();
            keys.sort_unstable();
            serde_json::json!({"context": keys.join(","), "commands": ids})
        })
        .collect();
    let fixture = serde_json::json!({
        "commands": commands,
        "bindings": bindings,
        "conflicts": conflicts,
        "palette": palette,
    });
    serde_json::to_string_pretty(&fixture).expect("serialize keybindings fixture")
}
