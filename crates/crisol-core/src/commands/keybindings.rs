//! The keybindings file and the VS Code importer.
//!
//! ```
//! use crisol_core::commands::keybindings;
//! ```

use std::collections::{BTreeMap, BTreeSet};

use super::{BindingError, CommandId, CommandRegistry, KeySequence};

/// One command binding in a keybindings file.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
/// # Example
///
/// ```
/// use crisol_core::commands::KeybindingEntry;
/// ```
pub struct KeybindingEntry {
    /// The command to bind.
    pub command: CommandId,
    /// A chord or a space-separated chord sequence.
    pub keys: String,
    /// An optional context expression. The registry applies command-level contexts;
    /// this field is preserved for round-tripping an imported file.
    pub when: Option<String>,
}

impl KeybindingEntry {
    /// A binding with no context.
    pub fn new(command: impl Into<CommandId>, keys: impl Into<String>) -> Self {
        Self {
            command: command.into(),
            keys: keys.into(),
            when: None,
        }
    }

    /// Attach a context expression.
    pub fn when(mut self, when: impl Into<String>) -> Self {
        self.when = Some(when.into());
        self
    }
}

/// A versioned keybindings file.
///
/// ```json
/// { "version": 1, "bindings": [{ "command": "file.save", "keys": "Ctrl+S" }] }
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct Keybindings {
    /// File format version. Currently 1.
    pub version: u32,
    /// The bindings.
    pub bindings: Vec<KeybindingEntry>,
}

impl Default for Keybindings {
    fn default() -> Self {
        Self::new()
    }
}

impl Keybindings {
    /// The current file version.
    pub const VERSION: u32 = 1;

    /// An empty file.
    pub fn new() -> Self {
        Self {
            version: Self::VERSION,
            bindings: Vec::new(),
        }
    }

    /// Add a binding.
    pub fn with(mut self, entry: KeybindingEntry) -> Self {
        self.bindings.push(entry);
        self
    }

    /// Apply every entry to a registry and return the entries that failed.
    ///
    /// An entry with empty `keys` unbinds its command. The commands the file names give
    /// up their bindings before any is assigned, so two of them can swap shortcuts.
    pub fn apply(&self, registry: &mut CommandRegistry) -> Vec<KeybindingError> {
        let mut errors = Vec::new();
        let mut entries = Vec::new();
        for entry in &self.bindings {
            let unbind = entry.keys.trim().is_empty();
            let sequence = KeySequence::parse(&entry.keys);
            if sequence.is_none() && !unbind {
                errors.push(KeybindingError::InvalidSequence {
                    command: entry.command.clone(),
                    keys: entry.keys.clone(),
                });
                continue;
            }
            entries.push((&entry.command, sequence));
        }
        let mut previous = BTreeMap::new();
        for (command, _) in &entries {
            if registry.get(command).is_some() {
                previous
                    .entry((*command).clone())
                    .or_insert_with(|| registry.override_of(command));
                registry.unbind(command);
            }
        }
        let mut applied = BTreeSet::new();
        for (command, sequence) in entries {
            let outcome = match sequence {
                Some(sequence) => registry.bind(command, sequence),
                None => {
                    registry.unbind(command);
                    Ok(())
                }
            };
            match outcome {
                Ok(()) => {
                    applied.insert(command.clone());
                }
                Err(error) => errors.push(KeybindingError::Binding {
                    command: command.clone(),
                    error,
                }),
            }
        }
        for (command, binding) in previous {
            if !applied.contains(&command) {
                registry.restore_override(&command, binding);
            }
        }
        errors
    }

    /// The active bindings of a registry, ready to save.
    pub fn from_registry(registry: &CommandRegistry) -> Self {
        let mut file = Self::new();
        for (sequence, command) in registry.bindings() {
            file.bindings
                .push(KeybindingEntry::new(command, sequence.to_key_string()));
        }
        // Without these, a removed default came back on the next start.
        for command in registry.iter() {
            if registry.has_override(&command.id) && registry.binding(&command.id).is_none() {
                file.bindings.push(KeybindingEntry::new(command.id.clone(), ""));
            }
        }
        file
    }
}

/// Why a keybindings file entry could not be applied.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
/// # Example
///
/// ```
/// use crisol_core::commands::keybindings::KeybindingError;
/// ```
pub enum KeybindingError {
    /// The shortcut text is invalid.
    #[error("`{command}` has an invalid shortcut `{keys}`")]
    InvalidSequence {
        /// The command.
        command: CommandId,
        /// The invalid text.
        keys: String,
    },
    /// The registry rejected the binding.
    #[error("`{command}` was not bound: {error}")]
    Binding {
        /// The command.
        command: CommandId,
        /// The registry error.
        error: BindingError,
    },
}

/// Why a keybindings file could not be read.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
/// # Example
///
/// ```
/// use crisol_core::commands::KeybindingsError;
/// ```
pub enum KeybindingsError {
    /// The JSON is malformed.
    #[error("invalid keybindings JSON: {0}")]
    Json(String),
    /// The version is newer than this crate understands.
    #[error("unsupported keybindings version {0}")]
    UnsupportedVersion(u32),
    /// The VS Code file is not an array of bindings.
    #[error("invalid VS Code keybindings: {0}")]
    InvalidVscode(String),
}

#[cfg(feature = "serde")]
mod file {
    use super::*;

    #[derive(serde::Deserialize)]
    struct VscodeEntry {
        key: String,
        command: String,
        #[serde(default)]
        when: Option<String>,
    }

    impl Keybindings {
        /// Parse a versioned keybindings file.
        ///
        /// # Errors
        /// When the JSON is malformed or the version is newer than [`Self::VERSION`].
        pub fn from_json(json: &str) -> Result<Self, KeybindingsError> {
            let file: Self = serde_json::from_str(json).map_err(|error| KeybindingsError::Json(error.to_string()))?;
            if file.version > Self::VERSION {
                return Err(KeybindingsError::UnsupportedVersion(file.version));
            }
            Ok(file)
        }

        /// Serialize the file as pretty JSON.
        ///
        /// # Errors
        /// When serialization fails (it does not for these types).
        pub fn to_json(&self) -> Result<String, KeybindingsError> {
            serde_json::to_string_pretty(self).map_err(|error| KeybindingsError::Json(error.to_string()))
        }

        /// Read a `keybindings.json` from VS Code.
        ///
        /// VS Code's file is an array of `{ "key", "command", "when" }` objects. Keys are
        /// normalized to this crate's chord syntax; command ids are kept as written.
        ///
        /// # Errors
        /// When the JSON is not an array of VS Code bindings.
        pub fn import_vscode(json: &str) -> Result<Self, KeybindingsError> {
            let entries: Vec<VscodeEntry> =
                serde_json::from_str(json).map_err(|error| KeybindingsError::InvalidVscode(error.to_string()))?;
            let mut file = Self::new();
            for entry in entries {
                // VS Code writes `-command` to remove a default binding; it is not a command.
                if entry.command.starts_with('-') {
                    continue;
                }
                let keys = normalize_vscode_keys(&entry.key);
                if KeySequence::parse(&keys).is_none() {
                    continue;
                }
                let mut binding = KeybindingEntry::new(entry.command, keys);
                binding.when = entry.when;
                file.bindings.push(binding);
            }
            Ok(file)
        }
    }
}

#[cfg(feature = "serde")]
fn normalize_vscode_keys(keys: &str) -> String {
    keys.split_whitespace()
        .map(|chord| {
            chord
                .split('+')
                .map(|part| match part.to_ascii_lowercase().as_str() {
                    "ctrl" | "control" => "Ctrl".to_owned(),
                    "cmd" | "command" | "cmdorctrl" => "Cmd".to_owned(),
                    "alt" | "option" => "Alt".to_owned(),
                    "shift" => "Shift".to_owned(),
                    other => other.to_owned(),
                })
                .collect::<Vec<_>>()
                .join("+")
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::Command;

    #[test]
    fn files_apply_and_report_errors() {
        let mut registry = CommandRegistry::new();
        registry.register(Command::new("file.save", "Save"));
        registry.register(Command::new("file.close", "Close"));
        let file = Keybindings::new()
            .with(KeybindingEntry::new("file.save", "Ctrl+S"))
            .with(KeybindingEntry::new("file.close", "Ctrl+W"))
            .with(KeybindingEntry::new("missing.command", "Ctrl+M"))
            .with(KeybindingEntry::new("file.save", "not a chord"));
        let errors = file.apply(&mut registry);
        assert_eq!(errors.len(), 2);
        assert_eq!(
            registry.binding(&CommandId::new("file.save")).map(ToString::to_string),
            Some("Ctrl+S".to_owned())
        );
    }

    #[cfg(feature = "serde")]
    #[test]
    fn json_round_trips_and_imports_vscode() {
        let file = Keybindings::new().with(KeybindingEntry::new("file.save", "Ctrl+S"));
        let json = file.to_json().expect("serialize");
        let back = Keybindings::from_json(&json).expect("parse");
        assert_eq!(back, file);
        let vscode = r#"[{"key":"ctrl+shift+p","command":"workbench.palette","when":"editorFocus"}]"#;
        let imported = Keybindings::import_vscode(vscode).expect("vscode");
        assert_eq!(imported.bindings.len(), 1);
        assert_eq!(imported.bindings[0].keys, "Ctrl+Shift+p");
        assert_eq!(imported.bindings[0].when.as_deref(), Some("editorFocus"));
    }

    #[test]
    fn swapped_and_removed_shortcuts_survive_a_reload() {
        let registry = || {
            let mut registry = CommandRegistry::new();
            registry.register(Command::new("a", "A").shortcut("Ctrl+1"));
            registry.register(Command::new("b", "B").shortcut("Ctrl+2"));
            registry.register(Command::new("c", "C").shortcut("Ctrl+3"));
            registry
        };
        let binding =
            |registry: &CommandRegistry, id: &str| registry.binding(&CommandId::new(id)).map(ToString::to_string);
        let mut changed = registry();
        let swap = Keybindings::new()
            .with(KeybindingEntry::new("a", "Ctrl+2"))
            .with(KeybindingEntry::new("b", "Ctrl+1"));
        assert_eq!(swap.apply(&mut changed), []);
        changed.unbind(&CommandId::new("c"));

        let mut reloaded = registry();
        assert_eq!(Keybindings::from_registry(&changed).apply(&mut reloaded), []);
        assert_eq!(binding(&reloaded, "a").as_deref(), Some("Ctrl+2"));
        assert_eq!(binding(&reloaded, "b").as_deref(), Some("Ctrl+1"));
        assert_eq!(binding(&reloaded, "c"), None);
    }

    #[test]
    fn a_rejected_entry_keeps_the_old_shortcut_and_prefixes_conflict() {
        let mut registry = CommandRegistry::new();
        registry.register(Command::new("a", "A").shortcut("Ctrl+1"));
        registry.register(Command::new("k", "K").shortcut("Ctrl+K Ctrl+S"));
        let file = Keybindings::new().with(KeybindingEntry::new("a", "Ctrl+K"));
        assert_eq!(file.apply(&mut registry).len(), 1);
        let binding = registry.binding(&CommandId::new("a")).map(ToString::to_string);
        assert_eq!(binding.as_deref(), Some("Ctrl+1"));
        registry.register(Command::new("p", "P").shortcut("Ctrl+K"));
        assert_eq!(registry.conflicts().len(), 1);
    }
}
