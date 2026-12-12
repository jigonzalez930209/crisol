//! Telling a Ctrl+V with nothing to paste apart from no key press at all.

use egui::{Context, Event, Key, Modifiers, Plugin, RawInput};

/// The native backend answers Ctrl/Cmd+V with a paste event instead of a key press, and
/// with nothing when the clipboard is empty. All that is left then is the release of
/// `V`, so the missing press is put back in front of it.
#[derive(Default)]
struct EmptyPaste {
    /// The press of `V`, or the paste it turned into, reached the application.
    seen: bool,
    /// Ctrl or Cmd went down and nothing but `V` has happened since.
    armed: bool,
}

impl EmptyPaste {
    fn restore(&mut self, events: &mut Vec<Event>) {
        let mut index = 0;
        while let Some(event) = events.get(index) {
            match *event {
                Event::Paste(_) | Event::PasteImage(_) => self.seen = true,
                Event::Key {
                    key: Key::ControlLeft | Key::ControlRight | Key::SuperLeft | Key::SuperRight,
                    pressed,
                    ..
                } => self.armed |= pressed,
                Event::Key {
                    key: Key::V,
                    pressed: true,
                    ..
                } => self.seen = true,
                Event::Key {
                    key: Key::V,
                    pressed: false,
                    modifiers,
                    ..
                } => {
                    // Ctrl may already be up again when `V` is released.
                    if !self.seen && (self.armed || modifiers.command) {
                        events.insert(index, press(modifiers | Modifiers::COMMAND));
                        index += 1;
                    }
                    self.seen = false;
                    self.armed = false;
                }
                Event::Key { pressed: true, .. } => self.armed = false,
                Event::WindowFocused(false) => *self = Self::default(),
                _ => {}
            }
            index += 1;
        }
    }
}

fn press(modifiers: Modifiers) -> Event {
    Event::Key {
        key: Key::V,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

impl Plugin for EmptyPaste {
    fn debug_name(&self) -> &'static str {
        "crisol empty paste"
    }

    fn input_hook(&mut self, _ctx: &Context, input: &mut RawInput) {
        self.restore(&mut input.events);
    }
}

/// Start restoring those presses on `ctx`. Asking again changes nothing.
pub(super) fn watch(ctx: &Context) {
    ctx.add_plugin(EmptyPaste::default());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(key: Key, pressed: bool, modifiers: Modifiers) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        }
    }

    fn presses_of_v(events: &[Event]) -> usize {
        events
            .iter()
            .filter(|event| {
                matches!(
                    event,
                    Event::Key {
                        key: Key::V,
                        pressed: true,
                        ..
                    }
                )
            })
            .count()
    }

    fn restored(mut events: Vec<Event>) -> usize {
        EmptyPaste::default().restore(&mut events);
        presses_of_v(&events)
    }

    #[test]
    fn only_a_swallowed_press_is_put_back() {
        let ctrl = Modifiers::COMMAND;
        let none = Modifiers::NONE;
        let down = key(Key::ControlLeft, true, ctrl);
        let up = key(Key::V, false, ctrl);
        // Empty clipboard, with Ctrl released after or before V.
        assert_eq!(restored(vec![down.clone(), up.clone()]), 1);
        assert_eq!(restored(vec![down.clone(), key(Key::V, false, none)]), 1);
        // A paste arrived, or the press itself did: nothing is missing.
        assert_eq!(
            restored(vec![down.clone(), Event::Paste("x".to_owned()), up.clone()]),
            0
        );
        assert_eq!(restored(vec![key(Key::V, true, none), key(Key::V, false, none)]), 1);
        // A release on its own, as when the window gains focus.
        assert_eq!(restored(vec![key(Key::V, false, none)]), 0);
        // Ctrl used for something else first.
        assert_eq!(
            restored(vec![down, key(Key::A, true, ctrl), key(Key::V, false, none)]),
            0
        );
    }
}
