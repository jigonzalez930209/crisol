//! Exact intersections of a ray with the primitives.

use super::Rod;
use crate::math::Vec3;

impl Rod {
    /// The unit normal of the surface at `point`.
    pub fn normal(&self, point: Vec3) -> Vec3 {
        let axis = self.b - self.a;
        let length = axis.dot(axis);
        let t = if length > 0.0 {
            ((point - self.a).dot(axis) / length).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (point - self.a - axis * t).normalized()
    }
}

/// The distance to the nearest point of a capsule in front of the ray's origin.
pub(super) fn capsule_hit(origin: Vec3, direction: Vec3, rod: &Rod) -> Option<f64> {
    let axis = rod.b - rod.a;
    let from = origin - rod.a;
    let length = axis.dot(axis);
    if length > 0.0 {
        let along = axis.dot(direction);
        let start = axis.dot(from);
        let a = length - along * along;
        if a > 1.0e-12 {
            let b = length * direction.dot(from) - start * along;
            let c = length * from.dot(from) - start * start - rod.radius * rod.radius * length;
            let discriminant = b * b - a * c;
            if discriminant < 0.0 {
                return None;
            }
            let distance = (-b - discriminant.sqrt()) / a;
            let reach = start + distance * along;
            if reach > 0.0 && reach < length && distance > 1.0e-4 {
                return Some(distance);
            }
        }
    }
    let ball = |center: Vec3| {
        let offset = origin - center;
        let b = offset.dot(direction);
        let discriminant = b * b - offset.dot(offset) + rod.radius * rod.radius;
        let distance = -b - discriminant.max(0.0).sqrt();
        (discriminant >= 0.0 && distance > 1.0e-4).then_some(distance)
    };
    match (ball(rod.a), ball(rod.b)) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}

/// The distance to a triangle, from either side, and the weights of its corners there.
pub(super) fn triangle_hit(origin: Vec3, direction: Vec3, points: &[Vec3; 3]) -> Option<(f64, [f64; 3])> {
    let [a, b, c] = *points;
    let (ab, ac) = (b - a, c - a);
    let p = direction.cross(ac);
    let determinant = ab.dot(p);
    if determinant.abs() < 1.0e-14 {
        return None;
    }
    let from = origin - a;
    let v = from.dot(p) / determinant;
    let q = from.cross(ab);
    let w = direction.dot(q) / determinant;
    let distance = ac.dot(q) / determinant;
    (v >= 0.0 && w >= 0.0 && v + w <= 1.0 && distance > 1.0e-4).then_some((distance, [1.0 - v - w, v, w]))
}
