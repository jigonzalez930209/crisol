//! What a filter allocates.

use usvg::Transform;
use usvg::filtra_types::{Input, Primitive};

use super::*;

/// The transform a group with a filter is drawn at, without the rotation and the skew of `ts`,
/// and the clamp of its layer: the box around `cap` with those undone. `None` where resvg draws
/// nothing.
pub(super) fn unturned(ts: Transform, cap: [f64; 2]) -> Option<(Transform, [f64; 2])> {
    let (sx, sy) = (ts.sx.hypot(ts.ky), ts.kx.hypot(ts.sy));
    let rest = Transform::from_row(ts.sx / sx, ts.ky / sx, ts.kx / sy, ts.sy / sy, 0.0, 0.0);
    let undo = rest.invert()?;
    // The box is rounded out to whole pixels.
    let side = |a: f32, b: f32| px(f64::from(a.abs()) * cap[0] + f64::from(b.abs()) * cap[1] + 2.0);
    Some((undo.pre_concat(ts), [side(undo.sx, undo.kx), side(undo.ky, undo.sy)]))
}

/// The most images of a filter alive at once, besides the source.
///
/// A result is kept from its primitive to the last one that reads it, with a copy of it in the
/// other color space. `SourceGraphic` in linear RGB, and `SourceAlpha` in both spaces, are
/// counted for the whole filter.
fn images(filter: &usvg::filter::Filter) -> usize {
    let nodes = filter.nodes();
    let mut last_read: Vec<usize> = (0..nodes.len()).collect();
    for (reader, node) in nodes.iter().enumerate() {
        for input in &node.inputs {
            if let Input::Result(index) = *input
                && let Some(last) = last_read.get_mut(index)
            {
                *last = reader;
            }
        }
    }
    let most = (0..nodes.len())
        .map(|at| {
            let kept = last_read.iter().take(at + 1).filter(|last| **last >= at).count();
            // A shadow is blurred, colored and moved in images of its own.
            let shadow = nodes
                .get(at)
                .is_some_and(|node| matches!(node.primitive, Primitive::DropShadow(_)));
            2 * kept + if shadow { 3 } else { 0 }
        })
        .max()
        .unwrap_or(0);
    most + 3
}

/// Bytes a primitive works on beside its inputs and its result, for a layer of `width` × `height`.
fn scratch(primitive: &Primitive<usvg::Group>, [width, height]: [f64; 2]) -> f64 {
    // A few rows and columns, which any primitive may use.
    let lines = 128.0 * (width + height + 64.0);
    lines
        + match primitive {
            // Two images of half the size at most, each with 32 pixels of padding at both ends of a
            // row and the pixels around it that the blur reaches.
            Primitive::GaussianBlur(_) | Primitive::DropShadow(_) => 4.0 * (width + 256.0) * (height + 64.0),
            // The columns, and the rows of a window in a vector that grows.
            Primitive::Morphology(_) => 4.0 * 4.0 * width * height,
            // Four channels of `f32` for every row of the matrix.
            Primitive::ConvolveMatrix(matrix) => {
                16.0 * f64::from(matrix.order_y) * (width + f64::from(matrix.order_x) + 16.0)
            }
            _ => 0.0,
        }
}

impl Walk {
    /// A filter works on images no larger than `layer`, the size of the group it filters.
    pub(super) fn filter(
        &mut self,
        f: &usvg::filter::Filter,
        ts: Transform,
        cx: Cx,
        layer: [f64; 2],
    ) -> Result<Profile, Refusal> {
        let nodes = f.nodes();
        if nodes.len() > MAX_PRIMITIVES {
            return Err(limit("a filter has too many primitives", MAX_PRIMITIVES));
        }
        let own = area(layer);
        // One more image: a buffer that is too small is replaced while it is still held.
        let held = own * 4.0 * (images(f) + 2) as f64;
        let most = nodes
            .iter()
            .map(|node| px(scratch(&node.primitive, layer)))
            .fold(0.0, f64::max);
        let extra = held + most;
        self.need(cx.live + extra, || {
            format!(
                "a filter with {} primitives over a layer of {} px",
                nodes.len(),
                own.min(1e18) as u64
            )
        })?;
        let mut profile = Profile {
            extra,
            ..Profile::default()
        };
        for node in nodes {
            if let Primitive::Image(root) = &node.primitive {
                // What an feImage draws sees the results kept so far.
                let (sx, sy) = ts.get_scale();
                let scaled = Transform::from_scale(sx, sy);
                let nested = Cx {
                    live: cx.live + held,
                    layer,
                    cap: layer,
                    depth: cx.depth + 1,
                    nest: cx.nest + 1,
                    ..cx
                };
                deeper(nested)?;
                let inside = self.shared(key(std::ptr::from_ref(root) as usize, scaled, nested), nested, |w| {
                    w.nodes(root.children(), scaled, nested)
                })?;
                profile = profile.max(inside.under(held, [1, 0, 0, 1]));
            }
        }
        Ok(profile)
    }
}
