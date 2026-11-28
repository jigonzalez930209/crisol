//! Theme state shared by applications.
//!
//! The selection and preferences are pure state in [`crate::core::state::ThemeState`].
//! This adapter applies the resulting tokens to egui and converts `Color32` at the
//! boundary, so an application can call [`ThemeState::sync_system`] every frame without
//! rebuilding all styles.

use egui::{Color32, Context};

use crate::core::color::Rgba;
use crate::foundation::theme::{self, Theme, ThemeId};

fn color32(color: Rgba) -> Color32 {
    let [r, g, b, a] = color.to_array();
    Color32::from_rgba_premultiplied(r, g, b, a)
}

fn rgba(color: Color32) -> Rgba {
    Rgba::from_array(color.to_array())
}

/// Requested and effective theme, follow-system, and reduced-motion preferences.
///
/// ```
/// # use crisol::{ThemeId, app::ThemeState};
/// # use crisol::egui;
/// let ctx = egui::Context::default();
/// let mut theme = ThemeState::new(&ctx, ThemeId::GithubDark, false);
/// assert_eq!(theme.effective(), ThemeId::GithubDark);
/// assert!(theme.is_dark());
/// ```
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ThemeState {
    state: crate::core::state::ThemeState,
}

impl ThemeState {
    /// Apply `requested` (following the desktop preference when asked) and keep the state.
    pub fn new(ctx: &Context, requested: ThemeId, follow_system: bool) -> Self {
        Self::with_reduced_motion(ctx, requested, follow_system, false)
    }

    /// Like [`Self::new`], with the reduced-motion preference applied too.
    pub fn with_reduced_motion(ctx: &Context, requested: ThemeId, follow_system: bool, reduced_motion: bool) -> Self {
        let mut state = Self {
            state: crate::core::state::ThemeState::with_reduced_motion(requested, follow_system, reduced_motion),
        };
        state.apply(ctx);
        state
    }

    /// Restore a theme from stored settings. Unknown values fall back to GitHub Light.
    pub fn from_settings(ctx: &Context, requested: &str, follow_system: bool, reduced_motion: bool) -> Self {
        let mut state = Self {
            state: crate::core::state::ThemeState::from_settings(requested, follow_system, reduced_motion),
        };
        state.apply(ctx);
        state
    }

    /// The stored theme preference.
    pub fn requested(&self) -> ThemeId {
        self.state.requested()
    }

    /// The theme currently installed in egui.
    pub fn effective(&self) -> ThemeId {
        self.state.effective()
    }

    /// Whether the light/dark base follows the desktop preference.
    pub fn follow_system(&self) -> bool {
        self.state.follow_system()
    }

    /// Whether animations are disabled.
    pub fn reduced_motion(&self) -> bool {
        self.state.reduced_motion()
    }

    /// The tokens currently installed.
    pub fn tokens(&self) -> Theme {
        Theme::from_core(self.state.tokens())
    }

    /// The brand accent applied on top of the built-in themes.
    pub fn accent(&self) -> Option<Color32> {
        self.state.accent().map(color32)
    }

    /// Replace the accent and re-apply; contrast stays AA.
    ///
    /// ```
    /// # use crisol::{ThemeId, Theme, app::ThemeState};
    /// # use crisol::egui::{self, Color32};
    /// let ctx = egui::Context::default();
    /// let mut theme = ThemeState::new(&ctx, ThemeId::GithubDark, false);
    /// theme.set_accent(&ctx, Some(Color32::from_rgb(0xe0, 0x6c, 0x2b)));
    /// assert_ne!(theme.tokens().accent, Theme::dark().accent);
    /// theme.set_requested(&ctx, ThemeId::GithubLight);
    /// assert!(theme.is_light(), "the accent is re-derived on the new base");
    /// ```
    pub fn set_accent(&mut self, ctx: &Context, accent: Option<Color32>) {
        if self.state.set_accent(accent.map(rgba)) {
            self.apply(ctx);
        }
    }

    /// The custom theme, if one replaces the built-in themes.
    pub fn custom(&self) -> Option<Theme> {
        self.state.custom().map(Theme::from_core)
    }

    /// Install your own tokens, or go back to the requested built-in theme with `None`.
    pub fn set_custom(&mut self, ctx: &Context, custom: Option<Theme>) {
        if self.state.set_custom(custom.map(Theme::to_core)) {
            self.apply(ctx);
        }
    }

    /// Whether the effective theme has a light base.
    pub fn is_light(&self) -> bool {
        self.state.is_light()
    }

    /// Whether the effective theme has a dark base.
    pub fn is_dark(&self) -> bool {
        self.state.is_dark()
    }

    /// The window clear color for `eframe::App::clear_color`.
    pub fn clear_color(&self) -> [f32; 4] {
        self.tokens().background.to_normalized_gamma_f32()
    }

    /// Re-resolve and apply the requested theme. Returns the effective theme.
    pub fn apply(&mut self, ctx: &Context) -> ThemeId {
        let (effective, _) = self.state.resolve(theme::system_is_dark(ctx));
        theme::apply_tokens(ctx, &self.tokens());
        theme::set_reduced_motion(ctx, self.state.reduced_motion());
        effective
    }

    /// Change the requested theme and apply it.
    pub fn set_requested(&mut self, ctx: &Context, requested: ThemeId) {
        if self.state.set_requested(requested) {
            self.apply(ctx);
        }
    }

    /// Turn follow-system on or off and re-apply the theme.
    pub fn set_follow_system(&mut self, ctx: &Context, follow_system: bool) {
        if self.state.set_follow_system(follow_system) {
            self.apply(ctx);
        }
    }

    /// Turn reduced motion on or off. Re-applies egui's animation time only on change.
    pub fn set_reduced_motion(&mut self, ctx: &Context, reduced_motion: bool) {
        if self.state.set_reduced_motion(reduced_motion) {
            theme::set_reduced_motion(ctx, reduced_motion);
        }
    }

    /// Re-apply the theme when the desktop light/dark preference changed.
    ///
    /// Call this from `eframe::App::logic`. Returns `true` when a new effective theme
    /// was installed.
    pub fn sync_system(&mut self, ctx: &Context) -> bool {
        if !self.state.sync_system(theme::system_is_dark(ctx)) {
            return false;
        }
        theme::apply_tokens(ctx, &self.tokens());
        theme::set_reduced_motion(ctx, self.state.reduced_motion());
        true
    }

    /// The stored theme identifier.
    pub fn theme_setting(&self) -> &'static str {
        self.state.theme_setting()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip() {
        let ctx = Context::default();
        let state = ThemeState::from_settings(&ctx, "dracula-soft", false, true);
        assert_eq!(state.requested(), ThemeId::DraculaSoft);
        assert_eq!(state.theme_setting(), "dracula-soft");
        assert!(!state.follow_system());
        assert!(state.reduced_motion());
        assert!(state.is_dark());
        assert_eq!(state.clear_color().len(), 4);
    }

    #[test]
    fn changing_the_theme_updates_the_effective_tokens() {
        let ctx = Context::default();
        let mut state = ThemeState::new(&ctx, ThemeId::GithubLight, false);
        state.set_requested(&ctx, ThemeId::OneDarkPro);
        assert_eq!(state.effective(), ThemeId::OneDarkPro);
        assert!(state.is_dark());
        assert_eq!(theme::current(&ctx).background, state.tokens().background);
    }

    #[test]
    fn accent_and_custom_tokens_apply_to_egui() {
        let ctx = Context::default();
        let mut state = ThemeState::new(&ctx, ThemeId::GithubDark, false);
        state.set_accent(&ctx, Some(Color32::from_rgb(0xe0, 0x6c, 0x2b)));
        assert_eq!(theme::current(&ctx).accent, state.tokens().accent);
        state.set_custom(&ctx, Some(Theme::light()));
        assert!(state.is_light());
        assert_eq!(theme::current(&ctx).background, state.tokens().background);
        state.set_custom(&ctx, None);
    }

    #[test]
    fn follow_system_only_applies_on_change() {
        let ctx = Context::default();
        let mut state = ThemeState::new(&ctx, ThemeId::GithubDark, true);
        let first = state.sync_system(&ctx);
        let second = state.sync_system(&ctx);
        assert!(!first || !second);
        state.set_follow_system(&ctx, false);
        assert!(!state.sync_system(&ctx));
    }
}

#[cfg(test)]
mod compatibility_tests {
    use super::*;

    #[test]
    fn the_accent_follows_theme_changes_and_the_desktop() {
        let ctx = Context::default();
        let mut state = ThemeState::new(&ctx, ThemeId::GithubDark, false);
        state.set_accent(&ctx, Some(Color32::from_rgb(0xe0, 0x6c, 0x2b)));
        let dark = state.tokens().accent;
        state.set_requested(&ctx, ThemeId::GithubLight);
        assert!(state.is_light());
        assert_eq!(state.tokens().accent, dark);
        state.set_accent(&ctx, None);
        assert_eq!(state.tokens().accent, Theme::light().accent);
    }

    #[test]
    fn a_custom_theme_replaces_and_restores_the_built_in_one() {
        let ctx = Context::default();
        let mut state = ThemeState::new(&ctx, ThemeId::GithubDark, false);
        let custom = Theme::light().with_accent(Color32::from_rgb(0x20, 0xc0, 0x60));
        state.set_custom(&ctx, Some(custom));
        assert!(state.is_light());
        assert_eq!(state.tokens(), custom);
        state.set_custom(&ctx, None);
        assert!(state.is_dark());
        assert_eq!(state.tokens(), Theme::dark());
    }

    #[test]
    fn reduced_motion_is_applied_once_and_survives_theme_changes() {
        let ctx = Context::default();
        let mut state = ThemeState::new(&ctx, ThemeId::GithubDark, false);
        state.set_reduced_motion(&ctx, true);
        assert!(!theme::motion_enabled(&ctx));
        state.set_requested(&ctx, ThemeId::GithubLight);
        assert!(!theme::motion_enabled(&ctx));
        state.set_reduced_motion(&ctx, false);
        assert!(theme::motion_enabled(&ctx));
    }

    #[test]
    fn syncs_the_desktop_preference_only_when_it_changes() {
        let ctx = Context::default();
        let mut state = ThemeState::new(&ctx, ThemeId::GithubDark, true);
        let first = state.sync_system(&ctx);
        let second = state.sync_system(&ctx);
        assert!(!first || !second);
    }
}
