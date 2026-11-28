//! Branch-focused edge cases for the 75 % branch gate (ROB-05).
#![cfg(all(
    feature = "serde",
    feature = "spec",
    feature = "protocol",
    feature = "extensions",
    feature = "agent",
    feature = "state"
))]
#![allow(clippy::all, clippy::indexing_slicing, clippy::unwrap_used, clippy::expect_used)]

use crisol_core::commands::{KeyChord, Modifiers};
use crisol_core::data::{Bounds, Column, Dataset, Query};
use crisol_core::locale::{LocalizationState, Localizer};

#[test]
fn modifier_patterns_hit_both_arms() {
    let patterns = [
        Modifiers::NONE,
        Modifiers::ALT,
        Modifiers::CTRL,
        Modifiers::SHIFT,
        Modifiers::COMMAND,
        Modifiers::MAC_CMD,
        Modifiers::CTRL | Modifiers::ALT,
        Modifiers::MAC_CMD | Modifiers::SHIFT,
    ];
    for pressed in patterns {
        for pattern in patterns {
            let _ = pressed.matches_logically(pattern);
        }
    }
    assert!(Modifiers::ALT.matches_logically(Modifiers::ALT));
    assert!(!Modifiers::NONE.matches_logically(Modifiers::ALT));
    assert!(Modifiers::SHIFT.matches_logically(Modifiers::SHIFT));
    assert!(!Modifiers::NONE.matches_logically(Modifiers::SHIFT));
    assert!(Modifiers::NONE.matches_logically(Modifiers::NONE));
    assert!(Modifiers::MAC_CMD.matches_logically(Modifiers::MAC_CMD));
    assert!(!Modifiers::MAC_CMD.matches_logically(Modifiers::MAC_CMD | Modifiers::CTRL));
}

#[test]
fn bounds_validity_union_and_extend() {
    let mut bounds = Bounds::NOTHING;
    assert!(!bounds.is_valid());
    bounds.extend([f64::NAN, 1.0]);
    assert!(!bounds.is_valid());
    bounds.extend([1.0, 2.0]);
    assert!(bounds.is_valid());
    let mut other = Bounds::NOTHING;
    bounds.union(&other);
    assert_eq!(bounds.width(), 0.0);
    other.extend([0.0, 0.0]);
    other.extend([3.0, 3.0]);
    bounds.union(&other);
    assert_eq!(bounds.min_x, 0.0);
    assert_eq!(bounds.max_y, 3.0);
    assert!(bounds.contains([0.0, 0.0]));
    assert!(!bounds.contains([4.0, 0.0]));
}

#[test]
fn dataset_slicing_take_and_statistics_branches() {
    let data = Dataset::from_columns([
        Column::floats("x", vec![1.0, f64::NAN, 3.0]).with_validity([true, false, true]),
        Column::text("s", ["a", "b"]),
    ]);
    assert_eq!(data.slice(2..99).row_count(), 1);
    assert_eq!(data.slice(9..1).row_count(), 0);
    assert_eq!(data.take(&[2, 999]).row_count(), 2);
    assert_eq!(data.cell(99, 0).to_text(), "");
    assert_eq!(data.cell(0, 99).to_text(), "");
    assert_eq!(data.column_named("nope").map(Column::len), None);
    assert_eq!(data.index_of("nope"), None);
    assert!(data.xy_pairs("x", "missing").is_none());
    assert!(data.point_at_row("x", "missing", 0).is_none());
    assert_eq!(data.point_at_row("x", "x", 1), None);
    let empty = Dataset::new();
    assert!(empty.is_empty());
    assert_eq!(empty.stats(0), None);
    let no_numbers = Dataset::from_columns([Column::text("s", ["a"])]);
    let stats = no_numbers.stats(0).expect("stats");
    assert_eq!(stats.min, None);
    assert_eq!(stats.mean, None);
    let mut data = data;
    data.set_metadata("k", "v");
    assert_eq!(data.metadata().get("k").map(String::as_str), Some("v"));
}

#[test]
fn query_operators_cover_every_ast_arm() {
    let data = Dataset::from_columns([
        Column::floats("x", vec![0.0, 1.0, 2.0, f64::NAN]).with_validity([true, true, true, false]),
        Column::ints("n", vec![-1, 0, 1, 2]),
        Column::text("s", ["alpha", "beta", "gamma", "delta"]),
        Column::bools("b", vec![true, false, true, false]),
    ]);
    let cases = [
        ("x == 1.0", vec![1]),
        ("x != 1.0", vec![0, 2, 3]),
        ("x < 2.0", vec![0, 1]),
        ("x <= 1.0", vec![0, 1]),
        ("x > 1.0", vec![2]),
        ("x >= 1.0", vec![1, 2]),
        ("!(n == 0)", vec![0, 2, 3]),
        ("n == 0 || n == 2", vec![1, 3]),
        ("n >= 0 && b", vec![2]),
        ("s in [\"alpha\", \"gamma\"]", vec![0, 2]),
        ("n in 0..2", vec![1, 2, 3]),
        ("b == true", vec![0, 2]),
        ("b == false", vec![1, 3]),
        ("x == null", vec![3]),
        ("n > -5", vec![0, 1, 2, 3]),
    ];
    for (text, expected) in cases {
        let query = Query::parse(text).expect(text);
        let got = query.matching_rows(&data);
        if got != expected {
            println!("MISMATCH {text}: got {got:?} expected {expected:?}");
        }
        assert_eq!(got, expected, "{text}");
        assert_eq!(query.source(), text);
        let bound = query.bind(&data);
        assert_eq!(bound.matching_rows(&data), expected);
        assert!(query.to_string().contains(text));
    }
    for bad in ["n ==", "n = 1", "s == ", "n in", "((n == 1)"] {
        assert!(Query::parse(bad).is_err(), "{bad}");
    }
    assert!(!Query::parse("n == 1").expect("q").matches(&data, 999));
}

#[test]
fn locale_plural_and_rtl_branches() {
    for locale in ["en", "es", "ar", "he", "fa", "ur", "fr"] {
        let localizer = Localizer::builtin(locale);
        let _ = localizer.is_rtl();
        let _ = localizer.plural("items", 0);
        let _ = localizer.plural("items", 1);
        let _ = localizer.plural("items", 2);
        let _ = localizer.translate("app.save", &[("x", "y")]);
    }
    let english = Localizer::builtin("en");
    assert_ne!(english.plural("items", 1), english.plural("items", 2));
    let spanish = Localizer::builtin("es");
    assert_ne!(spanish.plural("files", 1), spanish.plural("files", 2));
    let mut state = LocalizationState::new("en");
    state.set_locale("es");
    assert_eq!(state.locale(), "es");
    assert!(state.t("missing.key").contains("missing"));
    let _ = Localizer::load("/tmp", "../../etc/passwd");
}

#[test]
fn key_chord_parse_and_display_branches() {
    for text in [
        "Ctrl+S",
        "Ctrl+Shift+P",
        "Cmd+K",
        "Alt+F4",
        "Shift+Tab",
        "F35",
        "0",
        "Down",
    ] {
        let chord: KeyChord = text.parse().expect(text);
        let back: KeyChord = chord.to_string().parse().expect(text);
        assert_eq!(back, chord, "{text}");
    }
    for bad in ["", "+", "Ctrl+", "NoSuchKey"] {
        assert!(KeyChord::parse(bad).is_none(), "{bad}");
    }
}

#[test]
fn dataset_take_covers_every_column_type_and_null_path() {
    let data = Dataset::from_columns([
        Column::floats("f", vec![1.0, 2.0]).with_validity([true, false]),
        Column::ints("i", vec![1, 2]),
        Column::bools("b", vec![true, false]),
        Column::text("t", ["a", "b"]),
        Column::dates("d", vec![1, 2]),
        Column::times("tt", vec![3, 4]),
        Column::categories("c", ["x", "y"]),
    ]);
    let taken = data.take(&[0, 1]);
    assert_eq!(taken.width(), 7);
    assert_eq!(taken.cell(1, 0).to_text(), "");
    assert_eq!(taken.cell(0, 4), crisol_core::data::CellValue::Date(1));
    assert_eq!(taken.cell(0, 5), crisol_core::data::CellValue::Time(3));
    assert_eq!(taken.cell(0, 6), crisol_core::data::CellValue::Category("x"));
    assert_eq!(data.xy_pairs("missing", "i"), None);
    assert_eq!(data.xy_pairs("t", "i"), Some(Vec::new()));
    assert_eq!(data.point_at_row("f", "i", 1), None);
    let mut metadata = Dataset::new();
    metadata.set_metadata("a", "b");
    assert_eq!(metadata.metadata().len(), 1);
}

#[test]
fn query_date_time_and_category_comparisons() {
    use crisol_core::data::{Column, Dataset, Query};
    let data = Dataset::from_columns([
        Column::dates("d", vec![1, 2, 3]),
        Column::times("t", vec![10, 20, 30]),
        Column::categories("c", ["a", "b", "a"]),
    ]);
    for (text, rows) in [
        ("d >= 2", vec![1, 2]),
        ("d < 2", vec![0]),
        ("t > 15", vec![1, 2]),
        ("t <= 10", vec![0]),
        ("c == \"a\"", vec![0, 2]),
        ("c != \"a\"", vec![1]),
    ] {
        assert_eq!(Query::parse(text).expect(text).matching_rows(&data), rows, "{text}");
    }
}

#[test]
fn accessibility_tree_covers_every_widget_variant() {
    use crisol_core::agent::{accessibility_tree, find_node, series_summary, to_json};
    use crisol_core::spec::{HostSpec, SeriesSpec, TreeSpec, WidgetSpec};
    let node = TreeSpec::default();
    let mut spec = HostSpec::default();
    spec.explorer = vec![node.clone()];
    spec.widgets = vec![
        WidgetSpec::Label {
            text: String::new(),
            size: 12.0,
            tone: "default".to_owned(),
            strong: false,
        },
        WidgetSpec::Button {
            id: "b".to_owned(),
            label: "B".to_owned(),
            variant: "primary".to_owned(),
            enabled: false,
        },
        WidgetSpec::TextField {
            id: "tf".to_owned(),
            value: String::new(),
            hint: String::new(),
            label: "L".to_owned(),
        },
        WidgetSpec::Checkbox {
            id: "cb".to_owned(),
            label: "C".to_owned(),
            checked: false,
        },
        WidgetSpec::Switch {
            id: "sw".to_owned(),
            label: "S".to_owned(),
            on: false,
        },
        WidgetSpec::Select {
            id: "sel".to_owned(),
            label: "Sel".to_owned(),
            options: vec![],
            selected: 0,
        },
        WidgetSpec::Slider {
            id: "sl".to_owned(),
            label: "Sl".to_owned(),
            value: 0.0,
            min: 0.0,
            max: 1.0,
            step: 0.1,
        },
        WidgetSpec::Separator,
        WidgetSpec::Spacer { height: 0.0 },
        WidgetSpec::Row {
            children: vec![],
            gap: 0.0,
        },
        WidgetSpec::Column {
            children: vec![],
            gap: 0.0,
        },
        WidgetSpec::Card {
            title: "C".to_owned(),
            children: vec![],
        },
        WidgetSpec::Tabs {
            id: "t".to_owned(),
            tabs: vec!["T".to_owned()],
            active: 0,
            children: vec![vec![]],
        },
        WidgetSpec::Tree {
            id: "tr".to_owned(),
            nodes: vec![node],
            selected: None,
        },
        WidgetSpec::DataGrid {
            id: "g".to_owned(),
            dataset: "d".to_owned(),
            height: 100.0,
        },
        WidgetSpec::Plot {
            id: "p".to_owned(),
            title: "P".to_owned(),
            series: vec![],
            height: 100.0,
            renderer: "cpu".to_owned(),
        },
        WidgetSpec::Custom {
            widget: "x".to_owned(),
            props: serde_json::json!({}),
        },
    ];
    let tree = accessibility_tree(&spec);
    assert!(find_node(&tree, "B", Some("button")).is_some());
    assert!(find_node(&tree, "L", Some("text_field")).is_some());
    assert!(find_node(&tree, "T", Some("tab")).is_some());
    assert!(!to_json(&tree).as_array().expect("json").is_empty());
    assert!(series_summary(&[]).is_empty());
    let mut series = SeriesSpec::default();
    series.name = "s".to_owned();
    series.style = "line".to_owned();
    assert_eq!(series_summary(&[series]).len(), 1);
}

#[test]
fn permissions_and_manifests_hit_the_negative_arms() {
    use crisol_core::agent::Permissions;
    let permissions = Permissions::read_write();
    assert!(!permissions.read_only);
    let permissions = permissions.require_confirmation(["delete"]);
    assert!(permissions.sensitive_commands.contains("delete"));
    assert!(permissions.confirmation_token.is_none());
    let permissions = Permissions::default().allow_commands(["save"]);
    assert!(permissions.allowed_commands.expect("allowed").contains("save"));
}

#[test]
fn theme_studio_hits_adjustment_and_import_errors() {
    use crisol_core::color::Rgba;
    use crisol_core::theme::Theme;
    let mut theme = Theme::light();
    theme.text = Rgba::from_rgb(0xf0, 0xf0, 0xf0);
    theme.text_muted = Rgba::from_rgb(0xf0, 0xf0, 0xf0);
    theme.surface = Rgba::from_rgb(0xf0, 0xf0, 0xf0);
    let theme = theme.ensure_aa();
    assert!(theme.accessibility_issues().is_empty());
    let high = theme.high_contrast();
    assert!(high.accessibility_issues().is_empty());
    assert!(Theme::from_vscode_json("{}").is_err());
    assert!(Theme::from_vscode_json(r##"{"colors":{"editor.background":"#000000"}}"##).is_err());
    assert!(
        Theme::from_vscode_json(
            r##"{"colors":{"editor.background":"#000000","foreground":"#ffffff","focusBorder":"#123456"}}"##
        )
        .is_ok()
    );
}

#[test]
fn dataset_view_and_mutation_branches() {
    use crisol_core::data::{Bounds, Column, Dataset};
    let mut data = Dataset::with_rows(3);
    assert_eq!(data.row_count(), 3);
    data.push_column(Column::floats("f", vec![1.0, f64::NAN, 3.0]).with_validity([true, false, true]));
    assert_eq!(data.column(9).map(Column::len), None);
    assert_eq!(data.row(0).len(), 1);
    assert_eq!(data.matching_rows(|row, _| row % 2 == 0), [0, 2]);
    let bounds = Bounds::from_corners([0.0, 0.0], [2.0, 2.0]);
    assert_eq!(data.rows_in_bounds("f", "f", bounds), [0]);
    assert!(data.rows_in_bounds("missing", "f", bounds).is_empty());
    let empty = Bounds::from_corners([10.0, 10.0], [20.0, 20.0]);
    assert!(data.rows_in_bounds("f", "f", empty).is_empty());
    assert_eq!(data.point_at_row("f", "f", 1), None);
    assert_eq!(data.point_at_row("f", "f", 0), Some([1.0, 1.0]));
}

#[test]
fn registry_iteration_and_unknown_operations() {
    use crisol_core::commands::{Command, CommandId, CommandRegistry};
    let mut registry = CommandRegistry::new();
    let id = CommandId::new("a.b");
    assert!(registry.remove(&id).is_none());
    assert!(registry.get_mut(&id).is_none());
    assert!(registry.default_binding(&id).is_none());
    assert!(
        registry
            .owner_of(&crisol_core::commands::KeySequence::parse("Ctrl+S").expect("q"), None)
            .is_none()
    );
    registry.register_all([Command::new("a.b", "A"), Command::new("c.d", "C")]);
    assert_eq!(registry.iter().count(), 2);
    assert!(registry.get_mut(&id).is_some());
    assert_eq!(
        registry.owner_of(&crisol_core::commands::KeySequence::parse("Ctrl+S").expect("q"), None),
        None
    );
    registry.unbind(&id);
    assert!(registry.binding(&id).is_none());
    assert!(registry.bindings().is_empty());
    assert!(registry.remove(&id).is_some());
}

#[test]
fn bounds_invalid_combinations_and_tab_edges() {
    use crisol_core::agent::accessibility_tree;
    use crisol_core::data::Bounds;
    use crisol_core::spec::{HostSpec, WidgetSpec};
    let infinite = Bounds {
        min_x: f64::NEG_INFINITY,
        max_x: 0.0,
        min_y: 0.0,
        max_y: 1.0,
    };
    assert!(!infinite.is_valid());
    let nan = Bounds {
        min_x: f64::NAN,
        max_x: 0.0,
        min_y: 0.0,
        max_y: 1.0,
    };
    assert!(!nan.is_valid());
    let mut spec = HostSpec::default();
    spec.widgets = vec![
        WidgetSpec::Tabs {
            id: "t".to_owned(),
            tabs: vec![],
            active: 9,
            children: vec![],
        },
        WidgetSpec::Button {
            id: "b".to_owned(),
            label: String::new(),
            variant: String::new(),
            enabled: true,
        },
    ];
    let tree = accessibility_tree(&spec);
    assert_eq!(tree.len(), 2);
}

#[test]
fn accessibility_tabs_active_and_tree_children() {
    use crisol_core::agent::accessibility_tree;
    use crisol_core::spec::{HostSpec, TreeSpec, WidgetSpec};
    let mut spec = HostSpec::default();
    let mut child = TreeSpec::default();
    child.key = "child".to_owned();
    child.label = "Child".to_owned();
    let mut root = TreeSpec::default();
    root.key = "root".to_owned();
    root.label = "Root".to_owned();
    root.children = vec![child];
    spec.widgets = vec![
        WidgetSpec::Tabs {
            id: "t".to_owned(),
            tabs: vec!["A".to_owned(), "B".to_owned()],
            active: 1,
            children: vec![vec![WidgetSpec::Spacer { height: 1.0 }]],
        },
        WidgetSpec::Tree {
            id: "tree".to_owned(),
            nodes: vec![root],
            selected: Some("child".to_owned()),
        },
    ];
    let tree = accessibility_tree(&spec);
    assert_eq!(tree.len(), 2);
    assert_eq!(tree[0].children.len(), 2);
    assert!(!tree[1].children.is_empty());
}
