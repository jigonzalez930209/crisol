//! The egui input adapter for the core command registry.
//!
//! Keys are mapped by the private `keys` module; this file maps modifiers and turns egui events
//! into [`CommandRegistry::handle_key`] calls. Only the events the core claims are
//! consumed, so text fields still receive their keys (CORE-KEY-01..03).

use egui::{Context, Event};

use super::paste;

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

fn is_clipboard(event: &Event) -> bool {
    matches!(event, Event::Copy | Event::Cut | Event::Paste(_) | Event::PasteImage(_))
}

/// Whether an event is one of the clipboard keys, which belong to a focused text field.
fn is_clipboard_key(event: &Event) -> bool {
    match event {
        Event::Key { key, modifiers, .. } => {
            matches!(key, egui::Key::C | egui::Key::X | egui::Key::V) && modifiers.command_only()
        }
        _ => is_clipboard(event),
    }
}

/// The key press an event stands for.
///
/// egui turns Ctrl/Cmd+C, X and V into clipboard events and sends no key event for them,
/// so they are turned back into the chord the user pressed.
fn key_press(event: &Event, held: egui::Modifiers) -> Option<(Key, Modifiers)> {
    let clipboard = |letter: Key, dedicated: Key| {
        let key = if held.command { letter } else { dedicated };
        Some((key, from_egui_modifiers(held)))
    };
    // The browser sends the key press itself as well as the clipboard event.
    if cfg!(target_arch = "wasm32") && is_clipboard(event) {
        return None;
    }
    match event {
        Event::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } => Some((from_egui_key(*key), from_egui_modifiers(*modifiers))),
        Event::Copy => clipboard(Key::C, Key::Copy),
        Event::Cut => clipboard(Key::X, Key::Cut),
        Event::Paste(_) | Event::PasteImage(_) => clipboard(Key::V, Key::Paste),
        _ => None,
    }
}

/// The chord pressed this frame, for the keybindings editor.
pub fn pressed_chord(ctx: &Context) -> Option<KeyChord> {
    paste::watch(ctx);
    ctx.input(|input| {
        input
            .events
            .iter()
            .filter_map(|event| key_press(event, input.modifiers))
            .find(|(key, _)| !key.is_modifier())
            .map(|(key, modifiers)| KeyChord::new(modifiers, key))
    })
}

/// Resolve this frame's key presses against a registry.
///
/// Time comes from egui's input clock, which the test harness advances by `step_dt`.
pub fn shortcut(registry: &mut CommandRegistry, ctx: &Context, context: &WhenContext) -> Option<CommandId> {
    paste::watch(ctx);
    let now = ctx.input(|input| input.time);
    // A focused text field keeps its clipboard.
    let typing = ctx.egui_wants_keyboard_input();
    let mut outcome = None;
    ctx.input_mut(|input| {
        let held = input.modifiers;
        let mut index = 0;
        while index < input.events.len() {
            let event = &input.events[index];
            let clipboard = is_clipboard_key(event);
            let press = key_press(event, held).filter(|_| !(clipboard && typing));
            let consumed = press.is_some_and(|(key, modifiers)| {
                let result = registry.handle_key(key, modifiers, now, context);
                if result.command.is_some() {
                    outcome = result.command;
                }
                result.consumed
            });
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

    fn run(ctx: &Context, event: Event, held: egui::Modifiers, mut with: impl FnMut(&Context)) {
        let input = egui::RawInput {
            events: vec![Event::ModifiersChanged(held), event],
            ..egui::RawInput::default()
        };
        let mut output = ctx.run_ui(input, |ui| with(ui.ctx()));
        output.textures_delta.clear();
    }

    #[test]
    fn a_modifier_alone_is_not_a_chord() {
        let held = egui::Modifiers::CTRL | egui::Modifiers::COMMAND;
        let event = Event::Key {
            key: egui::Key::ControlLeft,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: held,
        };
        let mut chord = None;
        run(&Context::default(), event, held, |ctx| chord = pressed_chord(ctx));
        assert_eq!(chord, None);
    }

    #[test]
    fn clipboard_events_reach_their_bindings() {
        let ctx = Context::default();
        let mut registry = CommandRegistry::new();
        registry.register(crate::core::commands::Command::new("edit.copy", "Copy").shortcut("Ctrl+C"));
        let context = WhenContext::new();
        let mut hit = None;
        run(&ctx, Event::Copy, egui::Modifiers::COMMAND, |ctx| {
            hit = shortcut(&mut registry, ctx, &context);
        });
        assert_eq!(hit, Some(CommandId::new("edit.copy")));
    }
}
