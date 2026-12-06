//! Element symbols as SVG, in an 80×40 box with terminals at (0,20) and (80,20).
//!
//! These follow the outline symbol design system: outline-only glyphs, a 2 px base
//! stroke, and per-kind stroke colours through `--ce-<kind>-stroke`.

use super::theme::RenderTheme;
use crate::domain::ElementKind;
use crate::js::number_to_string as n;

/// Polyline of the resistor zig-zag.
pub const RESISTOR_POINTS: &str = "0,20 12,20 17,8 23,32 29,8 35,32 41,8 47,32 53,8 59,32 68,20 80,20";
/// Inductor coils.
pub const INDUCTOR_PATH: &str =
    "M0,20 L12,20 A6,6 0 0 1 28,20 A6,6 0 0 1 40,20 A6,6 0 0 1 52,20 A6,6 0 0 1 68,20 L80,20";
/// W: bar and diagonal, no end cap.
pub const W_PATH: &str = "M0,20 L20,20 L20,32 L54,10 L54,20 L80,20";
/// Ws: the W spine plus a closing vertical at the diffusion front.
pub const WS_PATH: &str = "M0,20 L20,20 L20,32 L54,10 L54,32 L54,20 L80,20";
/// Wo: the W spine plus open-end horizontal bars.
pub const WO_PATH: &str = "M0,20 L20,20 L20,32 L54,10 L62,10 M46,32 L62,32 M54,20 L80,20";
/// G: diffusion diagonal with a reaction hook.
pub const G_PATH: &str = "M0,20 L20,20 L20,32 L48,12 L58,12 L58,20 L80,20";
/// Pdw: symmetric Y-fork meeting at the right hub.
pub const PDW_PATH: &str =
    "M0,20 L20,20 L20,12 L28,12 L54,8 L68,12 L68,20 L80,20 M20,20 L20,28 L28,28 L54,32 L68,28 L68,20";
/// CC: one dispersion arc above the rail.
pub const CC_PATH: &str = "M0,20 L20,20 A20,14 0 0 1 60,20 L80,20";
/// HN outer arc (the CC arc).
pub const HN_OUTER: &str = "M0,20 L20,20 A20,14 0 0 1 60,20 L80,20";
/// HN inner arc.
pub const HN_INNER: &str = "M26,23 A14,8 0 0 1 54,23";

/// The symbol of a kind (`buildSvgElementSymbol`).
pub fn build_svg_element_symbol(kind: ElementKind, theme: &RenderTheme) -> String {
    let sw = theme.stroke_width;
    let plate = sw * 1.25;
    let anno = n(theme.font_size * 0.65);
    let ff = &theme.font_family;
    let kind_stroke = format!("var(--ce-{}-stroke, {})", kind.code(), theme.colors.stroke);
    let round = format!("stroke=\"{kind_stroke}\" fill=\"none\" stroke-linecap=\"round\" stroke-linejoin=\"round\"");
    let s = format!("{round} stroke-width=\"{}\"", n(sw));
    let sp = format!("{round} stroke-width=\"{}\"", n(plate));
    let text = |x: &str, y: &str, extra: &str, body: &str| {
        format!(
            "<text x=\"{x}\" y=\"{y}\" text-anchor=\"middle\" font-size=\"{anno}\" font-family=\"{ff}\" fill=\"{kind_stroke}\"{extra}>{body}</text>"
        )
    };
    let path = |d: &str| format!("<path d=\"{d}\" {s} />");
    match kind {
        ElementKind::Resistor => format!("<g><polyline points=\"{RESISTOR_POINTS}\" {s} /></g>"),
        ElementKind::Capacitor => format!(
            "<g>\n        <line x1=\"0\" y1=\"20\" x2=\"36\" y2=\"20\" {s} />\n        <line x1=\"36\" y1=\"6\" x2=\"36\" y2=\"34\" {sp} />\n        <line x1=\"44\" y1=\"6\" x2=\"44\" y2=\"34\" {sp} />\n        <line x1=\"44\" y1=\"20\" x2=\"80\" y2=\"20\" {s} />\n      </g>"
        ),
        ElementKind::Inductor => format!("<g>{}</g>", path(INDUCTOR_PATH)),
        ElementKind::Cpe => format!(
            "<g>\n        <line x1=\"0\" y1=\"20\" x2=\"36\" y2=\"20\" {s} />\n        <line x1=\"36\" y1=\"6\" x2=\"36\" y2=\"34\" {sp} />\n        <line x1=\"44\" y1=\"10\" x2=\"40\" y2=\"30\" {sp} />\n        <line x1=\"44\" y1=\"20\" x2=\"80\" y2=\"20\" {s} />\n        {}\n      </g>",
            text("40", "4", " font-style=\"italic\"", "n")
        ),
        ElementKind::WarburgInfinite => format!("<g>{}</g>", path(W_PATH)),
        ElementKind::WarburgShort => format!(
            "<g>\n        {}\n        {}\n      </g>",
            path(WS_PATH),
            text("39", "38", "", "s")
        ),
        ElementKind::WarburgOpen => format!(
            "<g>\n        {}\n        {}\n      </g>",
            path(WO_PATH),
            text("39", "38", "", "o")
        ),
        ElementKind::Gerischer => format!("<g>{}</g>", path(G_PATH)),
        ElementKind::ParallelDiffusionWarburg => format!("<g>{}</g>", path(PDW_PATH)),
        ElementKind::ColeCole => format!(
            "<g>\n        {}\n        {}\n      </g>",
            path(CC_PATH),
            text("40", "36", "", "α")
        ),
        ElementKind::HavriliakNegami => format!(
            "<g>\n        {}\n        {}\n        {}\n      </g>",
            path(HN_OUTER),
            path(HN_INNER),
            text("40", "36", "", "α,β")
        ),
    }
}

/// A filled junction dot (`buildJunctionDot`).
pub fn build_junction_dot(x: f64, y: f64, theme: &RenderTheme) -> String {
    format!(
        "<circle cx=\"{}\" cy=\"{}\" r=\"3\" fill=\"{}\" />",
        n(x),
        n(y),
        theme.colors.stroke
    )
}

/// The generic parallel glyph (`buildParallelSymbol`).
pub fn build_parallel_symbol(theme: &RenderTheme) -> String {
    let st = &theme.colors.stroke;
    let sw = n(theme.stroke_width);
    let line = |x1: u8, y1: u8, x2: u8, y2: u8, dash: &str| {
        format!("<line x1=\"{x1}\" y1=\"{y1}\" x2=\"{x2}\" y2=\"{y2}\" stroke=\"{st}\" stroke-width=\"{sw}\"{dash} />")
    };
    let dash = " stroke-dasharray=\"4,2\"";
    format!(
        "<g>\n    {}\n    {}\n    {}\n    {}\n    {}\n    {}\n    <text x=\"40\" y=\"23\" text-anchor=\"middle\" font-size=\"10\" font-family=\"monospace\" fill=\"{}\">∥</text>\n  </g>",
        line(0, 20, 16, 20, ""),
        line(16, 6, 16, 34, ""),
        line(16, 12, 64, 12, dash),
        line(16, 28, 64, 28, dash),
        line(64, 6, 64, 34, ""),
        line(64, 20, 80, 20, ""),
        theme.colors.text
    )
}

/// The generic series glyph (`buildSeriesSymbol`).
pub fn build_series_symbol(theme: &RenderTheme) -> String {
    format!(
        "<g>\n    <line x1=\"0\" y1=\"20\" x2=\"80\" y2=\"20\" stroke=\"{}\" stroke-width=\"{}\" />\n    <text x=\"40\" y=\"23\" text-anchor=\"middle\" font-size=\"10\" font-family=\"monospace\" fill=\"{}\">—</text>\n  </g>",
        theme.colors.stroke,
        n(theme.stroke_width),
        theme.colors.text
    )
}
