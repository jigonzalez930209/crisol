//! Publication SVG and PNG export for a 2D document.

use std::sync::OnceLock;

use egui::{Pos2, Rect, Vec2, pos2};

use crate::document::ChemDocument;
use crate::drawing::{Drawing, Shape, Sizes};

/// Publication style.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ExportStyle {
    /// ACS 1996: black on white, 10 pt text for 14.4 pt bonds.
    Acs,
    /// Dark gray on white, with thinner lines and smaller text.
    Rsc,
    /// Black on white, with heavier lines.
    Wiley,
    /// Light on a dark background, in ACS proportions.
    Dark,
}

impl ExportStyle {
    /// Background and ink.
    fn colors(self) -> (&'static str, &'static str) {
        match self {
            Self::Acs | Self::Wiley => ("#ffffff", "#000000"),
            Self::Rsc => ("#ffffff", "#222222"),
            Self::Dark => ("#111827", "#f9fafb"),
        }
    }

    /// Sizes in ångström, from the points the style gives for its bond length.
    fn sizes(self) -> Sizes {
        // Bond length, font, line width, all in points.
        let (bond, font, line) = match self {
            Self::Acs | Self::Dark => (14.4, 10.0, 0.6),
            Self::Rsc => (12.2, 7.0, 0.5),
            Self::Wiley => (17.0, 12.0, 1.0),
        };
        let point = 1.5 / bond;
        Sizes {
            unit: 1.0,
            font: font * point,
            line: line * point,
            gap: 0.27,
            margin: 1.6 * point,
        }
    }
}

/// SVG/PNG export options.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExportOptions {
    /// Output width in pixels at 96 DPI.
    pub width: u32,
    /// Output height in pixels at 96 DPI.
    pub height: u32,
    /// Publication style.
    pub style: ExportStyle,
    /// Least padding in pixels.
    pub padding: f32,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            width: 1200,
            height: 800,
            style: ExportStyle::Acs,
            padding: 40.0,
        }
    }
}

/// Most pixels one ångström takes, so that a small molecule is not blown up to fill the
/// image.
const LARGEST_UNIT: f32 = 80.0;

/// Render the document as SVG.
///
/// The file shows what the editor shows, in black and in the proportions of the
/// publication style: line width and text follow the length of the bonds. The drawing,
/// with its labels, arrows and conditions, is centred and scaled to fit.
pub fn to_svg(document: &ChemDocument, options: ExportOptions) -> String {
    let (background, ink) = options.style.colors();
    // Laid out once with one unit to the ångström, then scaled as a whole.
    let drawing = Drawing::new(
        document,
        options.style.sizes(),
        &|[x, y]| pos2(x as f32, -y as f32),
        &text_width,
    );
    let (width, height) = (options.width.max(1) as f32, options.height.max(1) as f32);
    let bounds = Some(drawing.bounds(&text_width))
        .filter(|bounds| bounds.is_finite())
        .unwrap_or_else(|| Rect::from_center_size(Pos2::ZERO, Vec2::splat(1.0)));
    let padding = options.padding.clamp(0.0, 0.45 * width.min(height));
    let scale = ((width - 2.0 * padding) / bounds.width().max(0.1))
        .min((height - 2.0 * padding) / bounds.height().max(0.1))
        .min(LARGEST_UNIT);
    let map = |point: Pos2| pos2(width / 2.0, height / 2.0) + (point - bounds.center()) * scale;
    let list = |points: &[Pos2]| {
        points
            .iter()
            .map(|point| {
                let point = map(*point);
                format!("{:.2},{:.2}", point.x, point.y)
            })
            .collect::<Vec<_>>()
            .join(" ")
    };
    let mut output = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{0}\" height=\"{1}\" viewBox=\"0 0 {0} {1}\">\n<rect width=\"100%\" height=\"100%\" fill=\"{background}\"/>\n<g fill=\"none\" stroke=\"{ink}\" stroke-linecap=\"round\" stroke-linejoin=\"round\" font-family=\"{FONT_FAMILY}\">\n",
        options.width, options.height
    );
    for mark in &drawing.marks {
        output.push_str(&match &mark.shape {
            Shape::Line { points, width } if points.len() == 2 => {
                let (a, b) = (map(points[0]), map(points[1]));
                format!(
                    "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke-width=\"{:.2}\"/>\n",
                    a.x,
                    a.y,
                    b.x,
                    b.y,
                    width * scale
                )
            }
            Shape::Line { points, width } => format!(
                "<polyline points=\"{}\" stroke-width=\"{:.2}\"/>\n",
                list(points),
                width * scale
            ),
            Shape::Fill(points) => format!(
                "<polygon points=\"{}\" fill=\"{ink}\" stroke=\"none\"/>\n",
                list(points)
            ),
            Shape::Circle { center, radius, width } => {
                let center = map(*center);
                format!(
                    "<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"{:.2}\" stroke-width=\"{:.2}\"/>\n",
                    center.x,
                    center.y,
                    radius * scale,
                    width * scale
                )
            }
            Shape::Dot { center, radius } => {
                let center = map(*center);
                format!(
                    "<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"{:.2}\" fill=\"{ink}\" stroke=\"none\"/>\n",
                    center.x,
                    center.y,
                    radius * scale
                )
            }
            Shape::Text { at, text, size } => {
                let at = map(*at);
                format!(
                    "<text x=\"{:.2}\" y=\"{:.2}\" font-size=\"{:.2}\" fill=\"{ink}\" stroke=\"none\">{}</text>\n",
                    at.x,
                    at.y,
                    size * scale,
                    escape(text)
                )
            }
            // Conditions are printed without the box that the editor draws around them.
            Shape::Frame(_) => String::new(),
        });
    }
    output.push_str("</g>\n</svg>\n");
    output
}

/// Fonts with the letter widths of [`text_width`].
const FONT_FAMILY: &str = "Arial, Helvetica, Liberation Sans, sans-serif";

/// How wide Arial and Helvetica set `text`, so that the layout needs no font.
fn text_width(text: &str, size: f32) -> f32 {
    text.chars()
        .map(|character| match character {
            'i' | 'j' | 'l' | '\'' => 0.222,
            ' ' | '!' | ',' | '.' | '/' | ':' | ';' | 'I' | '[' | ']' | '\\' | 'f' | 't' => 0.278,
            '(' | ')' | '-' | 'r' | '`' | '°' => 0.333,
            'c' | 'k' | 's' | 'v' | 'x' | 'y' | 'z' | 'J' => 0.5,
            '+' | '−' | '<' | '=' | '>' => 0.584,
            'F' | 'T' | 'Z' => 0.611,
            'A' | 'B' | 'E' | 'K' | 'P' | 'S' | 'V' | 'X' | 'Y' | '&' => 0.667,
            'C' | 'D' | 'H' | 'N' | 'R' | 'U' | 'w' => 0.722,
            'G' | 'O' | 'Q' => 0.778,
            'M' | 'm' => 0.833,
            '%' => 0.889,
            'W' => 0.944,
            '@' => 1.015,
            _ => 0.556,
        })
        .sum::<f32>()
        * size
}

/// Most pixels a PNG export may allocate (about 400 MB of RGBA).
const MAX_PIXELS: u64 = 100_000_000;

/// The fonts of the system, and one of our own for where there are none, as in a browser.
fn fonts() -> &'static resvg::usvg::FontdbResolver {
    static FONTS: OnceLock<resvg::usvg::FontdbResolver> = OnceLock::new();
    FONTS.get_or_init(|| {
        resvg::usvg::FontdbResolver::new(|| {
            let mut database = resvg::usvg::fontdb::Database::new();
            database.load_system_fonts();
            // The name an SVG viewer falls back to must be a family this machine has.
            let present = ["Arial", "Liberation Sans", "Helvetica", "DejaVu Sans"]
                .into_iter()
                .find(|name| {
                    database
                        .query(&resvg::usvg::fontdb::Query {
                            families: &[resvg::usvg::fontdb::Family::Name(name)],
                            ..Default::default()
                        })
                        .is_some()
                });
            database.load_font_data(epaint_default_fonts::UBUNTU_LIGHT.to_vec());
            database.set_sans_serif_family(present.unwrap_or("Ubuntu"));
            database
        })
    })
}

/// Render the document as a PNG at `dpi` (96 DPI is 1x).
///
/// # Errors
/// When the SVG cannot be rasterized or encoded.
pub fn to_png(document: &ChemDocument, options: ExportOptions, dpi: u32) -> Result<Vec<u8>, String> {
    let svg = to_svg(document, options);
    let mut resolvers = resvg::usvg::Resolvers {
        // Without this, the resolver has no fonts.
        font: fonts(),
        ..Default::default()
    };
    // The SVG is generated here, but its labels come from the document: never let one pull
    // in a file through an `href`.
    resolvers.image_href.resolve_string = Box::new(|_, _, _| None);
    let tree = resvg::usvg::Tree::from_str(&svg, &resvg::usvg::Options::default(), &resolvers)
        .map_err(|error| error.to_string())?;
    // `dpi` and the size are caller-controlled: u32::MAX would ask for terapixels.
    let scale = dpi.clamp(72, 1_200) as f32 / 96.0;
    let width = (options.width as f32 * scale).round().max(1.0) as u32;
    let height = (options.height as f32 * scale).round().max(1.0) as u32;
    if u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err("the image is too large".to_owned());
    }
    let mut pixmap = resvg::tiny_skia::Pixmap::new(width, height).ok_or_else(|| "pixmap".to_owned())?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(
            width as f32 / options.width as f32,
            height as f32 / options.height as f32,
        ),
        &mut pixmap.as_mut(),
    );
    pixmap.encode_png().map_err(|error| error.to_string())
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crisol_chem_core::{BondOrder, DocumentId, Element};

    fn document() -> ChemDocument {
        let mut document = ChemDocument::new(DocumentId::new(1), "test");
        let c = document
            .molecule
            .add_atom(Element::from_symbol("C").expect("C"), [0.0, 0.0, 0.0]);
        let o = document
            .molecule
            .add_atom(Element::from_symbol("O").expect("O"), [1.2, 0.0, 0.0]);
        document.molecule.add_bond(c, o, BondOrder::Double).expect("bond");
        document
    }

    #[test]
    fn svg_contains_the_atoms_and_style() {
        let svg = to_svg(&document(), ExportOptions::default());
        assert!(svg.starts_with("<?xml"));
        assert!(svg.contains("<svg"));
        assert!(svg.contains("fill=\"#ffffff\""));
        assert!(svg.contains("stroke-width"));
    }

    #[test]
    fn png_has_the_png_signature() {
        let png = to_png(&document(), ExportOptions::default(), 96).expect("png");
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    }
}
