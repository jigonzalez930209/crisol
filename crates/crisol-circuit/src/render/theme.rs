//! Render themes and per-kind stroke colours.

use serde::{Deserialize, Serialize};

use crate::domain::ElementKind;

/// Canonical stroke width for symbols and wires.
pub const SYMBOL_STROKE_WIDTH: f64 = 2.0;

/// Theme colours as CSS colour strings (`#rrggbb` or `var(--x, #rrggbb)`).
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ThemeColors {
    /// Symbols and wires.
    pub stroke: String,
    /// Canvas background.
    pub fill: String,
    /// Labels.
    pub text: String,
    /// Selection and hover.
    pub highlight: String,
    /// Invalid elements.
    pub error: String,
    /// Warnings.
    pub warning: String,
    /// Canvas grid.
    pub grid: String,
}

/// Colours, stroke width, fonts, and the symbol box.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderTheme {
    /// Colours.
    pub colors: ThemeColors,
    /// Base stroke width.
    pub stroke_width: f64,
    /// Label font size.
    pub font_size: f64,
    /// Label font family.
    pub font_family: String,
    /// Symbol view box width.
    pub element_width: f64,
    /// Symbol view box height.
    pub element_height: f64,
}

/// Light or dark.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    /// Light.
    #[default]
    Light,
    /// Dark.
    Dark,
}

impl ThemeMode {
    /// The other mode.
    pub fn toggled(self) -> Self {
        match self {
            ThemeMode::Light => ThemeMode::Dark,
            ThemeMode::Dark => ThemeMode::Light,
        }
    }
}

/// One stroke colour for every symbol, or a colour per kind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SymbolColorMode {
    /// Theme stroke only.
    Bicolor,
    /// Per-kind colours, as in the editor.
    #[default]
    Multicolor,
}

fn colors(values: [&str; 7]) -> ThemeColors {
    let [stroke, fill, text, highlight, error, warning, grid] = values.map(str::to_owned);
    ThemeColors {
        stroke,
        fill,
        text,
        highlight,
        error,
        warning,
        grid,
    }
}

fn theme(colors: ThemeColors) -> RenderTheme {
    RenderTheme {
        colors,
        stroke_width: SYMBOL_STROKE_WIDTH,
        font_size: 12.0,
        font_family: "monospace".to_owned(),
        element_width: 80.0,
        element_height: 40.0,
    }
}

impl RenderTheme {
    /// `DEFAULT_THEME`: CSS variables with light fallbacks.
    pub fn default_theme() -> Self {
        theme(colors([
            "var(--ce-text, #1a1a2e)",
            "var(--ce-surface, #ffffff)",
            "var(--ce-text, #16213e)",
            "var(--ce-accent, #4cc9f0)",
            "var(--ce-error, #e63946)",
            "var(--ce-warn, #f4a261)",
            "var(--ce-border, #e0e0e0)",
        ]))
    }

    /// The light theme.
    pub fn light() -> Self {
        theme(colors([
            "#1e293b", "#ffffff", "#0f172a", "#3b82f6", "#ef4444", "#f59e0b", "#94a3b8",
        ]))
    }

    /// The dark theme (`DARK_THEME`).
    pub fn dark() -> Self {
        theme(colors([
            "#f8fafc", "#0f172a", "#f1f5f9", "#38bdf8", "#f87171", "#fbbf24", "#1e293b",
        ]))
    }

    /// The theme for a mode (`getTheme`).
    pub fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Light => RenderTheme::light(),
            ThemeMode::Dark => RenderTheme::dark(),
        }
    }
}

impl Default for RenderTheme {
    fn default() -> Self {
        RenderTheme::default_theme()
    }
}

/// The per-kind stroke colour (`ELEMENT_STROKE_COLORS`).
pub fn element_stroke_color(mode: ThemeMode, kind: ElementKind) -> &'static str {
    use ElementKind as K;
    match (mode, kind) {
        (ThemeMode::Light, K::Resistor) => "#dc2626",
        (ThemeMode::Light, K::Capacitor) => "#2563eb",
        (ThemeMode::Light, K::Inductor) => "#059669",
        (ThemeMode::Light, K::Cpe) => "#d97706",
        (ThemeMode::Light, K::WarburgInfinite | K::WarburgShort | K::WarburgOpen) => "#7c3aed",
        (ThemeMode::Light, K::Gerischer) => "#0891b2",
        (ThemeMode::Light, K::ParallelDiffusionWarburg) => "#9333ea",
        (ThemeMode::Light, K::ColeCole) => "#ea580c",
        (ThemeMode::Light, K::HavriliakNegami) => "#db2777",
        (ThemeMode::Dark, K::Resistor) => "#f87171",
        (ThemeMode::Dark, K::Capacitor) => "#60a5fa",
        (ThemeMode::Dark, K::Inductor) => "#34d399",
        (ThemeMode::Dark, K::Cpe) => "#fbbf24",
        (ThemeMode::Dark, K::WarburgInfinite | K::WarburgShort | K::WarburgOpen) => "#a78bfa",
        (ThemeMode::Dark, K::Gerischer) => "#22d3ee",
        (ThemeMode::Dark, K::ParallelDiffusionWarburg) => "#c084fc",
        (ThemeMode::Dark, K::ColeCole) => "#fb923c",
        (ThemeMode::Dark, K::HavriliakNegami) => "#f472b6",
    }
}

/// CSS rules that set `--ce-<kind>-stroke` per `data-kind` (`buildElementStrokeCSS`).
pub fn build_element_stroke_css(mode: ThemeMode, scope: &str) -> String {
    use ElementKind as K;
    let c = |kind| element_stroke_color(mode, kind);
    let node = if scope.is_empty() {
        ".circuit-node".to_owned()
    } else {
        format!("{scope} .circuit-node")
    };
    let rules = [
        format!("{node}[data-kind=\"R\"] {{ --ce-R-stroke: {}; }}", c(K::Resistor)),
        format!("{node}[data-kind=\"C\"] {{ --ce-C-stroke: {}; }}", c(K::Capacitor)),
        format!("{node}[data-kind=\"L\"] {{ --ce-L-stroke: {}; }}", c(K::Inductor)),
        format!("{node}[data-kind=\"Q\"] {{ --ce-Q-stroke: {}; }}", c(K::Cpe)),
        format!(
            "{node}[data-kind=\"W\"], {node}[data-kind=\"Ws\"], {node}[data-kind=\"Wo\"] {{ --ce-W-stroke: {}; --ce-Ws-stroke: {}; --ce-Wo-stroke: {}; }}",
            c(K::WarburgInfinite),
            c(K::WarburgShort),
            c(K::WarburgOpen)
        ),
        format!("{node}[data-kind=\"G\"] {{ --ce-G-stroke: {}; }}", c(K::Gerischer)),
        format!(
            "{node}[data-kind=\"Pdw\"] {{ --ce-Pdw-stroke: {}; }}",
            c(K::ParallelDiffusionWarburg)
        ),
        format!("{node}[data-kind=\"CC\"] {{ --ce-CC-stroke: {}; }}", c(K::ColeCole)),
        format!(
            "{node}[data-kind=\"HN\"] {{ --ce-HN-stroke: {}; }}",
            c(K::HavriliakNegami)
        ),
    ];
    rules.join("\n    ")
}

/// Options for the embedded CSS.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ThemeCssOptions {
    /// Per-kind colours or one colour.
    pub color_mode: SymbolColorMode,
    /// Which per-kind palette.
    pub theme_mode: ThemeMode,
}

impl Default for ThemeCssOptions {
    /// Multicolor and dark, as in the reference library.
    fn default() -> Self {
        ThemeCssOptions {
            color_mode: SymbolColorMode::Multicolor,
            theme_mode: ThemeMode::Dark,
        }
    }
}

/// Editor CSS: variables, background, and per-kind strokes (`buildThemeCSS`).
pub fn build_theme_css(theme: &RenderTheme, options: ThemeCssOptions) -> String {
    let element_colors = match options.color_mode {
        SymbolColorMode::Multicolor => build_element_stroke_css(options.theme_mode, ""),
        SymbolColorMode::Bicolor => String::new(),
    };
    let c = &theme.colors;
    let n = crate::js::number_to_string;
    let text = format!(
        r#"
    .circuit-editor {{
      --ce-stroke: {stroke};
      --ce-fill: {fill};
      --ce-text: {text};
      --ce-highlight: {highlight};
      --ce-error: {error};
      --ce-warning: {warning};
      --ce-grid: {grid};
      --ce-grid-dot: {grid};
      --ce-stroke-width: {sw};
      --ce-font-size: {fs}px;
      --ce-font-family: {ff};
      --ce-element-width: {ew}px;
      --ce-element-height: {eh}px;
      background-color: {fill};
      color: {text};
      user-select: none;
    }}
    .circuit-node .node-hit {{ fill: transparent; stroke: none; }}
    .circuit-node .node-bg {{ fill: none; }}
    .circuit-node:hover .node-bg {{ stroke: var(--ce-highlight); }}
    .circuit-node.selected .node-bg {{ stroke: var(--ce-highlight); stroke-width: calc(var(--ce-stroke-width) * 1.5); }}
    .circuit-node text {{ fill: var(--ce-text); font-weight: 500; }}
    .circuit-connection path {{ stroke: var(--ce-stroke); fill: none; }}
    .circuit-junction circle {{ fill: var(--ce-stroke); }}
    {element_colors}
  "#,
        stroke = c.stroke,
        fill = c.fill,
        text = c.text,
        highlight = c.highlight,
        error = c.error,
        warning = c.warning,
        grid = c.grid,
        sw = n(theme.stroke_width),
        fs = n(theme.font_size),
        ff = theme.font_family,
        ew = n(theme.element_width),
        eh = n(theme.element_height),
    );
    crate::js::trim(&text).to_owned()
}

/// Static preview CSS: no selection chrome, transparent background (`buildPreviewThemeCSS`).
pub fn build_preview_theme_css(theme: &RenderTheme, options: ThemeCssOptions) -> String {
    let element_colors = match options.color_mode {
        SymbolColorMode::Multicolor => build_element_stroke_css(options.theme_mode, ".circuit-preview"),
        SymbolColorMode::Bicolor => String::new(),
    };
    let c = &theme.colors;
    let n = crate::js::number_to_string;
    let text = format!(
        r#"
    .circuit-preview {{
      --ce-stroke: {stroke};
      --ce-text: {text};
      --ce-stroke-width: {sw};
      --ce-font-size: {fs}px;
      --ce-font-family: {ff};
      width: 100%;
      height: auto;
      display: block;
      background: transparent;
      background-color: transparent;
      color: {text};
    }}
    .circuit-preview .circuit-node text {{ fill: var(--ce-text); font-weight: 500; }}
    .circuit-preview .circuit-connection path {{ stroke: var(--ce-stroke); fill: none; }}
    .circuit-preview .circuit-junction circle {{ fill: var(--ce-stroke); }}
    {element_colors}
  "#,
        stroke = c.stroke,
        text = c.text,
        sw = n(theme.stroke_width),
        fs = n(theme.font_size),
        ff = theme.font_family,
    );
    crate::js::trim(&text).to_owned()
}
