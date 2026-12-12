//! Pixel checks for interaction fixes: two routes to the same state draw the same frame.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use crisol::commands::{Command, CommandRegistry, KeybindingsEditorState, KeybindingsLabels, show_keybindings_editor};
use crisol::components::{DataGrid, DataGridState, SortDirection};
use crisol::core::data::{Column, Dataset};
use crisol::egui::{self, Key, Modifiers};
use crisol::{PaletteItem, PaletteLabels, PaletteState, ThemeId, theme};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

fn harness<S>(state: S, ui: impl FnMut(&mut egui::Ui, &mut S) + 'static) -> Harness<'static, S> {
    Harness::builder()
        .with_size(egui::vec2(640.0, 440.0))
        .with_max_steps(16)
        .with_context_setup(|ctx| theme::apply_id(ctx, ThemeId::GithubDark))
        .build_ui_state(ui, state)
}

fn frame<S>(harness: &mut Harness<'_, S>) -> Vec<u8> {
    // Two settle runs, so a caret or a fade cannot make equal states look different.
    harness.run();
    harness.run();
    harness.render().expect("render").into_raw()
}

fn grid(values: &[f64], sort: Option<(usize, SortDirection)>) -> Vec<u8> {
    let data = Dataset::from_columns([Column::floats("v", values.to_vec())]);
    let state = DataGridState {
        sort,
        ..DataGridState::default()
    };
    let mut harness = harness((data, state), |ui, (data, state)| {
        let _ = DataGrid::new(data, state).show(ui);
    });
    frame(&mut harness)
}

#[test]
fn a_grid_with_nan_sorts_the_same_from_any_starting_order() {
    let ascending = Some((0, SortDirection::Ascending));
    let one = [3.0, f64::NAN, 1.0, 5.0, f64::NAN, 2.0, 4.0];
    let other = [f64::NAN, 5.0, 4.0, f64::NAN, 3.0, 2.0, 1.0];
    assert!(grid(&one, ascending) == grid(&other, ascending));
    assert!(grid(&one, None) != grid(&other, None), "the check must see the rows");
}

#[derive(Default)]
struct Palette {
    state: PaletteState,
    chosen: Option<usize>,
}

fn palette() -> Harness<'static, Palette> {
    let mut start = Palette::default();
    start.state.open();
    harness(start, |ui, palette| {
        let items: Vec<PaletteItem<usize>> = ["Open File", "Save File", "Close Editor", "Toggle Sidebar"]
            .iter()
            .enumerate()
            .map(|(value, label)| PaletteItem {
                label: (*label).to_owned(),
                detail: String::new(),
                value,
            })
            .collect();
        let labels = PaletteLabels {
            title: "Palette",
            hint: "Type…",
            empty: "Nothing",
            close: "Close",
        };
        palette.chosen = crisol::show_palette(ui.ctx(), &mut palette.state, labels, &items).or(palette.chosen);
    })
}

#[test]
fn the_palette_highlight_follows_the_arrow_keys() {
    let after = |keys: &[Key]| {
        let mut harness = palette();
        harness.run();
        for key in keys {
            harness.key_press(*key);
            harness.run();
        }
        frame(&mut harness)
    };
    let start = after(&[]);
    let second = after(&[Key::ArrowDown]);
    assert!(start != second, "the highlight did not move");
    assert!(second == after(&[Key::ArrowDown, Key::ArrowDown, Key::ArrowUp]));
    assert!(start == after(&[Key::ArrowDown, Key::ArrowUp, Key::ArrowUp]));

    let mut harness = palette();
    harness.run();
    for key in [Key::ArrowDown, Key::ArrowDown, Key::Enter] {
        harness.key_press(key);
        harness.run();
    }
    assert_eq!(harness.state().chosen, Some(2));
}

#[test]
fn holding_ctrl_does_not_end_a_recording() {
    let mut registry = CommandRegistry::new();
    registry.register(Command::new("file.save", "Save").shortcut("Ctrl+S"));
    let mut editor = KeybindingsEditorState::default();
    editor.open();
    let mut harness = harness((editor, registry), |ui, (editor, registry)| {
        show_keybindings_editor(ui.ctx(), editor, registry, KeybindingsLabels::default());
    });
    harness.run();
    harness.get_by_label("Rebind").click();
    let recording = frame(&mut harness);
    for key in [Key::ControlLeft, Key::ShiftRight] {
        harness.key_down(key);
        harness.run();
        harness.key_up(key);
    }
    assert!(recording == frame(&mut harness), "a bare modifier changed the editor");
    assert!(harness.state().0.recording.is_some());
    harness.key_press_modifiers(Modifiers::COMMAND, Key::K);
    assert!(recording != frame(&mut harness));
    assert!(harness.state().0.recording.is_none());
}
