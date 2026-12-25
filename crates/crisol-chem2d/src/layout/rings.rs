//! The shape of each ring system: regular polygons side by side where that closes, and a
//! relaxed cage where it does not.

use super::bend::{System, Torsion};
use super::{BOND_LENGTH, Graph, Point, Side, angle_to, centroid, cross, distance, nearest, polar};
use crate::document::Molecule2D;

/// The ring systems of a molecule, each already drawn around the origin.
pub(super) struct Systems {
    /// The atoms of each system with their places.
    pub shapes: Vec<Vec<(usize, Point)>>,
    /// The system of each atom.
    pub of_atom: Vec<Option<usize>>,
    /// Two neighbours of an atom with the inside of a ring between them.
    corners: std::collections::HashSet<(usize, usize, usize)>,
}

impl Systems {
    pub fn of(molecule: &Molecule2D, graph: &Graph, sides: &[Side]) -> Self {
        let index = molecule
            .atoms
            .iter()
            .enumerate()
            .map(|(index, atom)| (atom.id, index))
            .collect::<std::collections::HashMap<_, _>>();
        let mut groups = Vec::<Vec<Vec<usize>>>::new();
        let mut corners = std::collections::HashSet::new();
        for ring in molecule.rings() {
            let ring = ring
                .atoms
                .iter()
                .filter_map(|atom| index.get(atom).copied())
                .collect::<Vec<_>>();
            if ring.len() < 3 {
                continue;
            }
            for (at, atom) in ring.iter().enumerate() {
                let (a, b) = (ring[(at + 1) % ring.len()], ring[(at + ring.len() - 1) % ring.len()]);
                corners.insert((*atom, a.min(b), a.max(b)));
            }
            // Rings that share an atom with this one join its system.
            let (touching, apart): (Vec<_>, Vec<_>) = groups
                .into_iter()
                .partition(|group| group.iter().flatten().any(|atom| ring.contains(atom)));
            groups = apart;
            let mut joined = touching.into_iter().flatten().collect::<Vec<_>>();
            joined.push(ring);
            groups.push(joined);
        }
        let sides = sides
            .iter()
            .filter_map(|side| {
                let [near, a, b, far] = [side.near, side.a, side.b, side.far].map(|id| index.get(&id).copied());
                Some(Torsion {
                    near: near?,
                    a: a?,
                    b: b?,
                    far: far?,
                    together: side.together,
                })
            })
            .collect::<Vec<_>>();
        let mut of_atom = vec![None; graph.len()];
        let mut shapes = Vec::with_capacity(groups.len());
        for (system, rings) in groups.iter().enumerate() {
            for atom in rings.iter().flatten() {
                of_atom[*atom] = Some(system);
            }
            let (shape, bent) = shape(graph, rings, &sides);
            if bent {
                let places = shape.iter().copied().collect::<std::collections::HashMap<_, _>>();
                corners.retain(|(atom, a, b)| {
                    let ring = rings
                        .iter()
                        .find(|ring| [atom, a, b].iter().all(|id| ring.contains(id)));
                    ring.is_none_or(|ring| !points_inward(ring, *atom, &places))
                });
            }
            shapes.push(shape);
        }
        Self {
            shapes,
            of_atom,
            corners,
        }
    }

    /// Where the widest angle at `atom` without a bond starts, and how wide it is, given
    /// the directions of its neighbours. The inside of a ring counts only when there is no
    /// room outside.
    pub fn widest_gap(&self, atom: usize, taken: &[(usize, f64)]) -> (f64, f64) {
        let mut sorted = taken
            .iter()
            .map(|(other, angle)| (*other, angle.rem_euclid(std::f64::consts::TAU)))
            .collect::<Vec<_>>();
        sorted.sort_by(|a, b| a.1.total_cmp(&b.1));
        let mut best = (0.0, 0.0);
        let mut best_outside = false;
        for (index, (a, from)) in sorted.iter().enumerate() {
            let (b, next) = sorted
                .get(index + 1)
                .copied()
                .unwrap_or((sorted[0].0, sorted[0].1 + std::f64::consts::TAU));
            let width = next - from;
            let inside = sorted.len() > 2 && self.corners.contains(&(atom, *a.min(&b), *a.max(&b)));
            let outside = !inside && width > 0.35 * std::f64::consts::PI;
            if (outside, width) > (best_outside, best.1 + 1e-9) {
                best = (*from, width);
                best_outside = outside;
            }
        }
        best
    }

    /// Place `system` with its atom `entry` at `spot`, reached along `direction`, and
    /// return the atoms placed.
    pub fn attach(
        &self,
        graph: &Graph,
        system: usize,
        entry: usize,
        spot: Point,
        direction: f64,
        points: &mut [Option<Point>],
    ) -> Vec<usize> {
        let shape = &self.shapes[system];
        let place = |atom: usize| shape.iter().find(|(other, _)| *other == atom).map(|(_, point)| *point);
        let own = place(entry).unwrap_or([0.0, 0.0]);
        let inside = graph.around[entry]
            .iter()
            .filter_map(|next| Some((*next, angle_to(own, place(*next)?))))
            .collect::<Vec<_>>();
        let outside = graph.around[entry].len() - inside.len();
        let (from, width) = self.widest_gap(entry, &inside);
        let mut best = None::<(f64, Vec<(usize, Point)>)>;
        for mirror in [1.0, -1.0] {
            // The bond that comes in takes the first of the free places around the atom.
            let slot = if mirror > 0.0 { 1.0 } else { outside as f64 };
            let back = from + width * slot / (outside + 1) as f64;
            let turn = direction + std::f64::consts::PI - mirror * back;
            let (sine, cosine) = turn.sin_cos();
            let placed = shape
                .iter()
                .map(|(atom, point)| {
                    let [x, y] = [point[0] - own[0], mirror * (point[1] - own[1])];
                    let at = [spot[0] + x * cosine - y * sine, spot[1] + x * sine + y * cosine];
                    (*atom, at)
                })
                .collect::<Vec<_>>();
            let room = placed
                .iter()
                .map(|(_, point)| nearest(points, usize::MAX, *point))
                .fold(f64::INFINITY, f64::min);
            if best.as_ref().is_none_or(|(most, _)| room > most + 1e-6) {
                best = Some((room, placed));
            }
        }
        let placed = best.map(|(_, placed)| placed).unwrap_or_default();
        for (atom, point) in &placed {
            points[*atom] = Some(*point);
        }
        placed.into_iter().map(|(atom, _)| atom).collect()
    }
}

/// Whether the inside of `ring` is the wide side of the corner at `atom`.
fn points_inward(ring: &[usize], atom: usize, places: &std::collections::HashMap<usize, Point>) -> bool {
    let count = ring.len();
    let corner = |at: usize| {
        let [a, b, c] = [at + count - 1, at, at + 1].map(|at| places.get(&ring[at % count]).copied());
        let ([ax, ay], [bx, by], [cx, cy]) = (a?, b?, c?);
        Some((bx - ax) * (cy - by) - (by - ay) * (cx - bx))
    };
    let area = (0..count)
        .filter_map(|at| {
            let ([ax, ay], [bx, by]) = (*places.get(&ring[at])?, *places.get(&ring[(at + 1) % count])?);
            Some(ax * by - ay * bx)
        })
        .sum::<f64>();
    let turn = ring.iter().position(|other| *other == atom).and_then(corner);
    turn.is_some_and(|turn| turn * area < 0.0)
}

/// The double bonds between `atoms` as seen from their neighbours among them.
fn torsions(graph: &Graph, atoms: &[usize], sides: &[Torsion]) -> Vec<Torsion> {
    let own = |atom: usize| atoms.binary_search(&atom).ok();
    // A neighbour out of the system lies opposite to the one in it.
    let within = |end: usize, other: usize, named: usize| match own(named) {
        Some(named) => Some((named, false)),
        None => {
            let mut around = graph.around[end].iter().filter(|next| **next != other);
            around.find_map(|next| own(*next)).map(|next| (next, true))
        }
    };
    sides
        .iter()
        .filter_map(|side| {
            let (near, near_turned) = within(side.a, side.b, side.near)?;
            let (far, far_turned) = within(side.b, side.a, side.far)?;
            Some(Torsion {
                near,
                a: own(side.a)?,
                b: own(side.b)?,
                far,
                together: side.together == (near_turned == far_turned),
            })
        })
        .collect()
}

/// The places of the atoms of `rings`, and whether an atom had to point into its ring.
fn shape(graph: &Graph, rings: &[Vec<usize>], sides: &[Torsion]) -> (Vec<(usize, Point)>, bool) {
    let mut atoms = rings.iter().flatten().copied().collect::<Vec<_>>();
    atoms.sort_unstable();
    atoms.dedup();
    let mut points = vec![None; graph.len()];
    let tiled = tile(rings, &mut points);
    let bonds = graph
        .bonds
        .iter()
        .filter_map(|(a, b, _)| Some((atoms.binary_search(a).ok()?, atoms.binary_search(b).ok()?)))
        .collect::<Vec<_>>();
    let mut shape = atoms
        .iter()
        .map(|atom| points[*atom].unwrap_or([0.0, 0.0]))
        .collect::<Vec<_>>();
    let rings = rings
        .iter()
        .map(|ring| ring.iter().filter_map(|atom| atoms.binary_search(atom).ok()).collect())
        .collect::<Vec<Vec<usize>>>();
    if !tiled || !is_regular(&shape, &bonds) {
        shape = open_cage(&shape, &bonds, &rings);
        straighten(&mut shape, &bonds);
    }
    let inside = neighbours(atoms.len(), &bonds);
    let system = System {
        bonds: &bonds,
        rings: &rings,
        torsions: &torsions(graph, &atoms, sides),
        branched: &atoms
            .iter()
            .zip(&inside)
            .map(|(atom, inside)| graph.around[*atom].len() > inside.len())
            .collect::<Vec<_>>(),
    };
    let bent = system.bend(&shape);
    let is_bent = bent.is_some();
    if let Some(bent) = bent {
        shape = bent;
        straighten(&mut shape, &bonds);
    }
    let every = (0..shape.len()).collect::<Vec<_>>();
    let center = centroid(&every, &shape);
    let placed = atoms
        .into_iter()
        .zip(shape)
        .map(|(atom, point)| (atom, [point[0] - center[0], point[1] - center[1]]))
        .collect();
    (placed, is_bent)
}

/// Turn a shape so that its bonds run along multiples of 30° as well as they can.
fn straighten(shape: &mut [Point], bonds: &[(usize, usize)]) {
    let (sine, cosine) = bonds.iter().fold((0.0, 0.0), |(sine, cosine), (a, b)| {
        let angle = 12.0 * angle_to(shape[*a], shape[*b]);
        (sine + angle.sin(), cosine + angle.cos())
    });
    let (sine, cosine) = (-f64::atan2(sine, cosine) / 12.0).sin_cos();
    for point in shape {
        *point = [point[0] * cosine - point[1] * sine, point[0] * sine + point[1] * cosine];
    }
}

/// Lay the rings as regular polygons, each on an edge or an atom of those before it.
/// `false` when a ring could not be placed.
fn tile(rings: &[Vec<usize>], points: &mut [Option<Point>]) -> bool {
    let mut pending = (0..rings.len()).collect::<Vec<_>>();
    // Start from the ring with the most neighbours: the others then fit around it.
    let shared = |ring: usize| {
        let touching = |other: &&Vec<usize>| other.iter().filter(|atom| rings[ring].contains(atom)).count() == 2;
        rings.iter().filter(touching).count()
    };
    pending.sort_by_key(|ring| (std::cmp::Reverse((shared(*ring), rings[*ring].len())), *ring));
    let first = &rings[pending.remove(0)];
    let radius = polygon_radius(first.len());
    for (step, atom) in first.iter().enumerate() {
        let angle = std::f64::consts::FRAC_PI_2 + std::f64::consts::TAU * step as f64 / first.len() as f64;
        points[*atom] = Some(polar([0.0, 0.0], radius, angle));
    }
    while !pending.is_empty() {
        let edge = |ring: usize| {
            let ring = &rings[ring];
            (0..ring.len()).find(|at| points[ring[*at]].is_some() && points[ring[(at + 1) % ring.len()]].is_some())
        };
        let corner = |ring: usize| rings[ring].iter().position(|atom| points[*atom].is_some());
        if let Some((slot, at)) = pending
            .iter()
            .enumerate()
            .find_map(|(slot, ring)| Some((slot, edge(*ring)?)))
        {
            on_edge(&rings[pending.remove(slot)], at, points);
        } else if let Some((slot, at)) = pending
            .iter()
            .enumerate()
            .find_map(|(slot, ring)| Some((slot, corner(*ring)?)))
        {
            on_corner(rings, pending.remove(slot), at, points);
        } else {
            return false;
        }
    }
    true
}

fn on_edge(ring: &[usize], at: usize, points: &mut [Option<Point>]) {
    let count = ring.len();
    let (Some(a), Some(b)) = (points[ring[at]], points[ring[(at + 1) % count]]) else {
        return;
    };
    let middle = [f64::midpoint(a[0], b[0]), f64::midpoint(a[1], b[1])];
    let half = std::f64::consts::PI / count as f64;
    let apothem = distance(a, b) / (2.0 * half.tan());
    let normal = angle_to(a, b) + std::f64::consts::FRAC_PI_2;
    // The side away from the atoms already there.
    let room = |sign: f64| {
        let center = polar(middle, sign * apothem, normal);
        points
            .iter()
            .enumerate()
            .filter(|(atom, _)| !ring.contains(atom))
            .filter_map(|(_, point)| *point)
            .map(|point| distance(point, center))
            .fold(f64::INFINITY, f64::min)
    };
    let sign = if room(-1.0) > room(1.0) + 1e-9 { -1.0 } else { 1.0 };
    let center = polar(middle, sign * apothem, normal);
    let radius = distance(a, center);
    let start = angle_to(center, a);
    for step in 2..count {
        let atom = ring[(at + step) % count];
        if points[atom].is_none() {
            points[atom] = Some(polar(center, radius, start + sign * 2.0 * half * step as f64));
        }
    }
}

/// A spiro ring opposite to the ring that already has its shared atom.
fn on_corner(rings: &[Vec<usize>], ring: usize, at: usize, points: &mut [Option<Point>]) {
    let ring = &rings[ring];
    let shared = ring[at];
    let Some(point) = points[shared] else {
        return;
    };
    let taken = rings
        .iter()
        .filter_map(|other| {
            let at = other.iter().position(|atom| *atom == shared)?;
            Some([
                other[(at + 1) % other.len()],
                other[(at + other.len() - 1) % other.len()],
            ])
        })
        .flatten()
        .filter_map(|atom| points[atom])
        .map(|other| angle_to(point, other))
        .collect::<Vec<_>>();
    // Away from the ring that is there.
    let away = taken
        .iter()
        .fold([0.0, 0.0], |sum, angle| [sum[0] - angle.cos(), sum[1] - angle.sin()]);
    let direction = away[1].atan2(away[0]);
    let radius = polygon_radius(ring.len());
    let center = polar(point, radius, direction);
    for step in 1..ring.len() {
        let atom = ring[(at + step) % ring.len()];
        let angle = direction + std::f64::consts::PI + std::f64::consts::TAU * step as f64 / ring.len() as f64;
        if points[atom].is_none() {
            points[atom] = Some(polar(center, radius, angle));
        }
    }
}

pub(super) fn polygon_radius(count: usize) -> f64 {
    BOND_LENGTH / (2.0 * (std::f64::consts::PI / count.max(3) as f64).sin())
}

/// Whether the tiles closed: bonds of one length, and no atom or bond over another.
fn is_regular(points: &[Point], bonds: &[(usize, usize)]) -> bool {
    bonds
        .iter()
        .all(|(a, b)| (distance(points[*a], points[*b]) - BOND_LENGTH).abs() < 0.05 * BOND_LENGTH)
        && tangle(points, bonds) == 0.0
}

/// How hard a drawing is to read: crossed bonds, and atoms too close together.
pub(super) fn tangle(points: &[Point], bonds: &[(usize, usize)]) -> f64 {
    let mut cost = 0.0;
    for (index, (a, b)) in bonds.iter().enumerate() {
        for (c, d) in &bonds[index + 1..] {
            let joined = a == c || a == d || b == c || b == d;
            if !joined && cross(points[*a], points[*b], points[*c], points[*d]) {
                cost += 1.0;
            }
        }
    }
    let least = 0.6 * BOND_LENGTH;
    for (index, a) in points.iter().enumerate() {
        for b in &points[index + 1..] {
            let apart = distance(*a, *b);
            if apart < least {
                cost += 2.0 + 4.0 * (1.0 - apart / least);
            }
        }
    }
    cost
}

/// How many atoms sit on a bond that is not theirs.
pub(super) fn hidden(points: &[Point], bonds: &[(usize, usize)]) -> f64 {
    let mut cost = 0.0;
    for (atom, point) in points.iter().enumerate() {
        for (a, b) in bonds.iter().filter(|(a, b)| *a != atom && *b != atom) {
            let (from, to) = (points[*a], points[*b]);
            let length = distance(from, to).max(1e-6);
            let axis = [(to[0] - from[0]) / length, (to[1] - from[1]) / length];
            let arm = [point[0] - from[0], point[1] - from[1]];
            let along = (arm[0] * axis[0] + arm[1] * axis[1]).clamp(0.0, length);
            let apart = distance(*point, polar(from, along, angle_to(from, to))) / BOND_LENGTH;
            cost += 4.0 * (0.25 - apart).max(0.0);
        }
    }
    cost
}

/// Draw a system that regular polygons do not tile, such as norbornane or cubane.
///
/// Atoms are pulled to the distances their graph asks for (stress majorization) from a few
/// fixed starting points, bonds are then evened out, and the clearest result is kept.
fn open_cage(tiled: &[Point], bonds: &[(usize, usize)], rings: &[Vec<usize>]) -> Vec<Point> {
    let count = tiled.len();
    let wanted = ideal_distances(count, bonds, rings);
    let around = neighbours(count, bonds);
    // Pairs with one atom between them.
    let mut spans = around
        .iter()
        .flat_map(|next| next.iter().flat_map(move |a| next.iter().map(move |b| (*a, *b))))
        .filter(|(a, b)| a < b && !around[*a].contains(b))
        .collect::<Vec<_>>();
    spans.sort_unstable();
    spans.dedup();
    let attempts = (200_000 / (count * count)).clamp(2, 40);
    let mut seed = 0x2545_f491_u32;
    let mut random = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        f64::from(seed) / f64::from(u32::MAX) - 0.5
    };
    let mut best = None::<(f64, Vec<Point>)>;
    for attempt in 0..attempts {
        let spread = BOND_LENGTH * (count as f64).sqrt();
        let jitter = if attempt == 0 { 0.05 } else { 2.0 * spread };
        let mut points = tiled
            .iter()
            .map(|point| {
                let base = if attempt == 0 { *point } else { [0.0, 0.0] };
                [base[0] + jitter * random(), base[1] + jitter * random()]
            })
            .collect::<Vec<_>>();
        majorize(&mut points, &wanted);
        even_out(&mut points, bonds, &spans);
        let uneven = bonds
            .iter()
            .map(|(a, b)| (distance(points[*a], points[*b]) / BOND_LENGTH - 1.0).powi(2))
            .sum::<f64>();
        // Between equally clear drawings, the one closest to the ideal shape.
        let strain = (0..count)
            .flat_map(|a| (0..a).map(move |b| (a, b)))
            .map(|(a, b)| (distance(points[a], points[b]) / wanted[a][b] - 1.0).powi(2))
            .sum::<f64>()
            / count as f64;
        let cost = tangle(&points, bonds) + hidden(&points, bonds) + 20.0 * uneven + strain;
        if best.as_ref().is_none_or(|(least, _)| cost < least - 1e-9) {
            best = Some((cost, points));
        }
    }
    best.map(|(_, points)| points).unwrap_or_default()
}

pub(super) fn neighbours(count: usize, bonds: &[(usize, usize)]) -> Vec<Vec<usize>> {
    let mut around = vec![Vec::new(); count];
    for (a, b) in bonds {
        around[*a].push(*b);
        around[*b].push(*a);
    }
    around
}

fn ideal_distances(count: usize, bonds: &[(usize, usize)], rings: &[Vec<usize>]) -> Vec<Vec<f64>> {
    let around = neighbours(count, bonds);
    let mut wanted = vec![vec![0.0; count]; count];
    for (start, row) in wanted.iter_mut().enumerate() {
        let mut steps = vec![usize::MAX; count];
        steps[start] = 0;
        let mut order = vec![start];
        let mut at = 0;
        while let Some(atom) = order.get(at).copied() {
            at += 1;
            for next in &around[atom] {
                if steps[*next] == usize::MAX {
                    steps[*next] = steps[atom] + 1;
                    order.push(*next);
                }
            }
        }
        for (atom, value) in row.iter_mut().enumerate() {
            *value = BOND_LENGTH
                * match steps[atom] {
                    0 | 1 => 1.0,
                    2 => 1.73,
                    steps => 0.87 * steps as f64,
                };
        }
    }
    // Inside a ring, the distances of its regular polygon.
    let mut sized = rings.iter().collect::<Vec<_>>();
    sized.sort_by_key(|ring| std::cmp::Reverse(ring.len()));
    for ring in sized {
        let diameter = 2.0 * polygon_radius(ring.len());
        for (i, a) in ring.iter().enumerate() {
            for (j, b) in ring.iter().enumerate().filter(|(j, _)| *j != i) {
                let steps = i.abs_diff(j) as f64;
                wanted[*a][*b] = diameter * (std::f64::consts::PI * steps / ring.len() as f64).sin();
            }
        }
    }
    wanted
}

fn majorize(points: &mut [Point], wanted: &[Vec<f64>]) {
    for _ in 0..200 {
        let mut moved = 0.0_f64;
        for atom in 0..points.len() {
            let mut sum = [0.0; 2];
            let mut weights = 0.0;
            for other in 0..points.len() {
                if other == atom {
                    continue;
                }
                let ideal = wanted[atom][other];
                let weight = 1.0 / (ideal * ideal);
                let apart = distance(points[atom], points[other]).max(1e-6);
                for axis in 0..2 {
                    let arm = points[atom][axis] - points[other][axis];
                    sum[axis] += weight * (points[other][axis] + ideal * arm / apart);
                }
                weights += weight;
            }
            if weights > 0.0 {
                let next = sum.map(|value| value / weights);
                moved = moved.max(distance(points[atom], next));
                points[atom] = next;
            }
        }
        if moved < 1e-4 {
            break;
        }
    }
}

/// Bring every bond to its length while keeping the atoms that are not bonded apart, and
/// every corner visible: `spans` are the pairs with one atom between them.
fn even_out(points: &mut [Point], bonds: &[(usize, usize)], spans: &[(usize, usize)]) {
    let least = 0.65 * BOND_LENGTH;
    // An angle of 130°.
    let widest = 1.81 * BOND_LENGTH;
    let mut adjust = |a: usize, b: usize, rule: &dyn Fn(f64) -> f64| {
        let apart = distance(points[a], points[b]).max(1e-6);
        let change = 0.5 * (rule(apart) - apart) / apart;
        let arm = [points[a][0] - points[b][0], points[a][1] - points[b][1]].map(|side| change * side);
        points[a] = [points[a][0] + arm[0], points[a][1] + arm[1]];
        points[b] = [points[b][0] - arm[0], points[b][1] - arm[1]];
    };
    let count = bonds.iter().map(|(a, b)| a.max(b) + 1).max().unwrap_or(0);
    for _ in 0..200 {
        for a in 0..count {
            for b in 0..a {
                adjust(a, b, &|apart| apart.max(least));
            }
        }
        for (a, b) in spans {
            adjust(*a, *b, &|apart| apart.min(widest));
        }
        for (a, b) in bonds {
            adjust(*a, *b, &|_| BOND_LENGTH);
        }
    }
}
