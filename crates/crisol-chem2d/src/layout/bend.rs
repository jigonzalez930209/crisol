//! Double bonds inside a ring. A convex polygon draws each of them cis; one that is trans
//! needs an atom that points into the ring.

use std::collections::HashSet;

use super::rings::{hidden, neighbours, polygon_radius, tangle};
use super::{BOND_LENGTH, Point, centroid, distance};

/// Up to this many double bonds every choice of the atoms that point inward is tried.
const MOST_CHOICES: usize = 6;

/// How two neighbours in the ring system lie about a double bond of it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Torsion {
    pub near: usize,
    pub a: usize,
    pub b: usize,
    pub far: usize,
    pub together: bool,
}

impl Torsion {
    fn is_drawn(&self, points: &[Point]) -> bool {
        let from = points[self.a];
        let axis = [points[self.b][0] - from[0], points[self.b][1] - from[1]];
        let side = |atom: usize| axis[0] * (points[atom][1] - from[1]) - axis[1] * (points[atom][0] - from[0]);
        let (near, far) = (side(self.near), side(self.far));
        let least = 0.2 * BOND_LENGTH * BOND_LENGTH;
        near.abs() > least && far.abs() > least && ((near > 0.0) == (far > 0.0)) == self.together
    }
}

/// A ring system by the indices of its own atoms.
pub(super) struct System<'a> {
    pub bonds: &'a [(usize, usize)],
    pub rings: &'a [Vec<usize>],
    pub torsions: &'a [Torsion],
    /// Atoms with a branch, which has little room inside the ring.
    pub branched: &'a [bool],
}

impl System<'_> {
    /// The shape with its double bonds as they must be, or `None` when it has them already.
    pub fn bend(&self, shape: &[Point]) -> Option<Vec<Point>> {
        let wrong = self
            .torsions
            .iter()
            .filter(|torsion| !torsion.is_drawn(shape))
            .collect::<Vec<_>>();
        if wrong.is_empty() {
            return None;
        }
        let pulls = Pulls::of(shape.len(), self);
        let mut best = None::<(f64, Vec<Point>)>;
        // A small ring has less room for the atom that points inward.
        for (step, apart) in [(1.0, 1.7), (1.0, 1.2), (1.6, 0.9)] {
            for choice in 0..1_usize << wrong.len().min(MOST_CHOICES) {
                let inward = wrong.iter().enumerate().map(|(index, torsion)| {
                    let second = choice >> (index % MOST_CHOICES) & 1 == 1;
                    if second { torsion.b } else { torsion.a }
                });
                let inward = inward.collect::<HashSet<_>>();
                let mut points = shape.to_vec();
                for atom in &inward {
                    points[*atom] = self.inside(shape, *atom, step * BOND_LENGTH);
                }
                pulls.relax(&mut points, apart * BOND_LENGTH);
                let branches = inward.iter().filter(|atom| self.branched[**atom]).count();
                let cost = self.cost(&points, &pulls) + 0.5 * branches as f64;
                if best.as_ref().is_none_or(|(least, _)| cost < least - 1e-9) {
                    best = Some((cost, points));
                }
            }
            if let Some((_, points)) = &best
                && self.torsions.iter().all(|torsion| torsion.is_drawn(points))
            {
                break;
            }
        }
        best.map(|(_, points)| points)
    }

    /// The place `step` from an atom towards the middle of its largest ring, which is the
    /// one with the double bond.
    fn inside(&self, shape: &[Point], atom: usize, step: f64) -> Point {
        let rings = self.rings.iter().filter(|ring| ring.contains(&atom));
        let from = shape[atom];
        let Some(ring) = rings.max_by_key(|ring| ring.len()) else {
            return from;
        };
        let center = centroid(ring, shape);
        let share = step / distance(center, from).max(1e-6);
        [0, 1].map(|axis| from[axis] + share * (center[axis] - from[axis]))
    }

    fn cost(&self, points: &[Point], pulls: &Pulls) -> f64 {
        let strain = |pairs: &[(usize, usize, f64)]| {
            let errors = pairs
                .iter()
                .map(|(a, b, wanted)| distance(points[*a], points[*b]) / wanted - 1.0);
            errors.map(|error| error * error).sum::<f64>()
        };
        let wrong = self.torsions.iter().filter(|torsion| !torsion.is_drawn(points)).count();
        10.0 * wrong as f64
            + tangle(points, self.bonds)
            + hidden(points, self.bonds)
            + 20.0 * strain(&pulls.stiff)
            + strain(&pulls.angles)
    }
}

/// The distances that a bent ring keeps.
struct Pulls {
    /// Bonds, and the insides of the small rings, which stay regular.
    stiff: Vec<(usize, usize, f64)>,
    /// Pairs with one atom or a double bond between them, as at angles of 120°.
    angles: Vec<(usize, usize, f64)>,
    /// All other pairs, which only keep apart.
    others: Vec<(usize, usize)>,
}

impl Pulls {
    fn of(count: usize, system: &System) -> Self {
        let pair = |a: usize, b: usize| (a.min(b), a.max(b));
        let mut known = HashSet::new();
        let mut stiff = Vec::new();
        for (a, b) in system.bonds {
            if known.insert(pair(*a, *b)) {
                stiff.push((*a, *b, BOND_LENGTH));
            }
        }
        for ring in system.rings.iter().filter(|ring| ring.len() < 8) {
            let diameter = 2.0 * polygon_radius(ring.len());
            for (i, a) in ring.iter().enumerate() {
                for (j, b) in ring.iter().enumerate().skip(i + 1) {
                    if known.insert(pair(*a, *b)) {
                        let angle = std::f64::consts::PI * (j - i) as f64 / ring.len() as f64;
                        stiff.push((*a, *b, diameter * angle.sin()));
                    }
                }
            }
        }
        // What is cis or trans about a double bond is as far apart as at 120°.
        let mut angles = Vec::new();
        for torsion in system.torsions {
            if known.insert(pair(torsion.near, torsion.far)) {
                let bonds = if torsion.together { 2.0 } else { 7.0_f64.sqrt() };
                angles.push((torsion.near, torsion.far, bonds * BOND_LENGTH));
            }
        }
        for next in neighbours(count, system.bonds) {
            for (index, a) in next.iter().enumerate() {
                for b in &next[index + 1..] {
                    if known.insert(pair(*a, *b)) {
                        angles.push((*a, *b, 3.0_f64.sqrt() * BOND_LENGTH));
                    }
                }
            }
        }
        let others = (0..count)
            .flat_map(|b| (0..b).map(move |a| (a, b)))
            .filter(|(a, b)| !known.contains(&(*a, *b)))
            .collect();
        Self { stiff, angles, others }
    }

    fn relax(&self, points: &mut [Point], least: f64) {
        const ROUNDS: usize = 400;
        let mut pull = |a: usize, b: usize, wanted: &dyn Fn(f64) -> f64, share: f64| {
            let apart = distance(points[a], points[b]).max(1e-6);
            let change = 0.5 * share * (wanted(apart) - apart) / apart;
            let arm = [points[a][0] - points[b][0], points[a][1] - points[b][1]].map(|side| change * side);
            points[a] = [points[a][0] + arm[0], points[a][1] + arm[1]];
            points[b] = [points[b][0] - arm[0], points[b][1] - arm[1]];
        };
        for round in 0..ROUNDS {
            // The angles give way little by little to what must hold.
            let share = 0.3 * (1.0 - round as f64 / ROUNDS as f64);
            for (a, b) in &self.others {
                pull(*a, *b, &|apart| apart.max(least), share);
            }
            for (a, b, wanted) in &self.angles {
                pull(*a, *b, &|_| *wanted, share);
            }
            for (a, b, wanted) in &self.stiff {
                pull(*a, *b, &|_| *wanted, 1.0);
            }
        }
    }
}
