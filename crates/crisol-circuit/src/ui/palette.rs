//! UI colour palette and CSS colour parsing for the egui circuit editor.

use egui::{Color32, Stroke};

use crate::domain::ElementKind;
use crate::render::{SymbolColorMode, ThemeMode, element_stroke_color};

/// Resolved colours for the egui circuit canvas and surrounding chrome.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UiPalette {
    /// Outer editor background.
    pub bg: Color32,
    /// Canvas / panel surface.
    pub surface: Color32,
    /// Secondary / soft surface.
    pub surface_2: Color32,
    /// Hairline border.
    pub border: Color32,
    /// Primary text.
    pub text: Color32,
    /// Muted / secondary text.
    pub text_muted: Color32,
    /// Primary accent (selection, focus).
    pub accent: Color32,
    /// Subtle accent fill.
    pub accent_subtle: Color32,
    /// Hover background.
    pub hover: Color32,
    /// Error / invalid stroke.
    pub error: Color32,
    /// Error tint fill.
    pub error_bg: Color32,
    /// Warning stroke.
    pub warn: Color32,
    /// Warning tint fill.
    pub warn_bg: Color32,
    /// Success / valid indicator.
    pub ok: Color32,
    /// Canvas grid stroke.
    pub grid: Color32,
    /// Default symbol and wire stroke.
    pub stroke: Color32,
}

impl UiPalette {
    /// Palette for the requested [`ThemeMode`], matching `velo-circuit` `theme.plugin.ts`.
    pub fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Light => Self::light(),
            ThemeMode::Dark => Self::dark(),
        }
    }

    /// Light theme palette.
    pub const fn light() -> Self {
        Self {
            bg: Color32::from_rgb(0xf0, 0xf2, 0xf5),
            surface: Color32::from_rgb(0xff, 0xff, 0xff),
            surface_2: Color32::from_rgb(0xf8, 0xf9, 0xfb),
            border: Color32::from_rgb(0xe2, 0xe8, 0xf0),
            text: Color32::from_rgb(0x1e, 0x29, 0x3b),
            text_muted: Color32::from_rgb(0x64, 0x74, 0x8b),
            accent: Color32::from_rgb(0x4c, 0xc9, 0xf0),
            accent_subtle: Color32::from_rgba_premultiplied(15, 40, 48, 51),
            hover: Color32::from_rgb(0xe8, 0xf4, 0xfd),
            error: Color32::from_rgb(0xef, 0x44, 0x44),
            error_bg: Color32::from_rgb(0xfe, 0xf2, 0xf2),
            warn: Color32::from_rgb(0xf5, 0x9e, 0x0b),
            warn_bg: Color32::from_rgb(0xff, 0xfb, 0xeb),
            ok: Color32::from_rgb(0x22, 0xc5, 0x5e),
            grid: Color32::from_rgb(0x94, 0xa3, 0xb8),
            stroke: Color32::from_rgb(0x1e, 0x29, 0x3b),
        }
    }

    /// Dark theme palette.
    pub const fn dark() -> Self {
        Self {
            bg: Color32::from_rgb(0x0f, 0x17, 0x2a),
            surface: Color32::from_rgb(0x1e, 0x29, 0x3b),
            surface_2: Color32::from_rgb(0x1e, 0x29, 0x3b),
            border: Color32::from_rgb(0x33, 0x41, 0x55),
            text: Color32::from_rgb(0xe2, 0xe8, 0xf0),
            text_muted: Color32::from_rgb(0x94, 0xa3, 0xb8),
            accent: Color32::from_rgb(0x38, 0xbd, 0xf8),
            accent_subtle: Color32::from_rgba_premultiplied(14, 47, 62, 64),
            hover: Color32::from_rgba_premultiplied(6, 19, 25, 26),
            error: Color32::from_rgb(0xf8, 0x71, 0x71),
            error_bg: Color32::from_rgba_premultiplied(25, 11, 11, 26),
            warn: Color32::from_rgb(0xfb, 0xbf, 0x24),
            warn_bg: Color32::from_rgba_premultiplied(25, 19, 4, 26),
            ok: Color32::from_rgb(0x4a, 0xde, 0x80),
            grid: Color32::from_rgb(0x33, 0x41, 0x55),
            stroke: Color32::from_rgb(0xe2, 0xe8, 0xf0),
        }
    }

    /// Gives the standard widgets of `ui` the colours of this palette.
    ///
    /// The editor has its own light and dark theme, which need not be that of the
    /// application: with the style of the application, labels could be light on white.
    pub(super) fn apply(&self, ui: &mut egui::Ui, mode: ThemeMode) {
        let mut visuals = match mode {
            ThemeMode::Light => egui::Visuals::light(),
            ThemeMode::Dark => egui::Visuals::dark(),
        };
        visuals.panel_fill = self.surface;
        visuals.window_fill = self.surface;
        visuals.window_stroke = Stroke::new(1.0, self.border);
        visuals.extreme_bg_color = self.bg;
        visuals.text_edit_bg_color = Some(self.bg);
        visuals.selection.bg_fill = self.accent.gamma_multiply(0.35);
        visuals.selection.stroke = Stroke::new(1.0, self.text);
        let widgets = &mut visuals.widgets;
        for (widget, fill, border) in [
            (&mut widgets.noninteractive, self.surface, self.border),
            (&mut widgets.inactive, self.surface_2, self.border),
            (&mut widgets.hovered, self.hover, self.accent),
            (&mut widgets.active, self.accent_subtle, self.accent),
            (&mut widgets.open, self.accent_subtle, self.accent),
        ] {
            widget.bg_fill = fill;
            widget.weak_bg_fill = fill;
            widget.bg_stroke = Stroke::new(1.0, border);
            widget.fg_stroke = Stroke::new(1.0, self.text);
        }
        *ui.visuals_mut() = visuals;
    }

    /// Stroke colour for an element kind under the given mode and colour mode.
    pub fn symbol_color(&self, kind: ElementKind, mode: ThemeMode, color_mode: SymbolColorMode) -> Color32 {
        match color_mode {
            SymbolColorMode::Bicolor => self.stroke,
            SymbolColorMode::Multicolor => parse_css_color(element_stroke_color(mode, kind)).unwrap_or(self.stroke),
        }
    }

    /// Subtle tinted background for element buttons matching `velo-circuit` `--ce-<kind>-bg`.
    pub fn element_tint_bg(&self, kind: ElementKind, mode: ThemeMode) -> Color32 {
        let base = self.symbol_color(kind, mode, SymbolColorMode::Multicolor);
        let alpha = match mode {
            ThemeMode::Light => 32,
            ThemeMode::Dark => 42,
        };
        Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), alpha)
    }
}

/// Parse a CSS hex or `var(--name, #fallback)` colour string into [`Color32`].
pub fn parse_css_color(raw: &str) -> Option<Color32> {
    let trimmed = raw.trim();
    if let Some(inner) = trimmed.strip_prefix("var(").and_then(|s| s.strip_suffix(')'))
        && let Some((_, fallback)) = inner.split_once(',')
    {
        return parse_css_color(fallback);
    }
    let hex = trimmed.strip_prefix('#')?;
    match hex.len() {
        3 => {
            let mut bytes = hex.bytes();
            let r = hex_nibble(bytes.next()?)?;
            let g = hex_nibble(bytes.next()?)?;
            let b = hex_nibble(bytes.next()?)?;
            Some(Color32::from_rgb(r * 17, g * 17, b * 17))
        }
        6 => {
            let r = u8::from_str_radix(hex.get(0..2)?, 16).ok()?;
            let g = u8::from_str_radix(hex.get(2..4)?, 16).ok()?;
            let b = u8::from_str_radix(hex.get(4..6)?, 16).ok()?;
            Some(Color32::from_rgb(r, g, b))
        }
        8 => {
            let r = u8::from_str_radix(hex.get(0..2)?, 16).ok()?;
            let g = u8::from_str_radix(hex.get(2..4)?, 16).ok()?;
            let b = u8::from_str_radix(hex.get(4..6)?, 16).ok()?;
            let a = u8::from_str_radix(hex.get(6..8)?, 16).ok()?;
            Some(Color32::from_rgba_unmultiplied(r, g, b, a))
        }
        _ => None,
    }
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}
