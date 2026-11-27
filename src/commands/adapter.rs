//! The egui input adapter for the core command registry.
//!
//! Keys are mapped by the private `keys` module; this file maps modifiers and turns egui events
//! into [`CommandRegistry::handle_key`] calls. Only the events the core claims are
//! consumed, so text fields still receive their keys (CORE-KEY-01..03).

use egui::{Context, Event};

use crate::core::commands::{CommandId, CommandRegistry, Key, KeyChord, Modifiers, WhenContext};

pub use super::keys::{from_egui_key, to_egui_key};

/// Convert pressed egui modifiers to the core set.
pub fn from_egui_modifiers(modifiers: egui::Modifiers) -> Modifiers {
    Modifiers {
        alt: modifiers.alt,
        ctrl: modifiers.ctrl,
        shift: modifiers.shift,
        mac_cmd: modifiers.mac_cmd,
        command: modifiers.command,
    }
}

/// Convert a core modifier set to egui.
pub fn to_egui_modifiers(modifiers: Modifiers) -> egui::Modifiers {
    egui::Modifiers {
        alt: modifiers.alt,
        ctrl: modifiers.ctrl,
        shift: modifiers.shift,
        mac_cmd: modifiers.mac_cmd,
        command: modifiers.command,
    }
}

/// The chord pressed this frame, for the keybindings editor.
pub fn pressed_chord(ctx: &Context) -> Option<KeyChord> {
    let mut chord = None;
    ctx.input(|input| {
        for event in &input.events {
            if let Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = event
            {
                chord = Some(KeyChord::new(from_egui_modifiers(*modifiers), from_egui_key(*key)));
                break;
            }
        }
    });
    chord
}

/// Resolve this frame's key presses against a registry.
///
/// Time comes from egui's input clock, which the test harness advances by `step_dt`.
pub fn shortcut(registry: &mut CommandRegistry, ctx: &Context, context: &WhenContext) -> Option<CommandId> {
    let now = ctx.input(|input| input.time);
    let mut outcome = None;
    ctx.input_mut(|input| {
        let mut index = 0;
        while index < input.events.len() {
            let consumed = match &input.events[index] {
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => {
                    let result =
                        registry.handle_key(from_egui_key(*key), from_egui_modifiers(*modifiers), now, context);
                    if result.command.is_some() {
                        outcome = result.command;
                    }
                    result.consumed
                }
                _ => false,
            };
            if consumed {
                input.events.remove(index);
            } else {
                index += 1;
            }
        }
    });
    outcome
}

/// A chord from one egui key and modifier set, for tests and applications.
pub fn chord_from_egui(modifiers: egui::Modifiers, key: Key) -> KeyChord {
    KeyChord::new(from_egui_modifiers(modifiers), key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modifiers_round_trip() {
        for modifiers in [
            egui::Modifiers::NONE,
            egui::Modifiers::COMMAND,
            egui::Modifiers::CTRL,
            egui::Modifiers::ALT,
            egui::Modifiers::SHIFT,
            egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
        ] {
            let core = from_egui_modifiers(modifiers);
            assert_eq!(to_egui_modifiers(core), modifiers);
        }
    }

    #[test]
    fn shortcuts_respect_context_and_enabled_state() {
        let ctx = Context::default();
        let mut registry = CommandRegistry::new();
        registry.register(crate::core::commands::Command::new("file.save", "Save").shortcut("Ctrl+S"));
        registry.register(
            crate::core::commands::Command::new("edit.paste", "Paste")
                .shortcut("Ctrl+V")
                .when("editorFocus"),
        );
        let context = WhenContext::new().with("editorFocus");
        let mut hits = Vec::new();
        for (key, modifiers) in [
            (egui::Key::S, egui::Modifiers::COMMAND),
            (egui::Key::V, egui::Modifiers::COMMAND),
        ] {
            let input = egui::RawInput {
                events: vec![Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers,
                }],
                ..egui::RawInput::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                hits.push(shortcut(&mut registry, ui.ctx(), &context));
            });
            output.textures_delta.clear();
        }
        assert_eq!(hits[0], Some(CommandId::new("file.save")));
        assert_eq!(hits[1], Some(CommandId::new("edit.paste")));
    }

    #[test]
    fn chord_sequences_wait_for_the_second_chord() {
        let ctx = Context::default();
        let mut registry = CommandRegistry::new();
        registry.register(
            crate::core::commands::Command::new("workbench.keybindings", "Keybindings").shortcut("Ctrl+K Ctrl+S"),
        );
        let context = WhenContext::new();
        let mut first = None;
        let mut pending = 0;
        let input = egui::RawInput {
            events: vec![Event::Key {
                key: egui::Key::K,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::COMMAND,
            }],
            ..egui::RawInput::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            first = shortcut(&mut registry, ui.ctx(), &context);
            pending = registry.pending().len();
        });
        output.textures_delta.clear();
        assert_eq!(first, None);
        assert_eq!(pending, 1);
        let mut second = None;
        let input = egui::RawInput {
            events: vec![Event::Key {
                key: egui::Key::S,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::COMMAND,
            }],
            ..egui::RawInput::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            second = shortcut(&mut registry, ui.ctx(), &context);
        });
        output.textures_delta.clear();
        assert_eq!(second, Some(CommandId::new("workbench.keybindings")));
    }

    #[test]
    fn a_shortcut_consumes_only_its_own_key() {
        let ctx = Context::default();
        let mut registry = CommandRegistry::new();
        registry.register(crate::core::commands::Command::new("file.save", "Save").shortcut("Ctrl+S"));
        let context = WhenContext::new();
        let mut hit = None;
        let mut leftover = None;
        let input = egui::RawInput {
            events: vec![
                Event::Key {
                    key: egui::Key::S,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::COMMAND,
                },
                Event::Key {
                    key: egui::Key::A,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            ..egui::RawInput::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            hit = shortcut(&mut registry, ui.ctx(), &context);
            leftover = Some(ui.ctx().input(|input| input.events.len()));
        });
        output.textures_delta.clear();
        assert_eq!(hit, Some(CommandId::new("file.save")));
        assert_eq!(leftover, Some(1));
    }

    #[test]
    fn press_and_hold_is_reported_as_a_core_chord() {
        let ctx = Context::default();
        let input = egui::RawInput {
            events: vec![Event::Key {
                key: egui::Key::K,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::COMMAND,
            }],
            ..egui::RawInput::default()
        };
        let mut chord = None;
        let mut output = ctx.run_ui(input, |ui| chord = pressed_chord(ui.ctx()));
        output.textures_delta.clear();
        let chord = chord.expect("chord");
        assert_eq!(chord.key, Key::K);
        assert!(chord.modifiers.command);
    }
}
