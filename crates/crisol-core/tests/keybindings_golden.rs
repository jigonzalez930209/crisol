//! The core registry reproduces the 0.1.3 keybinding table exactly.
//!
//! spec: CORE-KEY-02 CORE-KEY-03 CORE-KEY-04 CORE-DET-02
#![cfg(all(feature = "serde", not(miri)))]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

// spec: CORE-KEY-04, SWAP-03
use std::path::PathBuf;

use crisol_core::commands::{Command, CommandRegistry, Key, KeyChord, KeySequence, Modifiers, WhenContext};
use crisol_core::time::{Clock, ManualClock};

fn fixture() -> serde_json::Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/keybindings/golden.json");
    serde_json::from_str(&std::fs::read_to_string(path).expect("fixture")).expect("json")
}

fn registry() -> CommandRegistry {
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
    registry
}

#[test]
fn the_command_table_matches() {
    let golden = fixture();
    let registry = registry();
    let expected = golden["commands"].as_array().expect("commands");
    assert_eq!(expected.len(), registry.len());
    for entry in expected {
        let id = entry["id"].as_str().expect("id");
        let command = registry
            .get(&crisol_core::commands::CommandId::new(id))
            .expect("command");
        assert_eq!(entry["title"], command.title, "{id}");
        assert_eq!(entry["category"], command.category, "{id}");
        assert_eq!(entry["when"], command.when.to_string(), "{id}");
        assert_eq!(entry["enabled"], command.is_enabled(), "{id}");
        let keys = registry.binding(&command.id).map(ToString::to_string);
        assert_eq!(entry["keys"].as_str(), keys.as_deref(), "{id}");
    }
}

#[test]
fn the_binding_order_matches() {
    let golden = fixture();
    let registry = registry();
    let expected = golden["bindings"].as_array().expect("bindings");
    let actual: Vec<(String, String)> = registry
        .bindings()
        .into_iter()
        .map(|(sequence, command)| (sequence.to_string(), command.to_string()))
        .collect();
    assert_eq!(actual.len(), expected.len());
    for (index, entry) in expected.iter().enumerate() {
        assert_eq!(entry["keys"], actual[index].0, "binding {index}");
        assert_eq!(entry["command"], actual[index].1, "binding {index}");
    }
}

#[test]
fn the_conflicts_match() {
    let golden = fixture();
    let registry = registry();
    let expected = golden["conflicts"].as_array().expect("conflicts");
    assert_eq!(expected.len(), registry.conflicts().len());
    for (entry, conflict) in expected.iter().zip(registry.conflicts()) {
        assert_eq!(entry["command"], conflict.command.to_string());
        assert_eq!(entry["existing"], conflict.existing.to_string());
        assert_eq!(entry["sequence"], conflict.sequence.to_string());
    }
}

#[test]
fn the_palette_rows_match() {
    let golden = fixture();
    let registry = registry();
    let expected = golden["palette"].as_array().expect("palette");
    for case in expected {
        let mut context = WhenContext::new();
        let keys = case["context"].as_str().expect("context");
        for key in keys.split(',').filter(|key| !key.is_empty()) {
            context.insert(key);
        }
        let actual: Vec<String> = registry
            .palette_entries(&context)
            .into_iter()
            .map(|entry| entry.value.to_string())
            .collect();
        let expected: Vec<String> = case["commands"]
            .as_array()
            .expect("commands")
            .iter()
            .map(|value| value.as_str().expect("id").to_owned())
            .collect();
        assert_eq!(actual, expected, "context {keys}");
    }
}

#[test]
fn a_sequence_is_resolved_with_a_manual_clock() {
    let clock = ManualClock::new();
    let mut registry = CommandRegistry::new();
    registry.register(Command::new("workbench.keybindings", "Keyboard Shortcuts").shortcut("Ctrl+K Ctrl+S"));
    let context = WhenContext::new();
    let first = KeyChord::parse("Ctrl+K").expect("first");
    let outcome = registry.handle_key(first.key, first.modifiers, clock.now(), &context);
    assert!(outcome.consumed);
    assert_eq!(outcome.command, None);
    clock.advance(0.4);
    let second = KeyChord::parse("Ctrl+S").expect("second");
    let outcome = registry.handle_key(second.key, second.modifiers, clock.now(), &context);
    assert_eq!(
        outcome.command.map(|id| id.to_string()),
        Some("workbench.keybindings".to_owned())
    );

    clock.advance(0.1);
    let first = KeyChord::parse("Ctrl+K").expect("first");
    assert!(
        registry
            .handle_key(first.key, first.modifiers, clock.now(), &context)
            .consumed
    );
    clock.advance(registry.pending_timeout() + 0.01);
    let second = KeyChord::parse("Ctrl+S").expect("second");
    let outcome = registry.handle_key(second.key, second.modifiers, clock.now(), &context);
    // The prefix expired, and this registry has no single Ctrl+S binding.
    assert_eq!(outcome.command, None);
}

#[test]
fn every_key_and_modifier_combination_round_trips_through_text() {
    // `Ctrl` and `Command` are the same stored bit in 0.1.3 (the platform key), so the
    // canonical combinations are the 8 below; they cover every modifier and key.
    let modifiers = [
        Modifiers::NONE,
        Modifiers::COMMAND,
        Modifiers::MAC_CMD,
        Modifiers::ALT,
        Modifiers::SHIFT,
        Modifiers::COMMAND | Modifiers::SHIFT,
        Modifiers::COMMAND | Modifiers::ALT,
        Modifiers::COMMAND | Modifiers::ALT | Modifiers::SHIFT,
    ];
    for key in Key::ALL {
        for modifiers in modifiers {
            let sequence = KeySequence::chord(KeyChord::new(modifiers, key));
            let text = sequence.to_string();
            let back = KeySequence::parse(&text).expect("parse");
            assert_eq!(back.len(), 1);
            assert_eq!(back.chords()[0].key, key, "{text}");
            assert_eq!(back.chords()[0].modifiers, modifiers, "{text}");
        }
    }
}
