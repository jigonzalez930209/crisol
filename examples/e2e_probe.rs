//! A window the end-to-end tests drive with real key presses. It prints one line per
//! command, palette choice, and rebinding.
//!
//! ```bash
//! cargo run --example e2e_probe
//! ```

use std::io::Write as _;

use crisol::commands::{
    Command, CommandId, CommandPaletteLabels, CommandRegistry, KeybindingChange, KeybindingsEditorState,
    KeybindingsLabels, WhenContext, shortcut, show_command_palette, show_keybindings_editor,
};
use crisol::egui::{self, Key, Modifiers};
use crisol::{PaletteState, ThemeId, eframe, theme};

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    eframe::run_native(
        "e2e probe",
        crisol::native_options("e2e probe"),
        Box::new(|cc| {
            theme::apply_id(&cc.egui_ctx, ThemeId::GithubDark);
            // `--clipboard` starts with text to paste; without it there is none.
            if std::env::args().any(|argument| argument == "--clipboard") {
                cc.egui_ctx.copy_text("probe".to_owned());
            }
            Ok(Box::new(Probe::new()))
        }),
    )
}

#[cfg(target_arch = "wasm32")]
fn main() {}

struct Probe {
    registry: CommandRegistry,
    palette: PaletteState,
    editor: KeybindingsEditorState,
    text: String,
}

fn say(line: &str) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{line}");
    let _ = out.flush();
}

impl Probe {
    fn new() -> Self {
        let mut registry = CommandRegistry::new();
        for (id, keys) in [
            ("edit.copy", "Ctrl+C"),
            ("edit.cut", "Ctrl+X"),
            ("edit.paste", "Ctrl+V"),
            ("settings.sequence", "Ctrl+K Ctrl+S"),
            ("view.palette", "Ctrl+P"),
        ] {
            registry.register(Command::new(id, id).shortcut(keys));
        }
        Self {
            registry,
            palette: PaletteState::default(),
            editor: KeybindingsEditorState::default(),
            text: String::new(),
        }
    }
}

impl eframe::App for Probe {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let context = WhenContext::new();
        if !self.editor.open
            && !self.palette.open
            && let Some(command) = shortcut(&mut self.registry, &ctx, &context)
        {
            say(&format!("cmd {}", command.as_str()));
            if command.as_str() == "view.palette" {
                self.palette.open();
            }
        }
        // F4 starts recording a new chord for copy, as the editor's Rebind button does.
        if ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::F4)) {
            self.editor.open();
            self.editor.recording = Some(CommandId::new("edit.copy"));
        }
        let field = ui.add(egui::TextEdit::singleline(&mut self.text).hint_text("F3 to type here"));
        if ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::F3)) {
            field.request_focus();
            say("focused");
        }
        for change in show_keybindings_editor(&ctx, &mut self.editor, &mut self.registry, KeybindingsLabels::default())
        {
            if let KeybindingChange::Bound { command, .. } = change {
                let keys = self.registry.binding(&command).map(ToString::to_string);
                say(&format!("bound {} {}", command.as_str(), keys.unwrap_or_default()));
                self.editor = KeybindingsEditorState::default();
            }
        }
        if let Some(command) = show_command_palette(
            &ctx,
            &mut self.palette,
            CommandPaletteLabels::default(),
            &mut self.registry,
            &context,
        ) {
            say(&format!("palette {}", command.as_str()));
        }
    }
}
