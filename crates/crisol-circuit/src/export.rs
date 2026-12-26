//! Download helpers: SVG and DSL files.

use crate::domain::CircuitNode;
use crate::js;
use crate::parser::{SerializeOptions, serialize_with};
use crate::render::{DslPreviewOptions, SymbolColorMode, ThemeMode, render_dsl_preview_svg};

/// Options of [`build_download_circuit_svg`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DownloadCircuitSvgOptions {
    /// Light by default; dark only when the user opts in.
    pub theme_mode: ThemeMode,
    /// Label elements with parameter values (default true).
    pub show_params: bool,
}

impl Default for DownloadCircuitSvgOptions {
    fn default() -> Self {
        DownloadCircuitSvgOptions {
            theme_mode: ThemeMode::Light,
            show_params: true,
        }
    }
}

/// A standalone SVG for download: transparent background, no grid, per-kind colours.
/// `None` when the DSL does not parse.
pub fn build_download_circuit_svg(dsl: &str, options: DownloadCircuitSvgOptions) -> Option<String> {
    render_dsl_preview_svg(
        dsl,
        &DslPreviewOptions {
            theme_mode: options.theme_mode,
            show_params: options.show_params,
            show_grid: false,
            color_mode: SymbolColorMode::Multicolor,
            ..DslPreviewOptions::default()
        },
    )
}

/// The DSL to download, with or without parameter values.
pub fn serialize_ast_for_export(ast: &CircuitNode, show_params: bool) -> String {
    serialize_with(
        ast,
        SerializeOptions {
            show_params,
            ..SerializeOptions::default()
        },
    )
}

/// A filesystem-safe file name from a DSL string, at most 180 code units before the
/// extension (`sanitizeDslFilename`).
pub fn sanitize_dsl_filename(dsl: &str, extension: &str) -> String {
    let ext = extension.strip_prefix('.').unwrap_or(extension);
    let mut base = String::new();
    let mut units = 0;
    for ch in js::trim(dsl).chars() {
        let invalid = matches!(
            ch,
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' | '\u{0}'..='\u{1f}'
        );
        if invalid || js::is_space(ch) {
            continue;
        }
        if units + ch.len_utf16() > 180 {
            break;
        }
        units += ch.len_utf16();
        base.push(ch);
    }
    if base.is_empty() {
        base.push_str("circuit");
    }
    format!("{base}.{ext}")
}

mod standalone;
pub use standalone::standalone_svg;

/// The largest side of a PNG, in pixels.
#[cfg(feature = "png")]
const MAX_PNG_SIDE: f32 = 8192.0;

/// The labels are monospace; the font is embedded, so a PNG is the same on every machine
/// and in a browser, where there are no system fonts to load.
#[cfg(feature = "png")]
fn fonts() -> &'static resvg::usvg::FontdbResolver {
    static FONTS: std::sync::OnceLock<resvg::usvg::FontdbResolver> = std::sync::OnceLock::new();
    FONTS.get_or_init(|| {
        resvg::usvg::FontdbResolver::new(|| {
            let mut database = resvg::usvg::fontdb::Database::new();
            database.load_font_data(epaint_default_fonts::HACK_REGULAR.to_vec());
            database.set_monospace_family("Hack");
            database
        })
    })
}

/// Rasterize an SVG circuit string into PNG bytes at `scale` (e.g. `2.0` for 2× DPI).
///
/// The SVG goes through [`standalone_svg`] first. A circuit whose picture would pass 8192
/// pixels on a side is drawn at a smaller scale, whole.
#[cfg(feature = "png")]
pub fn render_circuit_png(svg: &str, scale: f32) -> Result<Vec<u8>, String> {
    let options = resvg::usvg::Options {
        font_family: "Hack".to_owned(),
        ..resvg::usvg::Options::default()
    };
    let resolvers = resvg::usvg::Resolvers {
        font: fonts(),
        ..Default::default()
    };
    let tree =
        resvg::usvg::Tree::from_str(&standalone_svg(svg), &options, &resolvers).map_err(|err| err.to_string())?;
    let size = tree.size();
    let scale = scale
        .clamp(0.5, 8.0)
        .min(MAX_PNG_SIDE / size.width())
        .min(MAX_PNG_SIDE / size.height());
    let side = |length: f32| ((length * scale).ceil() as u32).clamp(1, MAX_PNG_SIDE as u32);
    let (width, height) = (side(size.width()), side(size.height()));

    let mut pixmap =
        resvg::tiny_skia::Pixmap::new(width, height).ok_or_else(|| "failed to allocate PNG pixmap".to_owned())?;
    let transform = resvg::tiny_skia::Transform::from_scale(scale, scale);
    resvg::render(&tree, transform, &mut pixmap.as_mut());

    // A pixmap holds colors multiplied by their alpha, and a PNG does not.
    let pixels: Vec<u8> = pixmap
        .pixels()
        .iter()
        .flat_map(|pixel| {
            let color = pixel.demultiply();
            [color.red(), color.green(), color.blue(), color.alpha()]
        })
        .collect();
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|err| err.to_string())?;
        writer.write_image_data(&pixels).map_err(|err| err.to_string())?;
    }
    Ok(out)
}
