//! Turning branches away from each other.

use super::{BOND_LENGTH, Graph, Point, cross, distance};

/// Components larger than this are left as they grew: every trial costs their square.
const MOST_ATOMS: usize = 300;

/// Mirror or turn the branches of a component until no atom or bond lies over another, or
/// nothing helps.
///
/// Only bonds that are in no ring and not double are touched, so rings keep their shape
/// and double bonds their cis or trans.
pub(super) fn separate(graph: &Graph, component: &[usize], points: &mut [Point]) {
    if component.len() > MOST_ATOMS || component.len() < 4 {
        return;
    }
    let bonds = graph
        .bonds
        .iter()
        .filter(|(a, _, _)| component.binary_search(a).is_ok())
        .map(|(a, b, _)| (*a, *b))
        .collect::<Vec<_>>();
    let mut cost = clash(component, &bonds, points);
    if cost == 0.0 {
        return;
    }
    let branches = graph
        .bonds
        .iter()
        .filter(|(a, _, turns)| *turns && component.binary_search(a).is_ok())
        .filter_map(|(a, b, _)| {
            let far = branch(graph, *a, *b)?;
            // Move the lighter end.
            if far.len() * 2 <= component.len() {
                Some((*a, *b, far))
            } else {
                Some((*b, *a, branch(graph, *b, *a)?))
            }
        })
        .collect::<Vec<_>>();
    // Mirroring keeps every angle; turning a branch out of its place is the last resort.
    for step in (0..12).map(|step| 15.0 * f64::from(step)) {
        for _ in 0..4 {
            let mut improved = false;
            for (from, to, moving) in &branches {
                let kept = moving.iter().map(|atom| points[*atom]).collect::<Vec<_>>();
                for angle in [step.to_radians(), -step.to_radians()] {
                    if step == 0.0 {
                        mirror(points[*from], points[*to], moving, points);
                    } else {
                        turn(points[*from], angle, moving, points);
                    }
                    let trial = clash(component, &bonds, points);
                    if trial < cost - 1e-6 {
                        cost = trial;
                        improved = true;
                        break;
                    }
                    for (atom, point) in moving.iter().zip(&kept) {
                        points[*atom] = *point;
                    }
                }
                if cost == 0.0 {
                    return;
                }
            }
            if !improved {
                break;
            }
        }
    }
}

/// The atoms on the `to` side of a bond, or `None` when it is in a ring.
fn branch(graph: &Graph, from: usize, to: usize) -> Option<Vec<usize>> {
    let mut atoms = vec![to];
    let mut seen = std::collections::HashSet::from([to]);
    let mut at = 0;
    while let Some(atom) = atoms.get(at).copied() {
        at += 1;
        for next in &graph.around[atom] {
            if *next == from {
                if atom != to {
                    return None;
                }
            } else if seen.insert(*next) {
                atoms.push(*next);
            }
        }
    }
    Some(atoms)
}

/// Zero when every atom has room, and more the closer they are.
fn clash(component: &[usize], bonds: &[(usize, usize)], points: &[Point]) -> f64 {
    let least = 0.7 * BOND_LENGTH;
    let mut cost = 0.0;
    for (index, a) in component.iter().enumerate() {
        for b in &component[index + 1..] {
            let apart = distance(points[*a], points[*b]);
            if apart < least {
                cost += 1.0 + 4.0 * (1.0 - apart / least);
            }
        }
    }
    for (index, (a, b)) in bonds.iter().enumerate() {
        for (c, d) in &bonds[index + 1..] {
            let joined = a == c || a == d || b == c || b == d;
            if !joined && cross(points[*a], points[*b], points[*c], points[*d]) {
                cost += 1.0;
            }
        }
    }
    cost
}

fn mirror(origin: Point, end: Point, moving: &[usize], points: &mut [Point]) {
    let length = distance(origin, end).max(1e-9);
    let axis = [(end[0] - origin[0]) / length, (end[1] - origin[1]) / length];
    for atom in moving {
        let arm = [points[*atom][0] - origin[0], points[*atom][1] - origin[1]];
        let along = 2.0 * (arm[0] * axis[0] + arm[1] * axis[1]);
        points[*atom] = [
            origin[0] + along * axis[0] - arm[0],
            origin[1] + along * axis[1] - arm[1],
        ];
    }
}

fn turn(origin: Point, angle: f64, moving: &[usize], points: &mut [Point]) {
    let (sine, cosine) = angle.sin_cos();
    for atom in moving {
        let [x, y] = [points[*atom][0] - origin[0], points[*atom][1] - origin[1]];
        points[*atom] = [origin[0] + x * cosine - y * sine, origin[1] + x * sine + y * cosine];
    }
}
