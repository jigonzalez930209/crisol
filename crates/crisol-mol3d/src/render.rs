//! Offscreen software rendering for publication figures.
//!
//! The interactive viewport remains `egui`; this module provides deterministic
//! headless frames (4K/8K, transparent background, clipping, SSAO, and toon edges)
//! and is also the reference used by the regression tests.

use image::{ImageFormat, RgbaImage};

mod raster;

use crate::color::ColorScheme;
use crate::math::Vec3;
use crate::measure::centroid;
use crate::representation::RepresentationSet;
use crate::scene::Mol3dScene;
use crate::view::{Mol3dStyle, Mol3dView};

/// A half-space clip: keep points with `normal · p <= offset`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClipPlane {
    /// Plane normal; does not need to be unit length.
    pub normal: Vec3,
    /// Plane offset along the normalized normal.
    pub offset: f64,
}

/// Offscreen rendering options.
#[derive(Clone, Debug, PartialEq)]
pub struct RenderOptions {
    /// Output width in pixels.
    pub width: u32,
    /// Output height in pixels.
    pub height: u32,
    /// Supersampling factor (`1` disables it).
    pub supersample: u32,
    /// Background color.
    pub background: [u8; 4],
    /// Keep the background transparent.
    pub transparent: bool,
    /// Dim distant atoms.
    pub depth_cue: bool,
    /// Screen-space ambient occlusion.
    pub ambient_occlusion: bool,
    /// Quantized toon shading and dark silhouettes.
    pub toon: bool,
    /// Explicit silhouettes on depth discontinuities.
    pub silhouette: bool,
    /// Display radius multiplier.
    pub atom_scale: f64,
    /// Bond radius multiplier.
    pub bond_scale: f64,
    /// Color scheme.
    pub color_scheme: ColorScheme,
    /// Active clipping half-spaces.
    pub clip_planes: Vec<ClipPlane>,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            width: 1600,
            height: 1200,
            supersample: 2,
            background: [255, 255, 255, 255],
            transparent: false,
            depth_cue: true,
            ambient_occlusion: true,
            toon: false,
            silhouette: false,
            atom_scale: 1.0,
            bond_scale: 1.0,
            color_scheme: ColorScheme::Cpk,
            clip_planes: Vec::new(),
        }
    }
}

impl RenderOptions {
    /// A 4K figure with a transparent background.
    pub fn figure_4k() -> Self {
        Self {
            width: 3840,
            height: 2160,
            supersample: 2,
            transparent: true,
            ..Self::default()
        }
    }

    /// An 8K figure with a transparent background.
    pub fn figure_8k() -> Self {
        Self {
            width: 7680,
            height: 4320,
            supersample: 1,
            transparent: true,
            ..Self::default()
        }
    }
}

/// Largest edge of a rendered image, in pixels.
const MAX_EDGE: u32 = 8_192;

/// Most pixels (before supersampling) of a rendered image.
const MAX_PIXELS: u64 = 36_000_000;

/// Most samples per pixel edge.
const MAX_SUPERSAMPLE: u32 = 4;

/// The output size and supersampling factor that fit the limits, keeping the aspect ratio.
fn bounded_size(options: &RenderOptions) -> (u32, u32, u32) {
    let mut width = options.width.clamp(1, MAX_EDGE);
    let mut height = options.height.clamp(1, MAX_EDGE);
    let mut scale = options.supersample.clamp(1, MAX_SUPERSAMPLE);
    // Supersampling multiplies both edges; shed it first, then shrink the image.
    while scale > 1 && u64::from(width * scale) * u64::from(height * scale) > MAX_PIXELS {
        scale -= 1;
    }
    while u64::from(width) * u64::from(height) * u64::from(scale * scale) > MAX_PIXELS {
        width = (width * 9 / 10).max(1);
        height = (height * 9 / 10).max(1);
    }
    (width, height, scale)
}

/// Render the scene to an RGBA image, as balls and sticks.
///
/// The image is at most 8192 pixels on a side and 36 million pixels in all; a larger
/// request is rendered at the largest size that fits. [`Mol3dView::capture_figure`]
/// renders the representations and the surfaces of a view.
pub fn render_rgba(scene: &Mol3dScene, camera: crate::camera::Camera3D, options: &RenderOptions) -> RgbaImage {
    render_solids(
        &raster::Solids::new(scene, &RepresentationSet::default(), camera, options),
        camera,
        options,
    )
}

fn render_solids(solids: &raster::Solids, camera: crate::camera::Camera3D, options: &RenderOptions) -> RgbaImage {
    // `width * scale` overflowed u32 and the pixel buffer was sized from it unchecked. A
    // request beyond the limits is rendered smaller rather than allocated.
    let (out_width, out_height, scale) = bounded_size(options);
    let (width, height) = (out_width * scale, out_height * scale);
    let mut frame = raster::Frame::new(width, height);
    frame.draw_opaque(solids, camera, options);
    if options.ambient_occlusion || options.silhouette || options.toon {
        post_process(&mut frame, options);
    }
    frame.draw_translucent(solids, camera);
    let mut pixels = frame.pixels;
    if scale > 1 {
        pixels = downsample(&pixels, width, height, scale);
    }
    if !options.transparent {
        fill_background(&mut pixels, options.background);
    }
    RgbaImage::from_raw(out_width, out_height, pixels).unwrap_or_default()
}

fn encode_png(image: &RgbaImage) -> Result<Vec<u8>, String> {
    let mut bytes = std::io::Cursor::new(Vec::new());
    image
        .write_to(&mut bytes, ImageFormat::Png)
        .map_err(|error| error.to_string())?;
    Ok(bytes.into_inner())
}

/// Render directly to PNG bytes.
///
/// # Errors
/// When the PNG encoder fails.
pub fn render_png(
    scene: &Mol3dScene,
    camera: crate::camera::Camera3D,
    options: &RenderOptions,
) -> Result<Vec<u8>, String> {
    encode_png(&render_rgba(scene, camera, options))
}

impl Mol3dView {
    /// Render the view as it is on screen, with its camera and style, to PNG bytes.
    ///
    /// # Errors
    /// When the PNG encoder fails.
    pub fn capture_png(&self, width: u32, height: u32, transparent: bool) -> Result<Vec<u8>, String> {
        let defaults = RenderOptions::default();
        self.capture_figure(&RenderOptions {
            width,
            height,
            transparent,
            background: self
                .style
                .background
                .map_or(defaults.background, |color| color.to_srgba_unmultiplied()),
            color_scheme: self.color_scheme,
            ..render_style(&self.style)
        })
    }

    /// Render a publication figure of the view: its representations, ribbons, surfaces,
    /// polyhedra, planes, and cell, with the sizes and colors of `options`.
    ///
    /// # Errors
    /// When the PNG encoder fails.
    pub fn capture_figure(&self, options: &RenderOptions) -> Result<Vec<u8>, String> {
        let mut solids = raster::Solids::new(&self.scene, &self.representations, self.camera, options);
        solids.add_overlay(self);
        encode_png(&render_solids(&solids, self.camera, options))
    }
}

/// The default representation-aware style used by the offscreen renderer.
pub fn render_style(style: &Mol3dStyle) -> RenderOptions {
    RenderOptions {
        depth_cue: style.depth_cue,
        atom_scale: style.atom_scale,
        bond_scale: f64::from(style.bond_width) * 0.5,
        ..RenderOptions::default()
    }
}

/// Darken creases and draw outlines, from the depth of the finished frame.
fn post_process(frame: &mut raster::Frame, options: &RenderOptions) {
    let (width, height) = (frame.width as i32, frame.height as i32);
    // Effects are a share of the figure, not a number of pixels: one pixel of outline
    // cannot be seen at 4K.
    let unit = (height as f32 / 900.0).max(1.0);
    let depth = std::mem::take(&mut frame.depth);
    let at =
        |x: i32, y: i32| ((0..width).contains(&x) && (0..height).contains(&y)).then(|| depth[(y * width + x) as usize]);
    let mut disc = Vec::new();
    for radius in [2.0, 4.5, 8.0_f32] {
        for step in 0..8 {
            let angle = std::f32::consts::TAU * (step as f32 + radius * 0.37) / 8.0;
            let offset = radius * unit;
            disc.push((
                (angle.cos() * offset).round() as i32,
                (angle.sin() * offset).round() as i32,
            ));
        }
    }
    let outline = unit.round() as i32;
    for y in 0..height {
        for x in 0..width {
            let index = (y * width + x) as usize;
            let here = depth[index];
            if !here.is_finite() {
                continue;
            }
            let color = &mut frame.pixels[index * 4..index * 4 + 3];
            if (options.silhouette || options.toon)
                && [(-outline, 0), (outline, 0), (0, -outline), (0, outline)]
                    .iter()
                    .filter_map(|(dx, dy)| at(x + dx, y + dy))
                    .any(|neighbor| neighbor - here > 0.3)
            {
                color.copy_from_slice(&[20, 20, 20]);
                continue;
            }
            if options.ambient_occlusion {
                // Something much nearer the viewer is another part of the molecule: it
                // does not darken what is far behind it.
                let blocked = disc
                    .iter()
                    .filter_map(|(dx, dy)| at(x + dx, y + dy))
                    .map(|neighbor| here - neighbor)
                    .filter(|step| *step > 0.08)
                    .map(|step| 1.0 / (1.0 + step * step))
                    .sum::<f32>();
                let light = 1.0 - 0.45 * blocked / disc.len() as f32;
                for channel in color {
                    *channel = (f32::from(*channel) * light) as u8;
                }
            }
        }
    }
    frame.depth = depth;
}

/// Put an opaque color behind the image.
fn fill_background(pixels: &mut [u8], background: [u8; 4]) {
    for pixel in pixels.chunks_exact_mut(4) {
        let mut color = background;
        raster::blend(&mut color, [pixel[0], pixel[1], pixel[2]], f32::from(pixel[3]) / 255.0);
        pixel.copy_from_slice(&color);
    }
}

/// Average blocks of `scale` × `scale` pixels. Colors count by their opacity, so the
/// transparent background does not darken the edges.
fn downsample(pixels: &[u8], width: u32, height: u32, scale: u32) -> Vec<u8> {
    let out_width = width / scale;
    let out_height = height / scale;
    let mut output = vec![0u8; (out_width * out_height * 4) as usize];
    for y in 0..out_height {
        for x in 0..out_width {
            let mut color = [0u32; 3];
            let mut alpha = 0u32;
            for dy in 0..scale {
                for dx in 0..scale {
                    let index = (((y * scale + dy) * width + (x * scale + dx)) * 4) as usize;
                    let opacity = u32::from(pixels[index + 3]);
                    alpha += opacity;
                    for (sum, channel) in color.iter_mut().zip(&pixels[index..index + 3]) {
                        *sum += u32::from(*channel) * opacity;
                    }
                }
            }
            let index = ((y * out_width + x) * 4) as usize;
            for (out, sum) in output[index..index + 3].iter_mut().zip(color) {
                *out = ((sum + alpha / 2) / alpha.max(1)) as u8;
            }
            output[index + 3] = ((alpha + scale * scale / 2) / (scale * scale)) as u8;
        }
    }
    output
}

/// The centroid helper exposed for figure annotations.
pub fn figure_center(scene: &Mol3dScene) -> Option<Vec3> {
    let points = scene.atoms.iter().map(|atom| atom.position).collect::<Vec<_>>();
    centroid(&points)
}

#[cfg(test)]
mod tests;
