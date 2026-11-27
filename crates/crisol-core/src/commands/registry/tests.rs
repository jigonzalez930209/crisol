//! Unit tests for the command registry.

use super::*;
use crate::commands::{ArgSchema, Key, Modifiers, When, WhenContext};

fn registry() -> CommandRegistry {
    let mut registry = CommandRegistry::new();
    registry.register(Command::new("file.save", "Save").shortcut("Ctrl+S"));
    registry.register(Command::new("file.save-as", "Save As…").shortcut("Ctrl+Shift+S"));
    registry.register(
        Command::new("edit.paste", "Paste")
            .shortcut("Ctrl+V")
            .when("editorFocus"),
    );
    registry
}

#[test]
fn commands_keep_metadata_and_state() {
    let mut registry = registry();
    let id = CommandId::new("file.save");
    assert_eq!(registry.len(), 3);
    assert_eq!(registry.get(&id).map(|command| command.title.as_str()), Some("Save"));
    assert!(registry.set_enabled(&id, false));
    assert!(!registry.get(&id).expect("save").is_enabled());
    assert_eq!(registry.categories(), ["General"]);
}

#[test]
fn conflicting_bindings_are_reported_not_applied() {
    let mut registry = registry();
    registry.register(Command::new("file.duplicate", "Duplicate").shortcut("Ctrl+S"));
    assert_eq!(registry.conflicts().len(), 1);
    assert_eq!(registry.conflicts()[0].command, CommandId::new("file.duplicate"));
    registry.register(Command::new("file.other", "Other").shortcut("Ctrl+S"));
    assert_eq!(registry.conflicts().len(), 2);
}

#[test]
fn rebinding_rejects_a_sequence_owned_by_another_command() {
    let mut registry = registry();
    let paste = CommandId::new("edit.paste");
    let error = registry
        .bind(&paste, KeySequence::parse("Ctrl+S").expect("sequence"))
        .expect_err("conflict");
    assert!(matches!(error, BindingError::Conflict { .. }));
    registry
        .bind(&paste, KeySequence::parse("Ctrl+Shift+V").expect("sequence"))
        .expect("bind");
    assert_eq!(
        registry.binding(&paste).map(ToString::to_string),
        Some("Ctrl+Shift+V".to_owned())
    );
    registry.reset_binding(&paste);
    assert_eq!(
        registry.binding(&paste).map(ToString::to_string),
        Some("Ctrl+V".to_owned())
    );
}

fn key(registry: &mut CommandRegistry, sequence: &str, now: f64, context: &WhenContext) -> KeyOutcome {
    let chord = KeyChord::parse(sequence).expect("chord");
    registry.handle_key(chord.key, chord.modifiers, now, context)
}

#[test]
fn shortcuts_respect_context_enabled_state_and_consumption() {
    let mut registry = registry();
    let context = WhenContext::new().with("editorFocus");
    assert_eq!(
        key(&mut registry, "Ctrl+S", 0.0, &context).command,
        Some(CommandId::new("file.save"))
    );
    assert_eq!(
        key(&mut registry, "Ctrl+V", 0.0, &context).command,
        Some(CommandId::new("edit.paste"))
    );
    let empty = WhenContext::new();
    assert_eq!(key(&mut registry, "Ctrl+V", 0.0, &empty).command, None);
    assert!(!key(&mut registry, "Ctrl+V", 0.0, &empty).consumed);
    registry.set_enabled(&CommandId::new("file.save"), false);
    assert_eq!(key(&mut registry, "Ctrl+S", 0.0, &context).command, None);
    assert!(!key(&mut registry, "Ctrl+Q", 0.0, &context).consumed);
}

#[test]
fn chord_sequences_wait_for_the_second_chord_and_time_out() {
    let mut registry = CommandRegistry::new();
    registry.register(Command::new("workbench.keybindings", "Keybindings").shortcut("Ctrl+K Ctrl+S"));
    let context = WhenContext::new();
    let first = key(&mut registry, "Ctrl+K", 0.0, &context);
    assert!(first.consumed);
    assert_eq!(first.command, None);
    assert_eq!(registry.pending().len(), 1);
    let second = key(&mut registry, "Ctrl+S", 1.0, &context);
    assert_eq!(second.command, Some(CommandId::new("workbench.keybindings")));
    assert!(registry.pending().is_empty());

    let first = key(&mut registry, "Ctrl+K", 2.0, &context);
    assert!(first.consumed);
    let late = key(
        &mut registry,
        "Ctrl+S",
        2.0 + CommandRegistry::DEFAULT_TIMEOUT + 0.1,
        &context,
    );
    assert!(!late.consumed);
    assert!(registry.pending().is_empty());
}

#[test]
fn a_wrong_second_chord_abandons_the_sequence() {
    let mut registry = CommandRegistry::new();
    registry.register(Command::new("workbench.keybindings", "Keybindings").shortcut("Ctrl+K Ctrl+S"));
    let context = WhenContext::new();
    assert!(key(&mut registry, "Ctrl+K", 0.0, &context).consumed);
    assert!(!key(&mut registry, "Ctrl+O", 0.1, &context).consumed);
    assert!(registry.pending().is_empty());
}

#[test]
fn recent_commands_keep_the_newest_twelve() {
    let mut registry = registry();
    for index in 0..20 {
        registry.note_used(CommandId::new(format!("command.{index}")));
    }
    assert_eq!(registry.recent().count(), 12);
    assert_eq!(
        registry.recent().next().map(ToString::to_string),
        Some("command.19".to_owned())
    );
}

#[test]
fn palette_entries_respect_context_and_enabled_state() {
    let mut registry = registry();
    let context = WhenContext::new();
    assert_eq!(registry.palette_entries(&context).len(), 2);
    registry.set_enabled(&CommandId::new("file.save"), false);
    let entries = registry.palette_entries(&context);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].label, "Save As…");
    let selection = WhenContext::new().with("editorFocus");
    assert_eq!(registry.palette_entries(&selection).len(), 2);
}

#[test]
fn invalid_identifiers_are_visible() {
    assert!(CommandId::new("file.save").is_valid());
    assert!(CommandId::new("file.save").is_namespaced());
    assert!(!CommandId::new("file save").is_valid());
    assert!(!CommandId::new("save").is_namespaced());
}

#[cfg(feature = "serde")]
#[test]
fn commands_and_ids_round_trip_through_json() {
    let id = CommandId::new("file.save");
    let json = serde_json::to_string(&id).expect("serialize");
    assert_eq!(json, "\"file.save\"");
    let back: CommandId = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(back, id);
    let when = When::parse("editorFocus").expect("when");
    let command = Command::new("file.save", "Save")
        .when(when.to_string())
        .args(ArgSchema::text("path", "Path"));
    let json = serde_json::to_string(&command).expect("command");
    let back: Command = serde_json::from_str(&json).expect("deserialize command");
    assert_eq!(back.id, command.id);
    assert_eq!(back.args, command.args);
}

#[test]
fn modifiers_from_a_pattern_reach_the_same_command() {
    let mut registry = registry();
    let context = WhenContext::new();
    let outcome = registry.handle_key(Key::S, Modifiers::COMMAND, 0.0, &context);
    assert_eq!(outcome.command, Some(CommandId::new("file.save")));
    let outcome = registry.handle_key(Key::A, Modifiers::COMMAND, 0.0, &context);
    assert_eq!(outcome.command, None);
    assert!(!outcome.consumed);
}
