//! Theme tokens and palettes.
//!
//! Nine stable identifiers cover the GitHub, Dracula, and One Dark Pro families. Every
//! color the shell paints comes from [`Theme`]; the UI converts the tokens to
//! `egui::Color32` with a lossless byte conversion. Contrast is checked against WCAG 2.2
//! AA both here and in the UI's snapshot tests.
//!
//! ```
//! use crisol_core::theme::{Theme, ThemeId, contrast_ratio};
//!
//! let theme = Theme::for_id(ThemeId::Dracula);
//! assert!(theme.is_dark());
//! assert!(contrast_ratio(theme.text, theme.background) >= 4.5);
//! ```

mod palette;
mod studio;

use crate::color::Rgba;

pub use palette::ThemeId;
#[cfg(feature = "serde")]
pub use studio::ThemeImportError;

/// Duration of every hover, tab, and switch animation, in seconds.
/// # Example
///
/// ```
/// use crisol_core::theme::ANIMATION_TIME;
/// ```
pub const ANIMATION_TIME: f32 = 0.10;

/// The light or dark base of a theme.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
/// # Example
///
/// ```
/// use crisol_core::theme::ThemeMode;
/// ```
pub enum ThemeMode {
    /// Light surfaces.
    #[default]
    Light,
    /// Dark surfaces.
    Dark,
}

impl ThemeMode {
    /// Parse a value stored in settings.
    pub fn from_setting(value: &str) -> Self {
        if value == "dark" { Self::Dark } else { Self::Light }
    }

    /// The value stored in settings.
    pub fn as_setting(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }
}

/// The color tokens of one theme.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
/// # Example
///
/// ```
/// use crisol_core::theme::Theme;
/// ```
pub struct Theme {
    /// Window, editor, and panel background (`visuals.panel_fill`).
    pub background: Rgba,
    /// Raised chrome: menus, dialogs, the sidebar, the tab strip (`visuals.window_fill`).
    pub surface: Rgba,
    /// A second raised surface for cards.
    pub surface_raised: Rgba,
    /// Sunken surfaces: text fields, steppers, segmented controls (`extreme_bg_color`).
    pub sunken: Rgba,
    /// Primary text.
    pub text: Rgba,
    /// Secondary text: hints, descriptions, inactive tabs.
    pub text_muted: Rgba,
    /// Brand accent.
    pub accent: Rgba,
    /// Text drawn on the accent.
    pub accent_text: Rgba,
    /// Borders and separators.
    pub border: Rgba,
    /// Selection background: selected rows, active segments, primary buttons.
    pub selection: Rgba,
    /// Hover background for rows and icon buttons.
    pub hover: Rgba,
    /// Errors and destructive actions.
    pub danger: Rgba,
    /// Warnings and conflict banners.
    pub warning: Rgba,
    /// Success messages.
    pub success: Rgba,
    /// "Done" purple.
    pub done: Rgba,
    /// Hyperlinks.
    pub link: Rgba,
    /// Scrollbar handle.
    pub scrollbar: Rgba,
    /// Keyboard focus ring, hovered borders, and the active-row marker.
    pub focus: Rgba,
}

impl Default for Theme {
    fn default() -> Self {
        Self::light()
    }
}

impl Theme {
    /// GitHub Light.
    pub fn light() -> Self {
        palette::theme(ThemeId::GithubLight)
    }

    /// GitHub Dark.
    pub fn dark() -> Self {
        palette::theme(ThemeId::GithubDark)
    }

    /// The tokens for a theme identifier.
    pub fn for_id(id: ThemeId) -> Self {
        palette::theme(id)
    }

    /// Whether the surface is dark.
    pub fn is_dark(&self) -> bool {
        relative_luminance(self.background) < 0.5
    }

    /// The same tokens with a new brand color: `accent`, `focus`, `link`, `selection`,
    /// and `accent_text` are derived from it so they keep AA contrast on this base.
    ///
    /// ```
    /// use crisol_core::color::Rgba;
    /// use crisol_core::theme::{Theme, contrast_ratio};
    ///
    /// let brand = Theme::dark().with_accent(Rgba::from_rgb(0xe0, 0x6c, 0x2b));
    /// assert!(contrast_ratio(brand.link, brand.background) >= 4.5);
    /// assert!(contrast_ratio(brand.accent_text, brand.accent) >= 4.5);
    /// ```
    pub fn with_accent(mut self, accent: Rgba) -> Self {
        let towards = if self.is_dark() { Rgba::WHITE } else { Rgba::BLACK };
        self.accent = accent;
        self.focus = until_contrast(accent, self.background, towards, 3.0);
        self.link = until_contrast(accent, self.background, towards, 4.5);
        self.selection = mix(self.background, accent, if self.is_dark() { 0.35 } else { 0.28 });
        // White or black text, whichever reads better on the accent.
        self.accent_text = if contrast_ratio(Rgba::WHITE, accent) >= contrast_ratio(Rgba::BLACK, accent) {
            Rgba::WHITE
        } else {
            Rgba::BLACK
        };
        if contrast_ratio(self.accent_text, self.accent) < 4.5 {
            // A mid-tone accent: darken (or lighten) it until its text passes.
            let away = if self.accent_text == Rgba::WHITE {
                Rgba::BLACK
            } else {
                Rgba::WHITE
            };
            self.accent = until_contrast(self.accent, self.accent_text, away, 4.5);
        }
        self
    }

    /// The pairs that miss WCAG AA (4.5:1 for text, 3:1 for the focus ring), with their
    /// ratio. Empty for every built-in theme; check your own themes with it.
    pub fn accessibility_issues(&self) -> Vec<(&'static str, f32)> {
        let mut issues = Vec::new();
        for (label, foreground, background, minimum) in [
            ("text on background", self.text, self.background, 4.5),
            ("text on surface", self.text, self.surface, 4.5),
            ("muted text on background", self.text_muted, self.background, 4.5),
            ("link on background", self.link, self.background, 4.5),
            ("accent text on accent", self.accent_text, self.accent, 4.5),
            ("danger on background", self.danger, self.background, 4.5),
            ("focus on background", self.focus, self.background, 3.0),
        ] {
            let ratio = contrast_ratio(foreground, background);
            if ratio < minimum {
                issues.push((label, ratio));
            }
        }
        issues
    }

    /// Every token, by its stable field name.
    ///
    /// This is the table frozen in `tests/fixtures/theme/golden-0.1.3.json`.
    pub fn tokens(&self) -> [(&'static str, Rgba); 18] {
        [
            ("background", self.background),
            ("surface", self.surface),
            ("surface_raised", self.surface_raised),
            ("sunken", self.sunken),
            ("text", self.text),
            ("text_muted", self.text_muted),
            ("accent", self.accent),
            ("accent_text", self.accent_text),
            ("border", self.border),
            ("selection", self.selection),
            ("hover", self.hover),
            ("danger", self.danger),
            ("warning", self.warning),
            ("success", self.success),
            ("done", self.done),
            ("link", self.link),
            ("scrollbar", self.scrollbar),
            ("focus", self.focus),
        ]
    }
}

/// Resolve a theme against the system preference, keeping its family.
/// # Example
///
/// ```
/// use crisol_core::theme::effective_id;
/// ```
pub fn effective_id(id: ThemeId, follow_system: bool, system_dark: bool) -> ThemeId {
    if follow_system {
        id.follow_system(system_dark)
    } else {
        id
    }
}

/// `a` blended towards `b` by `t` (0 = `a`, 1 = `b`), in sRGB.
/// # Example
///
/// ```
/// use crisol_core::theme::mix;
/// ```
pub fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    a.mix(b, t)
}

/// `color` moved step by step towards `towards` until it reaches `minimum` contrast
/// against `background` (or becomes `towards`).
pub(crate) fn until_contrast(color: Rgba, background: Rgba, towards: Rgba, minimum: f32) -> Rgba {
    let mut candidate = color;
    for step in 0..=20 {
        candidate = mix(color, towards, step as f32 / 20.0);
        if contrast_ratio(candidate, background) >= minimum {
            break;
        }
    }
    candidate
}

/// Relative luminance of an sRGB color (WCAG 2.2).
/// # Example
///
/// ```
/// use crisol_core::theme::relative_luminance;
/// ```
pub fn relative_luminance(color: Rgba) -> f32 {
    color.relative_luminance()
}

/// White or `dark`, whichever reads better on `fill` (for text on colored buttons).
/// # Example
///
/// ```
/// use crisol_core::theme::readable_on;
/// ```
pub fn readable_on(fill: Rgba, dark: Rgba) -> Rgba {
    if contrast_ratio(Rgba::WHITE, fill) >= contrast_ratio(dark, fill) {
        Rgba::WHITE
    } else {
        dark
    }
}

/// Contrast ratio between two opaque colors, from 1.0 to 21.0.
/// # Example
///
/// ```
/// use crisol_core::theme::contrast_ratio;
/// ```
pub fn contrast_ratio(a: Rgba, b: Rgba) -> f32 {
    let (first, second) = (relative_luminance(a), relative_luminance(b));
    let (light, dark) = if first > second {
        (first, second)
    } else {
        (second, first)
    };
    (light + 0.05) / (dark + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_theme_has_consistent_darkness() {
        for id in ThemeId::ALL {
            assert_eq!(Theme::for_id(id).is_dark(), id.mode() == ThemeMode::Dark, "{id:?}");
        }
    }

    #[test]
    fn contrast_meets_aa_for_primary_pairs() {
        for id in ThemeId::ALL {
            let theme = Theme::for_id(id);
            for (foreground, background, label) in [
                (theme.text, theme.background, "text/background"),
                (theme.text, theme.surface, "text/surface"),
                (theme.text_muted, theme.background, "muted/background"),
                (theme.link, theme.background, "link/background"),
                (theme.accent_text, theme.accent, "accent text/accent"),
                (theme.danger, theme.background, "danger/background"),
            ] {
                let ratio = contrast_ratio(foreground, background);
                assert!(ratio >= 4.5, "{id:?} {label}: {ratio:.2}");
            }
            assert!(contrast_ratio(theme.focus, theme.background) >= 3.0, "{id:?} focus");
        }
    }

    #[test]
    fn destructive_text_meets_aa_in_every_theme() {
        for id in ThemeId::ALL {
            let theme = Theme::for_id(id);
            let text = readable_on(theme.danger, theme.background);
            let ratio = contrast_ratio(text, theme.danger);
            assert!(ratio >= 3.0, "{id:?} destructive: {ratio:.2}");
        }
    }

    #[test]
    fn the_high_contrast_theme_meets_aaa_text() {
        let theme = Theme::dark().high_contrast();
        assert!(contrast_ratio(theme.text, theme.background) >= 7.0);
        assert!(contrast_ratio(theme.text_muted, theme.background) >= 7.0);
        assert!(theme.is_dark());
    }

    #[test]
    fn built_in_themes_have_no_accessibility_issues() {
        for id in ThemeId::ALL {
            assert_eq!(Theme::for_id(id).accessibility_issues(), Vec::new(), "{id:?}");
        }
    }

    #[test]
    fn accents_keep_aa_contrast_on_every_base() {
        let accents = [
            Rgba::from_rgb(0xff, 0xd7, 0x00),
            Rgba::from_rgb(0x00, 0x7a, 0xcc),
            Rgba::from_rgb(0xe0, 0x6c, 0x2b),
            Rgba::from_rgb(0x8a, 0x2b, 0xe2),
            Rgba::from_rgb(0x20, 0xc0, 0x60),
        ];
        for id in ThemeId::ALL {
            for accent in accents {
                let theme = Theme::for_id(id).with_accent(accent);
                assert_eq!(theme.accessibility_issues(), Vec::new(), "{id:?} {accent:?}");
            }
        }
    }

    #[cfg(feature = "serde")]
    #[test]
    fn vscode_themes_import_and_export() {
        let text = r##"{
            "colors": {
                "editor.background": "#1e1e1e",
                "foreground": "#d4d4d4",
                "focusBorder": "#007acc",
                "list.activeSelectionBackground": "#264f78",
                "descriptionForeground": "#9d9d9d"
            }
        }"##;
        let theme = Theme::from_vscode_json(text).expect("import");
        assert_eq!(theme.background, Rgba::from_rgb(0x1e, 0x1e, 0x1e));
        assert_eq!(theme.text, Rgba::from_rgb(0xd4, 0xd4, 0xd4));
        assert!(theme.accessibility_issues().is_empty());
        let css = theme.to_css_variables();
        assert!(css.contains("--wb-background: #1e1e1e;"));
        assert_eq!(theme.to_json()["background"], "#1e1e1e");
        assert!(Theme::from_vscode_json("{\"colors\":{}}").is_err());
    }

    #[test]
    fn high_contrast_keeps_aa() {
        for theme in [Theme::dark().high_contrast(), Theme::light().high_contrast()] {
            assert!(theme.accessibility_issues().is_empty());
            assert_eq!(
                theme.background,
                if theme.is_dark() { Rgba::BLACK } else { Rgba::WHITE }
            );
        }
    }

    #[test]
    fn black_and_white_are_twenty_one_to_one() {
        assert!((contrast_ratio(Rgba::BLACK, Rgba::WHITE) - 21.0).abs() < 0.01);
    }

    #[test]
    fn modes_round_trip() {
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            assert_eq!(ThemeMode::from_setting(mode.as_setting()), mode);
        }
    }

    #[test]
    fn tokens_cover_every_field() {
        let theme = Theme::light();
        assert_eq!(theme.tokens().len(), 18);
        assert_eq!(theme.tokens()[0], ("background", theme.background));
        assert_eq!(theme.tokens()[17], ("focus", theme.focus));
    }
}
