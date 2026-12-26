//! Hard caps on the memory resvg needs to draw a subtree of a [`usvg::Tree`], checked before it
//! draws.
//!
//! A cap on the target pixmap bounds the target only. While it draws, resvg also allocates, and
//! a failed allocation aborts the process rather than returning an error:
//! - a layer for every isolated group (opacity, blend mode, clip, mask, filter), clamped to 5 × 5
//!   times the target, and one more per link of a clip-path chain, per clip child that has its own
//!   clip-path, and per link of a mask-on-mask chain. A group with a filter is drawn without its
//!   rotation and skew, and the clamp is what covers the same area there: a strong skew makes it
//!   far larger than 5 × 5 targets;
//! - for a filter, the results that a later primitive still reads, each at most as large as the
//!   layer, a copy of one in the other color space, and what a primitive works on;
//! - a pattern tile of `width × height × scale`;
//! - for an embedded SVG image or an `feImage`, a pixmap of the current layer or filter region with
//!   a nested drawing inside.
//!
//! The checks are worst-case products, not a model of resvg's phases. A node is checked against
//! the layers of its ancestors (which are alive while it is drawn) and nothing else, and each
//! shared definition is walked once per size class, so the walk is linear in the file.
//!
//! The allocation counts were read from resvg 0.51.0 and the filtra 0.1.1 it filters with (the
//! check comes from PhotoCraft's `svg/limits.rs`). A caller that draws with another version should
//! treat the byte figures as an estimate with the same shape.

use std::collections::HashMap;

use usvg::Transform;

/// Filter primitives per filter. Real filters have 1 to 12
/// (Inkscape's drop shadow has 5), and 64 leaves headroom for generated ones.
const MAX_PRIMITIVES: usize = 64;
/// Links of one clip-path chain, mask-on-mask chain or nested clip children with their own
/// clip-path. Each link keeps a layer-sized buffer alive while the next is applied; real files use
/// one or two, and 16 layers of a 24 MP canvas (1.5 GiB) is the whole budget anyway.
const MAX_LINKS: usize = 16;
/// Patterns drawn inside patterns. Each tile is alive while the inner one is drawn.
const MAX_PATTERN_DEPTH: usize = 8;
/// Embedded SVG images inside embedded SVG images. Each draws on a pixmap of the enclosing
/// layer, which the live-bytes check charges, so deep chains of small images are harmless and
/// chains of big ones stop at the budget long before this.
const MAX_IMAGE_DEPTH: usize = 32;
/// Nested isolated groups, patterns, embedded images and filter images followed. It keeps this
/// walk, and resvg's own recursion, far from a stack overflow; real drawings stay under a few dozen.
const MAX_DEPTH: usize = 200;
/// Nested groups of any kind. usvg expands `<use>` chains up to its own 1024-level limit, possibly
/// two groups per level; resvg recurses three frames per level too, so a walk that stops here is
/// lighter on the stack than the drawing it guards.
const MAX_NEST: usize = 2_100;
/// Nodes the walk visits before it gives up as too complex to check. A node costs a few
/// nanoseconds, so this bounds the walk to well under a second.
const MAX_NODES: usize = 2_000_000;

/// Why a drawing should not be drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    /// Too many elements to check, rather than too much memory.
    pub complex: bool,
    /// Over the memory budget, as opposed to a nesting, chain or element-count cap.
    pub memory: bool,
    /// Why, for the user.
    pub message: String,
}

fn mib(bytes: f64) -> String {
    if bytes < 1e15 {
        format!("about {} MiB", (bytes / 1_048_576.0).ceil())
    } else {
        "an enormous amount of memory".to_string()
    }
}

fn memory(what: &str, bytes: f64, budget: f64) -> Refusal {
    let limit = budget as u64 >> 20;
    Refusal {
        complex: false,
        memory: true,
        message: format!("{what} needs {}, over the {limit} MiB limit", mib(bytes)),
    }
}

fn limit(what: &str, value: usize) -> Refusal {
    Refusal {
        complex: false,
        memory: false,
        message: format!("{what} (limit {value})"),
    }
}

/// A pixel count that is never NaN: unknown sizes count as unbounded.
pub fn px(v: f64) -> f64 {
    if v.is_nan() { f64::INFINITY } else { v }
}

/// What is alive where a node is drawn.
#[derive(Clone, Copy)]
struct Cx {
    /// Bytes held by the target and the layers of the ancestors.
    live: f64,
    /// Width and height in pixels of the pixmap being drawn on.
    layer: [f64; 2],
    /// Width and height of the largest group layer resvg makes in it (5 × 5 times its first target).
    cap: [f64; 2],
    /// Nested layers (isolated groups, patterns, embedded images, filter images).
    depth: usize,
    patterns: usize,
    images: usize,
    /// Nested groups of any kind: resvg and this walk recurse once per level.
    nest: usize,
}

/// What a subtree needs, relative to what is alive where it starts. A shared definition is walked
/// once per transform and size, and every later reference re-checks its profile against where it
/// is used, so nothing is skipped and the walk stays linear.
#[derive(Clone, Copy, Default)]
struct Profile {
    /// Most bytes it holds beyond the incoming live bytes.
    extra: f64,
    /// Most extra levels of nested layers, patterns, embedded images and groups below it.
    depth: usize,
    patterns: usize,
    images: usize,
    nest: usize,
}

impl Profile {
    fn max(self, o: Self) -> Self {
        Self {
            extra: self.extra.max(o.extra),
            depth: self.depth.max(o.depth),
            patterns: self.patterns.max(o.patterns),
            images: self.images.max(o.images),
            nest: self.nest.max(o.nest),
        }
    }

    /// This profile seen from a parent that adds `bytes` and one level of each kind in `levels`
    /// (layers, patterns, images, groups).
    fn under(self, bytes: f64, levels: [usize; 4]) -> Self {
        Self {
            extra: self.extra + bytes,
            depth: self.depth + levels[0],
            patterns: self.patterns + levels[1],
            images: self.images + levels[2],
            nest: self.nest + levels[3],
        }
    }
}

/// The pixels of a width and a height.
fn area([width, height]: [f64; 2]) -> f64 {
    px(width * height)
}

/// A shared definition at one linear transform, layer size and clamp.
type Key = (usize, [u32; 4], [u64; 2], [u64; 2]);

fn key(ptr: usize, ts: Transform, cx: Cx) -> Key {
    (
        ptr,
        [ts.sx.to_bits(), ts.kx.to_bits(), ts.ky.to_bits(), ts.sy.to_bits()],
        cx.layer.map(f64::to_bits),
        cx.cap.map(f64::to_bits),
    )
}

struct Walk {
    /// Bytes of RGBA8 buffers alive at once that the drawing may need.
    budget: f64,
    visited: usize,
    shared: HashMap<Key, Profile>,
    clips: HashMap<usize, usize>,
    masks: HashMap<usize, usize>,
}

mod filter;
mod walk;

/// Check that drawing `nodes` at `ts` onto a `width × height` pixmap keeps the RGBA8 buffers alive
/// at once inside `budget` bytes, given `held` bytes already in use (anything the caller keeps;
/// the target itself is counted here).
pub fn check(
    nodes: &[usvg::Node],
    ts: Transform,
    width: u32,
    height: u32,
    held: u64,
    budget: u64,
) -> Result<(), Refusal> {
    let target = [f64::from(width), f64::from(height)];
    let cx = Cx {
        live: held as f64 + area(target) * 4.0,
        layer: target,
        cap: target.map(|side| 5.0 * side),
        depth: 0,
        patterns: 0,
        images: 0,
        nest: 0,
    };
    let mut walk = Walk {
        budget: budget as f64,
        visited: 0,
        shared: HashMap::new(),
        clips: HashMap::new(),
        masks: HashMap::new(),
    };
    walk.nodes(nodes, ts, cx).map(|_| ())
}

impl Walk {
    fn need(&self, live: f64, what: impl FnOnce() -> String) -> Result<(), Refusal> {
        if live > self.budget {
            Err(memory(&what(), live, self.budget))
        } else {
            Ok(())
        }
    }
}

fn deeper(cx: Cx) -> Result<(), Refusal> {
    if cx.depth > MAX_DEPTH {
        return Err(limit("layers are nested too deeply", MAX_DEPTH));
    }
    Ok(())
}
