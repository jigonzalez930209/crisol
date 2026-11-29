//! PNG rasterization with tiny-skia and the bundled font.

use ab_glyph::{Font, PxScale, ScaleFont, point};
use crisol_core::color::Rgba;
use crisol_plot_core::transform::{ScreenPoint, ScreenRect};
use tiny_skia::{Color, Paint, PathBuilder, Pixmap, Stroke, Transform as SkiaTransform};

use crate::RenderError;
use crate::scene::{Anchor, Prim};
use crate::text;

pub(crate) fn render(scene: &crate::layout::Scene, width: u32, height: u32) -> Result<Vec<u8>, RenderError> {
    let mut pixmap = Pixmap::new(width, height).ok_or(RenderError::Empty)?;
    let font = text::font()?;
    for prim in &scene.prims {
        match prim {
            Prim::Rect { rect, fill, stroke } => {
                let Some(path) = path_rect(*rect) else { continue };
                pixmap.fill_path(
                    &path,
                    &paint(*fill),
                    tiny_skia::FillRule::Winding,
                    SkiaTransform::identity(),
                    None,
                );
                if let Some((width, color)) = stroke {
                    pixmap.stroke_path(
                        &path,
                        &paint(*color),
                        &stroke_width(*width),
                        SkiaTransform::identity(),
                        None,
                    );
                }
            }
            Prim::Line { points, width, color } => {
                let Some(path) = path_line(points) else { continue };
                pixmap.stroke_path(
                    &path,
                    &paint(*color),
                    &stroke_width(*width),
                    SkiaTransform::identity(),
                    None,
                );
            }
            Prim::Polygon { points, fill, stroke } => {
                let Some(path) = path_polygon(points) else { continue };
                if !fill.is_transparent() {
                    pixmap.fill_path(
                        &path,
                        &paint(*fill),
                        tiny_skia::FillRule::Winding,
                        SkiaTransform::identity(),
                        None,
                    );
                }
                if let Some((width, color)) = stroke {
                    pixmap.stroke_path(
                        &path,
                        &paint(*color),
                        &stroke_width(*width),
                        SkiaTransform::identity(),
                        None,
                    );
                }
            }
            Prim::Circle {
                center,
                radius,
                fill,
                stroke,
            } => {
                let mut builder = PathBuilder::new();
                builder.push_circle(center.x, center.y, *radius);
                let Some(path) = builder.finish() else { continue };
                if !fill.is_transparent() {
                    pixmap.fill_path(
                        &path,
                        &paint(*fill),
                        tiny_skia::FillRule::Winding,
                        SkiaTransform::identity(),
                        None,
                    );
                }
                if let Some((width, color)) = stroke {
                    pixmap.stroke_path(
                        &path,
                        &paint(*color),
                        &stroke_width(*width),
                        SkiaTransform::identity(),
                        None,
                    );
                }
            }
            Prim::Text {
                pos,
                text,
                size,
                color,
                anchor,
            } => draw_text(&mut pixmap, &font, *pos, text, *size, *color, *anchor),
        }
    }
    encode(&pixmap)
}

fn paint(color: Rgba) -> Paint<'static> {
    let [r, g, b, a] = color.to_array();
    let mut paint = Paint::default();
    paint.set_color(Color::from_rgba8(
        unpremultiply(r, a),
        unpremultiply(g, a),
        unpremultiply(b, a),
        a,
    ));
    paint.anti_alias = true;
    paint
}

fn stroke_width(width: f32) -> Stroke {
    Stroke {
        width: width.max(0.1),
        ..Stroke::default()
    }
}

fn unpremultiply(channel: u8, alpha: u8) -> u8 {
    if alpha == 0 {
        0
    } else {
        ((u16::from(channel) * 255 + u16::from(alpha) / 2) / u16::from(alpha)).min(255) as u8
    }
}

fn path_rect(rect: ScreenRect) -> Option<tiny_skia::Path> {
    let rect = tiny_skia::Rect::from_ltrb(rect.left(), rect.top(), rect.right(), rect.bottom())?;
    let mut builder = PathBuilder::new();
    builder.push_rect(rect);
    builder.finish()
}

fn path_line(points: &[ScreenPoint]) -> Option<tiny_skia::Path> {
    let (first, rest) = points.split_first()?;
    let mut builder = PathBuilder::new();
    builder.move_to(first.x, first.y);
    for point in rest {
        builder.line_to(point.x, point.y);
    }
    builder.finish()
}

fn path_polygon(points: &[ScreenPoint]) -> Option<tiny_skia::Path> {
    let mut builder = PathBuilder::new();
    let (first, rest) = points.split_first()?;
    builder.move_to(first.x, first.y);
    for point in rest {
        builder.line_to(point.x, point.y);
    }
    builder.close();
    builder.finish()
}

fn draw_text(
    pixmap: &mut Pixmap,
    font: &ab_glyph::FontRef<'_>,
    pos: ScreenPoint,
    value: &str,
    size: f32,
    color: Rgba,
    anchor: Anchor,
) {
    let width = text::width(font, value, size);
    let mut x = match anchor {
        Anchor::Left => pos.x,
        Anchor::Center => pos.x - width * 0.5,
        Anchor::Right => pos.x - width,
    };
    let baseline = pos.y + text::ascent(font, size);
    let scaled = font.as_scaled(PxScale::from(size));
    let [r, g, b, a] = color.to_array();
    for character in value.chars() {
        let glyph_id = font.glyph_id(character);
        let glyph = glyph_id.with_scale_and_position(size, point(x, baseline));
        if let Some(outlined) = font.outline_glyph(glyph) {
            let bounds = outlined.px_bounds();
            outlined.draw(|gx, gy, coverage| {
                let px = bounds.min.x as i32 + gx as i32;
                let py = bounds.min.y as i32 + gy as i32;
                if px >= 0 && py >= 0 && (px as u32) < pixmap.width() && (py as u32) < pixmap.height() {
                    let index = (py as usize * pixmap.width() as usize + px as usize) * 4;
                    let data = pixmap.data_mut();
                    for (offset, source) in [r, g, b].into_iter().enumerate() {
                        let alpha = f32::from(a) / 255.0 * coverage;
                        let destination = f32::from(data[index + offset]);
                        data[index + offset] = (f32::from(source) * alpha + destination * (1.0 - alpha)).round() as u8;
                    }
                    let alpha = f32::from(a) / 255.0 * coverage;
                    let destination = f32::from(data[index + 3]);
                    data[index + 3] = (255.0 * alpha + destination * (1.0 - alpha)).round() as u8;
                }
            });
        }
        x += scaled.h_advance(glyph_id);
    }
}

fn encode(pixmap: &Pixmap) -> Result<Vec<u8>, RenderError> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, pixmap.width(), pixmap.height());
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder
        .write_header()
        .map_err(|error| RenderError::Png(error.to_string()))?;
    let mut straight = Vec::with_capacity(pixmap.data().len());
    for pixel in pixmap.data().chunks_exact(4) {
        let alpha = pixel[3];
        straight.extend_from_slice(&[
            unpremultiply(pixel[0], alpha),
            unpremultiply(pixel[1], alpha),
            unpremultiply(pixel[2], alpha),
            alpha,
        ]);
    }
    writer
        .write_image_data(&straight)
        .map_err(|error| RenderError::Png(error.to_string()))?;
    drop(writer);
    Ok(out)
}
