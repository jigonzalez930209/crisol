//! Lattice planes.

use crisol_chem_core::UnitCell;

use super::CellAxes;
use super::hull::plane_axes;
use crate::math::Vec3;

/// The `(hkl)` plane nearest the origin: its reciprocal vector and the value of
/// `h·x + k·y + l·z` on it.
///
/// The plane cuts the axes at `a/h`, `b/k`, and `c/l`. A negative index is measured from
/// the far end of its axis, as in textbooks, so the plane always crosses the cell.
fn plane(axes: &CellAxes, indices: [i32; 3]) -> Option<(Vec3, f64)> {
    let [h, k, l] = indices.map(f64::from);
    let normal = axes.reciprocal[0] * h + axes.reciprocal[1] * k + axes.reciprocal[2] * l;
    (normal.length() > 1.0e-9).then(|| (normal, 1.0 + h.min(0.0) + k.min(0.0) + l.min(0.0)))
}

/// The four corners of a square on the `(hkl)` plane, larger than the cell.
///
/// [`miller_polygon`] gives the part of the plane inside the cell.
pub fn miller_plane(cell: UnitCell, h: i32, k: i32, l: i32) -> Option<[Vec3; 4]> {
    let axes = CellAxes::new(cell);
    let (normal, value) = plane(&axes, [h, k, l])?;
    let center = (axes.a + axes.b + axes.c) * 0.5;
    let center = center + normal * ((value - normal.dot(center)) / normal.dot(normal));
    let (u, v) = plane_axes(normal.normalized());
    let size = axes.a.length().max(axes.b.length()).max(axes.c.length()) * 0.75;
    Some([
        center - u * size - v * size,
        center + u * size - v * size,
        center + u * size + v * size,
        center - u * size + v * size,
    ])
}

/// The `(hkl)` plane inside the cell: a polygon of three to six corners, in order, or
/// empty for `(000)`.
pub fn miller_polygon(cell: UnitCell, h: i32, k: i32, l: i32) -> Vec<Vec3> {
    let axes = CellAxes::new(cell);
    let Some((normal, value)) = plane(&axes, [h, k, l]) else {
        return Vec::new();
    };
    let corner = |index: usize| {
        let on = |bit: usize| if index & bit == 0 { 0.0 } else { 1.0 };
        axes.a * on(1) + axes.b * on(2) + axes.c * on(4)
    };
    let mut points = Vec::<Vec3>::new();
    for start in 0..8 {
        for bit in [1, 2, 4] {
            if start & bit != 0 {
                continue;
            }
            let (from, to) = (corner(start), corner(start | bit));
            let (low, high) = (normal.dot(from) - value, normal.dot(to) - value);
            // An edge in the plane adds its two ends through the edges that meet it.
            if (low - high).abs() <= 1.0e-9 || low * high > 1.0e-12 {
                continue;
            }
            let point = from.lerp(to, (low / (low - high)).clamp(0.0, 1.0));
            if !points.iter().any(|other| (*other - point).length() < 1.0e-6) {
                points.push(point);
            }
        }
    }
    if points.len() < 3 {
        return Vec::new();
    }
    let center = points.iter().fold(Vec3::ZERO, |sum, point| sum + *point) * (1.0 / points.len() as f64);
    let (u, v) = plane_axes(normal.normalized());
    let angle = |point: &Vec3| (*point - center).dot(v).atan2((*point - center).dot(u));
    points.sort_by(|a, b| angle(a).total_cmp(&angle(b)));
    points
}
