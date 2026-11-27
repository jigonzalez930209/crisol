//! The unsaved-changes close guard.
//!
//! The decision is pure state in [`crate::core::state::CloseGuard`]; this adapter turns
//! it into the eframe viewport commands.
//!
//! eframe reports a close request before the window closes. The guard cancels that
//! request while documents are dirty, so the application can show its own prompt.
//! After the user chooses Save or Discard, [`CloseGuard::allow_close`] lets the next
//! request through.

use egui::{Context, ViewportCommand};

/// Delays window close requests until unsaved documents are resolved.
///
/// ```no_run
/// # use crisol::app::CloseGuard;
/// # use crisol::egui;
/// let mut guard = CloseGuard::new();
/// let ctx = egui::Context::default();
/// if guard.should_prompt(&ctx, true) {
///     // Show the Save / Discard / Cancel prompt.
/// }
/// guard.allow_close(&ctx);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CloseGuard {
    state: crate::core::state::CloseGuard,
}

impl CloseGuard {
    /// A guard that prompts while documents are dirty.
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether the next close request will bypass the prompt.
    pub fn is_allowed(&self) -> bool {
        self.state.is_allowed()
    }

    /// Cancel a close request while `has_unsaved` is true. Returns `true` when the
    /// application must show its prompt.
    pub fn should_prompt(&mut self, ctx: &Context, has_unsaved: bool) -> bool {
        if !ctx.input(|input| input.viewport().close_requested()) || !self.state.should_prompt(has_unsaved) {
            return false;
        }
        ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        true
    }

    /// Let the next close request through and request the close now.
    pub fn allow_close(&mut self, ctx: &Context) {
        self.state.allow();
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }

    /// Return to prompting on the next close request.
    pub fn reset(&mut self) {
        self.state.reset();
    }
}

#[cfg(test)]
mod tests {
    use egui::{RawInput, ViewportEvent, ViewportId};

    use super::*;

    fn frame(ctx: &Context, guard: &mut CloseGuard, dirty: bool) -> (bool, Vec<ViewportCommand>) {
        let mut input = RawInput::default();
        input.viewports.entry(ViewportId::ROOT).or_default().events = vec![ViewportEvent::Close];
        let mut prompted = false;
        let mut output = ctx.run_ui(input, |ui| {
            prompted = guard.should_prompt(ui.ctx(), dirty);
        });
        output.textures_delta.clear();
        let commands = output
            .viewport_output
            .values()
            .flat_map(|output| output.commands.clone())
            .collect();
        (prompted, commands)
    }

    #[test]
    fn starts_closed_and_can_be_reset() {
        let mut guard = CloseGuard::new();
        assert!(!guard.is_allowed());
        guard.allow_close(&Context::default());
        assert!(guard.is_allowed());
        guard.reset();
        assert!(!guard.is_allowed());
    }

    #[test]
    fn cancels_dirty_requests_until_the_application_allows_them() {
        let ctx = Context::default();
        let mut guard = CloseGuard::new();
        let (prompted, commands) = frame(&ctx, &mut guard, true);
        assert!(prompted);
        assert!(commands.contains(&ViewportCommand::CancelClose));
        let (prompted, commands) = frame(&ctx, &mut guard, true);
        assert!(prompted, "still dirty, still prompting");
        assert!(commands.contains(&ViewportCommand::CancelClose));
        guard.allow_close(&ctx);
        let (prompted, _) = frame(&ctx, &mut guard, true);
        assert!(!prompted);
    }

    #[test]
    fn a_close_is_cancelled_while_dirty() {
        let ctx = Context::default();
        let mut guard = CloseGuard::new();
        let (prompted, commands) = frame(&ctx, &mut guard, true);
        assert!(prompted);
        assert!(commands.contains(&ViewportCommand::CancelClose));
        let (prompted, commands) = frame(&ctx, &mut guard, false);
        assert!(!prompted);
        assert!(commands.is_empty());
        guard.allow_close(&ctx);
        let (prompted, commands) = frame(&ctx, &mut guard, true);
        assert!(!prompted);
        assert!(commands.contains(&ViewportCommand::Close));
    }
}
