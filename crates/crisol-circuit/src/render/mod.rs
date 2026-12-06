//! SVG rendering: symbols, themes, the static and editor renderers, grid, and viewport.

pub mod editor_svg;
pub mod svg;
pub mod symbols;
pub mod theme;
pub mod viewport;

pub use editor_svg::{
    InfiniteGridOptions, InteractionOverlay, OverlayKind, RenderOptions, build_editor_svg_shell,
    build_infinite_grid_layer, extract_svg_snapshot, render_circuit_ex, visible_world,
};
pub use svg::{
    CircuitLayers, ConnectionStyle, DslPreviewOptions, SvgLength, SvgRenderOptions, build_circuit_layers,
    collect_invalid_element_ids, connection_endpoints, connection_path, export_preview_svg_with_styles,
    export_svg_with_styles, extract_svg_string, format_param_label, render_circuit, render_dsl_preview_svg,
    render_dsl_to_svg,
};
pub use symbols::{build_junction_dot, build_parallel_symbol, build_series_symbol, build_svg_element_symbol};
pub use theme::{
    RenderTheme, SYMBOL_STROKE_WIDTH, SymbolColorMode, ThemeColors, ThemeCssOptions, ThemeMode,
    build_element_stroke_css, build_preview_theme_css, build_theme_css, element_stroke_color,
};
pub use viewport::{MAX_ZOOM, MIN_ZOOM, ViewportController, wheel_zoom_factor, zoom_level_label};
