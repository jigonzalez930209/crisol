//! A software rasterizer for balls, sticks, and triangles.
//!
//! Each primitive visits only the pixels inside its bounds on screen and keeps the nearest
//! hit, found exactly on the ray through the pixel.

use egui::{Color32, Rect, pos2, vec2};

use super::{ClipPlane, RenderOptions};
use crate::camera::Camera3D;
use crate::math::Vec3;
use crate::representation::RepresentationSet;
use crate::scene::Mol3dScene;
use crate::sticks::Sticks;
use crate::view::{Mol3dView, OverlayColors, Triangle, light};

mod hits;

use hits::{capsule_hit, triangle_hit};

/// Thickness of an overlay line one point wide, in Angstrom.
const LINE_RADIUS: f64 = 0.015;

/// A capsule; a ball when both ends are the same point.
struct Rod {
    a: Vec3,
    b: Vec3,
    radius: f64,
    color: [u8; 3],
}

/// What a frame draws.
pub(super) struct Solids {
    rods: Vec<Rod>,
    /// Lines keep their color whatever the light.
    lines: Vec<Rod>,
    opaque: Vec<Triangle>,
    translucent: Vec<Triangle>,
}

impl Solids {
    /// The atoms and bonds of `scene`.
    pub fn new(
        scene: &Mol3dScene,
        representations: &RepresentationSet,
        camera: Camera3D,
        options: &RenderOptions,
    ) -> Self {
        let mut rods = Vec::new();
        for atom in &scene.atoms {
            let representation = representations.for_atom(atom.id);
            let radius = if representation.shows_atoms() {
                representation.atom_radius(atom) * options.atom_scale
            } else {
                representation.bond_radius() * options.bond_scale
            };
            if atom.position.is_finite() && !clipped(atom.position, &options.clip_planes) {
                rods.push(Rod {
                    a: atom.position,
                    b: atom.position,
                    radius,
                    color: options.color_scheme.color(atom),
                });
            }
        }
        let sticks = Sticks::new(scene);
        for bond in &scene.bonds {
            let Some((a, b)) = sticks.ends(bond) else {
                continue;
            };
            for stick in sticks.drawn(bond, representations, options.bond_scale, camera.forward()) {
                rods.push(Rod {
                    a: stick.a,
                    b: stick.b,
                    radius: stick.radius,
                    color: options.color_scheme.color(if stick.first { a } else { b }),
                });
            }
        }
        Self {
            rods,
            lines: Vec::new(),
            opaque: Vec::new(),
            translucent: Vec::new(),
        }
    }

    /// Everything else that `view` shows.
    pub fn add_overlay(&mut self, view: &Mol3dView) {
        let colors = OverlayColors {
            cell: Color32::from_gray(120),
            accent: Color32::from_rgb(230, 150, 30),
        };
        self.lines.extend(view.lines(colors).into_iter().map(|line| Rod {
            a: line.ends[0],
            b: line.ends[1],
            radius: LINE_RADIUS * f64::from(line.width),
            color: [line.color.r(), line.color.g(), line.color.b()],
        }));
        let (opaque, translucent) = view
            .triangles()
            .into_iter()
            .partition(|triangle| triangle.colors.iter().all(|color| color.is_opaque()));
        self.opaque = opaque;
        self.translucent = translucent;
        // Farthest first, so that each layer goes over the ones behind it.
        let eye = view.camera.eye();
        let forward = view.camera.forward();
        let depth = |triangle: &Triangle| {
            let [a, b, c] = triangle.points;
            (a + b + c - eye * 3.0).dot(forward)
        };
        self.translucent.sort_by(|a, b| depth(b).total_cmp(&depth(a)));
    }
}

/// The image being drawn: straight-alpha colors, and the distance along each ray.
pub(super) struct Frame {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
    pub depth: Vec<f32>,
}

/// Pixel columns and rows covered by a primitive, ends excluded.
#[derive(Clone, Copy)]
struct Bounds {
    x: (u32, u32),
    y: (u32, u32),
}

/// Rays through the pixels of a frame.
struct Rays {
    origin: Vec3,
    /// Direction, or origin offset, of the pixel at the top left, per column, and per row.
    corner: Vec3,
    column: Vec3,
    row: Vec3,
    parallel: Option<Vec3>,
}

impl Rays {
    fn new(camera: Camera3D, viewport: Rect) -> Self {
        let (width, height) = (f64::from(viewport.width()), f64::from(viewport.height()));
        let (half_height, parallel) = match camera.projection {
            crate::camera::Projection3D::Perspective { fov_degrees } => ((fov_degrees.to_radians() * 0.5).tan(), None),
            crate::camera::Projection3D::Orthographic { half_height } => (half_height, Some(camera.forward())),
        };
        let pixel = 2.0 * half_height / height;
        let (right, up) = (camera.right(), camera.up());
        let base = if parallel.is_some() {
            Vec3::ZERO
        } else {
            camera.forward()
        };
        Self {
            origin: camera.eye(),
            corner: base - right * (pixel * (width - 1.0) * 0.5) + up * (pixel * (height - 1.0) * 0.5),
            column: right * pixel,
            row: up * -pixel,
            parallel,
        }
    }

    /// Origin and unit direction of the ray through the center of a pixel.
    fn at(&self, x: u32, y: u32) -> (Vec3, Vec3) {
        let offset = self.corner + self.column * f64::from(x) + self.row * f64::from(y);
        match self.parallel {
            Some(direction) => (self.origin + offset, direction),
            None => (self.origin, offset.normalized()),
        }
    }
}

/// The nearest and farthest depth of the scene, for the depth cue.
struct Cue {
    forward: Vec3,
    eye: Vec3,
    near: f64,
    span: f64,
}

impl Cue {
    fn new(solids: &Solids, camera: Camera3D) -> Self {
        let (eye, forward) = (camera.eye(), camera.forward());
        let depths = solids.rods.iter().map(|rod| (rod.a - eye).dot(forward));
        let (near, far) = depths.fold((f64::INFINITY, f64::NEG_INFINITY), |(near, far), depth| {
            (near.min(depth), far.max(depth))
        });
        Self {
            forward,
            eye,
            near,
            span: (far - near).max(1.0),
        }
    }

    fn fade(&self, point: Vec3) -> f64 {
        let depth = ((point - self.eye).dot(self.forward) - self.near) / self.span;
        1.0 - 0.25 * depth.clamp(0.0, 1.0)
    }
}

impl Frame {
    pub fn new(width: u32, height: u32) -> Self {
        let count = width as usize * height as usize;
        Self {
            width,
            height,
            pixels: vec![0; count * 4],
            depth: vec![f32::INFINITY; count],
        }
    }

    fn viewport(&self) -> Rect {
        Rect::from_min_size(pos2(0.0, 0.0), vec2(self.width as f32, self.height as f32))
    }

    /// Draw everything that hides what is behind it.
    pub fn draw_opaque(&mut self, solids: &Solids, camera: Camera3D, options: &RenderOptions) {
        let viewport = self.viewport();
        let rays = Rays::new(camera, viewport);
        let sun = light(camera);
        let cue = options.depth_cue.then(|| Cue::new(solids, camera));
        let tone = |color: [u8; 3], point: Vec3, light: f64| {
            let factor = light * cue.as_ref().map_or(1.0, |cue| cue.fade(point));
            color.map(|channel| (f64::from(channel) * factor).clamp(0.0, 255.0) as u8)
        };
        let bounds_of = |rod: &Rod| capsule_bounds(camera, viewport, rod);
        let rods = solids.rods.iter().map(bounds_of).collect::<Vec<_>>();
        let lines = solids.lines.iter().map(bounds_of).collect::<Vec<_>>();
        let triangles = solids
            .opaque
            .iter()
            .map(|triangle| triangle_bounds(camera, viewport, triangle))
            .collect::<Vec<_>>();
        self.bands(|band| {
            for (list, bounds, lit) in [(&solids.rods, &rods, true), (&solids.lines, &lines, false)] {
                for (rod, bounds) in list.iter().zip(bounds) {
                    let Some(bounds) = bounds else {
                        continue;
                    };
                    band.visit(*bounds, |x, y, nearest| {
                        let (origin, direction) = rays.at(x, y);
                        let distance = capsule_hit(origin, direction, rod)?;
                        if distance as f32 >= nearest {
                            return None;
                        }
                        let point = origin + direction * distance;
                        if rod.a != rod.b && clipped(point, &options.clip_planes) {
                            return None;
                        }
                        let light = if lit {
                            shade(rod.normal(point), sun, direction, options.toon)
                        } else {
                            1.0
                        };
                        Some((distance as f32, tone(rod.color, point, light), 1.0))
                    });
                }
            }
            for (triangle, bounds) in solids.opaque.iter().zip(&triangles) {
                let Some(bounds) = bounds else {
                    continue;
                };
                band.visit(*bounds, |x, y, nearest| {
                    let (origin, direction) = rays.at(x, y);
                    let (distance, weights) = triangle_hit(origin, direction, &triangle.points)?;
                    if distance as f32 >= nearest {
                        return None;
                    }
                    let (color, _) = mix(triangle, weights);
                    Some((distance as f32, tone(color, origin + direction * distance, 1.0), 1.0))
                });
            }
        });
    }

    /// Lay the translucent triangles over the finished frame, farthest first.
    pub fn draw_translucent(&mut self, solids: &Solids, camera: Camera3D) {
        if solids.translucent.is_empty() {
            return;
        }
        let viewport = self.viewport();
        let rays = Rays::new(camera, viewport);
        let bounds = solids
            .translucent
            .iter()
            .map(|triangle| triangle_bounds(camera, viewport, triangle))
            .collect::<Vec<_>>();
        self.bands(|band| {
            for (triangle, bounds) in solids.translucent.iter().zip(&bounds) {
                let Some(bounds) = bounds else {
                    continue;
                };
                band.visit(*bounds, |x, y, nearest| {
                    let (origin, direction) = rays.at(x, y);
                    let (distance, weights) = triangle_hit(origin, direction, &triangle.points)?;
                    let (color, alpha) = mix(triangle, weights);
                    // The depth stays that of the solids, so the next layer shows too.
                    ((distance as f32) < nearest).then_some((nearest, color, alpha))
                });
            }
        });
    }

    /// Run `draw` on horizontal bands of the frame, one per core.
    fn bands(&mut self, draw: impl Fn(&mut Band<'_>) + Sync) {
        let cores = std::thread::available_parallelism().map_or(1, usize::from).min(16);
        let rows = (self.height as usize).div_ceil(cores).max(1);
        let width = self.width as usize;
        let mut bands = self
            .pixels
            .chunks_mut(rows * width * 4)
            .zip(self.depth.chunks_mut(rows * width))
            .enumerate()
            .map(|(index, (pixels, depth))| Band {
                top: (index * rows) as u32,
                width: self.width,
                pixels,
                depth,
            })
            .collect::<Vec<_>>();
        // A platform without threads, such as the web, reports one core.
        if let [band] = bands.as_mut_slice() {
            draw(band);
            return;
        }
        std::thread::scope(|scope| {
            for band in &mut bands {
                scope.spawn(|| draw(band));
            }
        });
    }
}

/// Some whole rows of a frame.
struct Band<'a> {
    top: u32,
    width: u32,
    pixels: &'a mut [u8],
    depth: &'a mut [f32],
}

impl Band<'_> {
    /// Ask `hit` for the depth, color, and opacity at each pixel of `bounds`. It is given
    /// the pixel and the depth already there.
    fn visit(&mut self, bounds: Bounds, hit: impl Fn(u32, u32, f32) -> Option<(f32, [u8; 3], f32)>) {
        let bottom = self.top + self.depth.len() as u32 / self.width;
        for y in bounds.y.0.max(self.top)..bounds.y.1.min(bottom) {
            for x in bounds.x.0..bounds.x.1 {
                let index = ((y - self.top) * self.width + x) as usize;
                let Some((depth, color, alpha)) = hit(x, y, self.depth[index]) else {
                    continue;
                };
                self.depth[index] = depth;
                let pixel = &mut self.pixels[index * 4..index * 4 + 4];
                if alpha >= 1.0 {
                    pixel.copy_from_slice(&[color[0], color[1], color[2], 255]);
                } else {
                    let mut under = [pixel[0], pixel[1], pixel[2], pixel[3]];
                    blend(&mut under, color, alpha);
                    pixel.copy_from_slice(&under);
                }
            }
        }
    }
}

/// Lay `color` with opacity `alpha` over a straight-alpha pixel.
pub(super) fn blend(under: &mut [u8; 4], color: [u8; 3], alpha: f32) {
    let below = f32::from(under[3]) / 255.0 * (1.0 - alpha);
    let total = alpha + below;
    if total <= 0.0 {
        *under = [0; 4];
        return;
    }
    for (channel, over) in under.iter_mut().zip(color) {
        *channel = ((f32::from(over) * alpha + f32::from(*channel) * below) / total).round() as u8;
    }
    under[3] = (total * 255.0).round() as u8;
}

fn clipped(point: Vec3, planes: &[ClipPlane]) -> bool {
    planes
        .iter()
        .any(|plane| plane.normal.normalized().dot(point) > plane.offset)
}

/// How bright a surface is, for a viewer looking along `direction`.
fn shade(normal: Vec3, light: Vec3, direction: Vec3, toon: bool) -> f64 {
    let diffuse = normal.dot(light).max(0.0);
    if toon {
        return 0.4 + 0.6 * (diffuse * 3.0).round() / 3.0;
    }
    let half_vector = (light - direction).normalized();
    0.3 + 0.7 * diffuse + 0.35 * normal.dot(half_vector).max(0.0).powi(48)
}

/// The color and opacity between the corners of a triangle.
fn mix(triangle: &Triangle, weights: [f64; 3]) -> ([u8; 3], f32) {
    let mut sums = [0.0; 4];
    for (color, weight) in triangle.colors.iter().zip(weights) {
        for (sum, channel) in sums.iter_mut().zip(color.to_srgba_unmultiplied()) {
            *sum += f64::from(channel) * weight;
        }
    }
    let [r, g, b, a] = sums.map(|sum| sum.round().clamp(0.0, 255.0));
    ([r as u8, g as u8, b as u8], (a / 255.0) as f32)
}

/// The pixels that the projection of a set of points spans. A set that reaches behind the
/// camera may cover all of them.
fn bounds_of(points: impl Iterator<Item = Option<egui::Pos2>>, viewport: Rect) -> Option<Bounds> {
    let mut rect = Rect::NOTHING;
    for point in points {
        match point {
            Some(point) => rect.extend_with(point),
            None => {
                rect = viewport;
                break;
            }
        }
    }
    let rect = rect.expand(1.0).intersect(viewport);
    rect.is_positive().then(|| Bounds {
        x: (rect.left() as u32, rect.right().ceil() as u32),
        y: (rect.top() as u32, rect.bottom().ceil() as u32),
    })
}

fn capsule_bounds(camera: Camera3D, viewport: Rect, rod: &Rod) -> Option<Bounds> {
    let axes = [camera.right(), camera.up(), camera.forward()].map(|axis| axis * rod.radius);
    // Behind the camera altogether.
    let eye = camera.eye();
    if [rod.a, rod.b]
        .iter()
        .all(|end| (*end - eye).dot(camera.forward()) < -rod.radius)
    {
        return None;
    }
    // A box facing the camera around each end holds the ball there, and the projection of
    // both boxes holds everything between them.
    let corners = [rod.a, rod.b].into_iter().flat_map(|end| {
        (0..8).map(move |index| {
            let sign = |bit: usize| if index & bit == 0 { -1.0 } else { 1.0 };
            end + axes[0] * sign(1) + axes[1] * sign(2) + axes[2] * sign(4)
        })
    });
    bounds_of(
        corners.map(|corner| camera.project(corner, viewport).map(|(screen, _)| screen)),
        viewport,
    )
}

fn triangle_bounds(camera: Camera3D, viewport: Rect, triangle: &Triangle) -> Option<Bounds> {
    bounds_of(
        triangle
            .points
            .iter()
            .map(|point| camera.project(*point, viewport).map(|(screen, _)| screen)),
        viewport,
    )
}
