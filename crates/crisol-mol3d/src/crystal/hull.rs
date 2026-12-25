//! The convex hull of a coordination shell, face by face.

use std::collections::BTreeSet;

use crate::math::Vec3;

/// Points this close to the plane of a face, in Angstrom, belong to it.
const COPLANAR: f64 = 0.02;

/// Triangles and outer edges of the faces of a hull.
#[derive(Debug, Default)]
pub(super) struct Hull {
    /// Triangles, counter-clockwise from outside.
    pub triangles: Vec<[usize; 3]>,
    /// Edges between two different faces, as sorted index pairs.
    pub edges: BTreeSet<(usize, usize)>,
}

/// The hull of `points`. A face with more than three corners is split into triangles, and
/// the diagonals are not edges. Points in one plane give that polygon, seen from `viewer`
/// or, when it lies in the plane too, from above.
pub(super) fn convex_hull(points: &[Vec3], viewer: Vec3) -> Hull {
    let mut hull = Hull::default();
    let mut faces = BTreeSet::<Vec<usize>>::new();
    let count = points.len();
    for i in 0..count {
        for j in (i + 1)..count {
            for k in (j + 1)..count {
                let normal = (points[j] - points[i]).cross(points[k] - points[i]);
                if normal.length() <= 1.0e-6 {
                    continue;
                }
                let normal = normal.normalized();
                let sides = points
                    .iter()
                    .map(|point| normal.dot(*point - points[i]))
                    .collect::<Vec<_>>();
                let above = sides.iter().any(|side| *side > COPLANAR);
                let below = sides.iter().any(|side| *side < -COPLANAR);
                if above && below {
                    continue;
                }
                let flat = !above && !below;
                let inward = above || (flat && normal.dot(points[i] - viewer) < 0.0);
                let outward = if inward { -normal } else { normal };
                let members = (0..count)
                    .filter(|index| sides[*index].abs() <= COPLANAR)
                    .collect::<Vec<_>>();
                if !faces.insert(members.clone()) {
                    continue;
                }
                let polygon = outline(points, &members, outward);
                for index in 1..polygon.len().saturating_sub(1) {
                    hull.triangles.push([polygon[0], polygon[index], polygon[index + 1]]);
                }
                for (index, a) in polygon.iter().enumerate() {
                    let b = polygon[(index + 1) % polygon.len()];
                    hull.edges.insert((*a.min(&b), *a.max(&b)));
                }
            }
        }
    }
    hull
}

/// The corners of the convex polygon around `members`, counter-clockwise about `normal`.
fn outline(points: &[Vec3], members: &[usize], normal: Vec3) -> Vec<usize> {
    let (u, v) = plane_axes(normal);
    let mut flat = members
        .iter()
        .map(|index| (points[*index].dot(u), points[*index].dot(v), *index))
        .collect::<Vec<_>>();
    flat.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    // Andrew's monotone chain: the lower side, then the upper one.
    let chain = |points: &mut dyn Iterator<Item = &(f64, f64, usize)>| {
        let mut side = Vec::<(f64, f64, usize)>::new();
        for point in points {
            while let [.., a, b] = side.as_slice()
                && (b.0 - a.0) * (point.1 - a.1) - (b.1 - a.1) * (point.0 - a.0) <= 1.0e-9
            {
                side.pop();
            }
            side.push(*point);
        }
        side.pop();
        side
    };
    let mut polygon = chain(&mut flat.iter());
    polygon.extend(chain(&mut flat.iter().rev()));
    polygon.into_iter().map(|(_, _, index)| index).collect()
}

/// Two unit vectors that span the plane across `normal`, with `u × v = normal`.
pub(super) fn plane_axes(normal: Vec3) -> (Vec3, Vec3) {
    let reference = if normal.x.abs() < 0.9 {
        Vec3::new(1.0, 0.0, 0.0)
    } else {
        Vec3::new(0.0, 1.0, 0.0)
    };
    let u = (reference - normal * reference.dot(normal)).normalized();
    (u, normal.cross(u))
}
