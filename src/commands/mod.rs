//! Named commands, contexts, rebindable keys, and the palette built on them.
//!
//! The metadata, the `when` language, the key syntax, the sequence state, and the
//! conflict rules live in [`crate::core::commands`]; this module is the egui adapter and
//! the widget layer (CORE-KEY-01..04, SWAP-01). A workbench application describes each
//! action once as a [`Command`], registers it in a [`CommandRegistry`], and lets menus,
//! the palette, the title bar, context menus, and keyboard shortcuts read that registry.
//!
//! ```
//! use crisol::commands::{Command, CommandRegistry, WhenContext};
//!
//! let mut registry = CommandRegistry::new();
//! registry.register(Command::new("file.save", "Save").shortcut("Ctrl+S"));
//! registry.register(
//!     Command::new("edit.paste", "Paste")
//!         .shortcut("Ctrl+V")
//!         .when("editorFocus && !dialogOpen"),
//! );
//!
//! let context = WhenContext::new().with("editorFocus");
//! assert_eq!(registry.palette_entries(&context).len(), 2);
//! ```

pub mod adapter;
mod editor;
mod keys;
mod menu;
mod palette;
mod paste;

pub use crate::core::commands::{
    ArgKind, ArgSchema, BindingError, Command, CommandId, CommandRegistry, CommandState, DIALOG_OPEN, DIRTY,
    EDITOR_FOCUS, HAS_SELECTION, Key, KeyChord, KeyOutcome, KeySequence, KeybindingEntry, Keybindings,
    KeybindingsError, Modifiers, PALETTE_OPEN, ParseKeyError, READ_ONLY, When, WhenContext,
};

pub use adapter::{
    chord_from_egui, from_egui_key, from_egui_modifiers, pressed_chord, shortcut, to_egui_key, to_egui_modifiers,
};
pub use editor::{KeybindingChange, KeybindingsEditorState, KeybindingsLabels, show_keybindings_editor};
pub use menu::{command_menu_groups, show_command_menu};
pub use palette::{CommandPaletteLabels, command_palette_items, show_command_palette};
