//! Copy, cut, and paste.

use crisol_chem_core::AtomId;
use egui::{Event, Rect, Ui};

use super::Chem2dEditor;
use crate::fragment::Fragment;
use crate::history::Command;

impl Chem2dEditor {
    /// Handle one clipboard event. Returns whether the document changed.
    pub(super) fn clipboard_event(
        &mut self,
        ui: &Ui,
        event: &Event,
        hovered_atom: Option<AtomId>,
        world: Option<[f64; 2]>,
        viewport: Rect,
    ) -> bool {
        match event {
            Event::Copy => {
                self.copy_selection(ui);
                false
            }
            Event::Cut => self.copy_selection(ui) && self.delete_selection().is_ok(),
            Event::Paste(text) => self.paste_text(text, hovered_atom, world, viewport),
            _ => false,
        }
    }

    /// Put the selection on the clipboard as SMILES. Returns whether there was one.
    fn copy_selection(&mut self, ui: &Ui) -> bool {
        let Some(fragment) = Fragment::of_selection(&self.document.molecule, &self.selection) else {
            return false;
        };
        let smiles = fragment.smiles();
        ui.ctx().copy_text(smiles.clone());
        self.clipboard = Some((smiles, fragment));
        true
    }

    fn paste_text(
        &mut self,
        text: &str,
        hovered_atom: Option<AtomId>,
        world: Option<[f64; 2]>,
        viewport: Rect,
    ) -> bool {
        let text = text.trim();
        let center = world.unwrap_or_else(|| self.camera.screen_to_world(viewport.center(), viewport));
        // What was copied here comes back as drawn, not laid out again from its SMILES.
        if let Some((copied, fragment)) = &self.clipboard
            && copied == text
        {
            let fragment = fragment.clone();
            return self.execute(&Command::PasteFragment { fragment, center }).is_ok();
        }
        if text.is_empty() || crate::smiles::parse_smiles(text).is_err() {
            return false;
        }
        // Hovering an atom means "attach this fragment here"; with no hovered atom the
        // fragment is inserted at the pointer. A single selected atom is the fallback.
        let anchor = hovered_atom.or_else(|| {
            let mut atoms = self.selection.atoms().iter();
            match (atoms.next(), atoms.next()) {
                (Some(atom), None) => Some(*atom),
                _ => None,
            }
        });
        if let Some(anchor) = anchor {
            return self.attach_smiles(text, anchor).is_ok();
        }
        self.execute(&Command::InsertSmiles {
            text: text.to_owned(),
            center,
        })
        .is_ok()
    }
}
