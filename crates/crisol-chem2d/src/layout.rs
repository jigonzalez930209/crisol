//! Canonical two-dimensional layout.
//!
//! Every connected component is grown from its largest ring system, or from one end of its
//! longest chain: rings are regular polygons, cages are opened by `rings`, chains zigzag
//! at 120° and triple bonds are straight. `declash` then turns branches away from each
//! other, and the result is laid over the drawing that was there.

mod bend;
mod declash;
mod rings;

use std::collections::{HashMap, VecDeque};

use crisol_chem_core::stereo::{can_be_cis_or_trans, clockwise, same_side};
use crisol_chem_core::{AtomId, BondOrder, BondStereo};

use crate::document::Molecule2D;
use crate::smiles::stereo::mirror_side;

pub(crate) type Point = [f64; 2];

/// Standard bond length in the editor, in Angstrom.
const BOND_LENGTH: f64 = 1.5;
/// The length of a bond to a hydrogen that is drawn.
const HYDROGEN_LENGTH: f64 = 1.2;
/// Space between disconnected components, in Angstrom.
const COMPONENT_GAP: f64 = 3.0;
/// Atoms of two components closer than this move one of them aside.
const TOO_CLOSE: f64 = 1.2;

/// Clean the drawing without changing what it says.
///
/// Rings become regular polygons, chains zigzag at 120°, and branches turn away from each
/// other. Each molecule of the document stays centred where it was, turned and mirrored
/// as it was, so a second call is a no-op; two that overlap are moved apart. Cis and trans
/// double bonds and wedged centres keep their meaning; where a ring has no room for its
/// double bonds, the drawing stays as it was.
pub fn optimize_layout(molecule: &mut Molecule2D) {
    if molecule.atoms.len() < 2 {
        return;
    }
    let sides = drawn_sides(molecule);
    let centers = DrawnCenters::read(molecule);
    let before = molecule.atoms.iter().map(|atom| atom.position).collect::<Vec<_>>();
    arrange(molecule, &sides, true);
    if is_misdrawn(molecule, &sides) {
        for (atom, position) in molecule.atoms.iter_mut().zip(before) {
            atom.position = position;
        }
        return;
    }
    centers.restore(molecule);
}

/// The previous name for [`optimize_layout`].
pub fn relax(molecule: &mut Molecule2D) {
    optimize_layout(molecule);
}

/// Whether two substituents of a double bond must be drawn on the same side of it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Side {
    pub a: AtomId,
    pub b: AtomId,
    /// A neighbour of `a`.
    pub near: AtomId,
    /// A neighbour of `b`.
    pub far: AtomId,
    pub together: bool,
}

fn drawn_sides(molecule: &Molecule2D) -> Vec<Side> {
    let mut sides = Vec::new();
    for bond in &molecule.bonds {
        if !can_be_cis_or_trans(molecule, bond.id) {
            continue;
        }
        let ends = |end: AtomId, other: AtomId| molecule.neighbors(end).into_iter().filter(move |id| *id != other);
        let found = ends(bond.a, bond.b).find_map(|near| {
            ends(bond.b, bond.a).find_map(|far| {
                same_side(molecule, bond.a, bond.b, near, far).map(|together| Side {
                    a: bond.a,
                    b: bond.b,
                    near,
                    far,
                    together,
                })
            })
        });
        sides.extend(found);
    }
    sides
}

/// What the wedges and hashes of a drawing say, to be said again once atoms have moved.
pub(crate) struct DrawnCenters(Vec<(AtomId, [Option<AtomId>; 4], bool)>);

impl DrawnCenters {
    pub fn read(molecule: &Molecule2D) -> Self {
        let mut centers = molecule
            .bonds
            .iter()
            .filter(|bond| matches!(bond.stereo, BondStereo::Wedge | BondStereo::Hash))
            .map(|bond| bond.a)
            .collect::<Vec<_>>();
        centers.sort_unstable();
        centers.dedup();
        Self(
            centers
                .into_iter()
                .filter_map(|center| {
                    let mut order = molecule.neighbors(center).into_iter().map(Some).collect::<Vec<_>>();
                    if order.len() == 3 {
                        order.push(None);
                    }
                    let order = <[Option<AtomId>; 4]>::try_from(order).ok()?;
                    Some((center, order, clockwise(molecule, center, &order)?))
                })
                .collect(),
        )
    }

    /// Swap the wedges and hashes of every centre that now reads the other way.
    pub fn restore(&self, molecule: &mut Molecule2D) {
        for (center, order, wanted) in &self.0 {
            if clockwise(molecule, *center, order).is_none_or(|drawn| drawn == *wanted) {
                continue;
            }
            for bond in molecule.bonds.iter_mut().filter(|bond| bond.a == *center) {
                bond.stereo = match bond.stereo {
                    BondStereo::Wedge => BondStereo::Hash,
                    BondStereo::Hash => BondStereo::Wedge,
                    other => other,
                };
            }
        }
    }
}

/// Lay `molecule` out with its double bonds as `sides` says.
///
/// With `keep`, every component goes back where it was drawn; without, the coordinates are
/// taken as meaningless and the components are placed side by side, each along its width.
pub(crate) fn arrange(molecule: &mut Molecule2D, sides: &[Side], keep: bool) {
    let graph = Graph::of(molecule);
    let before = molecule
        .atoms
        .iter()
        .map(|atom| {
            let [x, y, _] = atom.position;
            if x.is_finite() && y.is_finite() {
                [x, y]
            } else {
                [0.0, 0.0]
            }
        })
        .collect::<Vec<_>>();
    let systems = rings::Systems::of(molecule, &graph, sides);
    let mut points = vec![None::<Point>; graph.len()];
    let components = graph.components();
    for component in &components {
        grow(&graph, &systems, component, &mut points);
    }
    for (atom, point) in molecule.atoms.iter_mut().zip(&points) {
        let [x, y] = point.unwrap_or([0.0, 0.0]);
        atom.position[0] = x;
        atom.position[1] = y;
    }
    for side in sides {
        if is_wrong(molecule, side) {
            mirror_side(molecule, side.a, side.b);
        }
    }
    let mut points = positions(molecule);
    for component in &components {
        declash::separate(&graph, component, &mut points);
    }
    if keep {
        for component in &components {
            lay_over(component, &before, &mut points);
        }
        push_apart(&components, &mut points);
    } else {
        for component in &components {
            lay_flat(component, &mut points);
        }
        pack(&components, &mut points);
    }
    for (atom, [x, y]) in molecule.atoms.iter_mut().zip(points) {
        if x.is_finite() && y.is_finite() {
            atom.position[0] = x;
            atom.position[1] = y;
        }
    }
}

fn is_wrong(molecule: &Molecule2D, side: &Side) -> bool {
    same_side(molecule, side.a, side.b, side.near, side.far).is_some_and(|drawn| drawn != side.together)
}

/// Whether some double bond is drawn as the opposite of what `sides` says. A small ring may
/// have no room for it.
pub(crate) fn is_misdrawn(molecule: &Molecule2D, sides: &[Side]) -> bool {
    sides.iter().any(|side| is_wrong(molecule, side))
}

/// Mark the double bonds that are not drawn as `sides` says: rather unknown than false.
pub(crate) fn mark_misdrawn(molecule: &mut Molecule2D, sides: &[Side]) {
    let wrong = sides
        .iter()
        .filter(|side| is_wrong(molecule, side))
        .filter_map(|side| Some(molecule.bond_between(side.a, side.b)?.id))
        .collect::<Vec<_>>();
    for bond in molecule.bonds.iter_mut().filter(|bond| wrong.contains(&bond.id)) {
        bond.stereo = BondStereo::Either;
    }
}

fn positions(molecule: &Molecule2D) -> Vec<Point> {
    molecule
        .atoms
        .iter()
        .map(|atom| [atom.position[0], atom.position[1]])
        .collect()
}

/// The molecule by atom index.
struct Graph {
    around: Vec<Vec<usize>>,
    /// Bonds as index pairs, with whether a branch may turn about them.
    bonds: Vec<(usize, usize, bool)>,
    hydrogen: Vec<bool>,
    /// Atoms whose bonds are in line: a triple bond or two double bonds.
    linear: Vec<bool>,
}

impl Graph {
    fn of(molecule: &Molecule2D) -> Self {
        let index = molecule
            .atoms
            .iter()
            .enumerate()
            .map(|(index, atom)| (atom.id, index))
            .collect::<HashMap<_, _>>();
        let count = molecule.atoms.len();
        let mut around = vec![Vec::new(); count];
        let mut bonds = Vec::new();
        let mut pi = vec![0; count];
        for bond in &molecule.bonds {
            let (Some(&a), Some(&b)) = (index.get(&bond.a), index.get(&bond.b)) else {
                continue;
            };
            if a == b {
                continue;
            }
            around[a].push(b);
            around[b].push(a);
            bonds.push((a, b, bond.order != BondOrder::Double));
            let order = match bond.order {
                BondOrder::Double => 1,
                BondOrder::Triple => 2,
                _ => 0,
            };
            pi[a] += order;
            pi[b] += order;
        }
        Self {
            linear: (0..count)
                .map(|atom| pi[atom] >= 2 && around[atom].len() == 2)
                .collect(),
            hydrogen: molecule
                .atoms
                .iter()
                .map(|atom| atom.element.atomic_number() == 1)
                .collect(),
            around,
            bonds,
        }
    }

    fn len(&self) -> usize {
        self.around.len()
    }

    fn length(&self, a: usize, b: usize) -> f64 {
        if self.hydrogen[a] || self.hydrogen[b] {
            HYDROGEN_LENGTH
        } else {
            BOND_LENGTH
        }
    }

    fn components(&self) -> Vec<Vec<usize>> {
        let mut seen = vec![false; self.len()];
        let mut components = Vec::new();
        for start in 0..self.len() {
            if seen[start] {
                continue;
            }
            seen[start] = true;
            let mut component = vec![start];
            let mut at = 0;
            while let Some(atom) = component.get(at).copied() {
                at += 1;
                for next in &self.around[atom] {
                    if !std::mem::replace(&mut seen[*next], true) {
                        component.push(*next);
                    }
                }
            }
            component.sort_unstable();
            components.push(component);
        }
        components
    }

    /// The atom farthest from `start` within its component, the lowest one on a tie.
    fn farthest(&self, start: usize) -> usize {
        let mut distance = HashMap::from([(start, 0_usize)]);
        let mut queue = VecDeque::from([start]);
        let mut best = (0, start);
        while let Some(atom) = queue.pop_front() {
            let here = distance[&atom];
            if here > best.0 || (here == best.0 && atom < best.1) {
                best = (here, atom);
            }
            for next in &self.around[atom] {
                if !distance.contains_key(next) {
                    distance.insert(*next, here + 1);
                    queue.push_back(*next);
                }
            }
        }
        best.1
    }
}

/// Place every atom of `component`.
fn grow(graph: &Graph, systems: &rings::Systems, component: &[usize], points: &mut [Option<Point>]) {
    let largest = component
        .iter()
        .filter_map(|atom| systems.of_atom[*atom])
        .max_by_key(|system| (systems.shapes[*system].len(), std::cmp::Reverse(*system)));
    let mut order = Vec::new();
    if let Some(system) = largest {
        for (atom, point) in &systems.shapes[system] {
            points[*atom] = Some(*point);
            order.push(*atom);
        }
    } else {
        let start = graph.farthest(graph.farthest(component[0]));
        points[start] = Some([0.0, 0.0]);
        order.push(start);
    }
    // The heavier branch of an atom goes straight on.
    let weights = branch_weights(graph, &order);
    let mut at = 0;
    while let Some(atom) = order.get(at).copied() {
        at += 1;
        let Some(origin) = points[atom] else {
            continue;
        };
        let mut children = graph.around[atom]
            .iter()
            .copied()
            .filter(|next| points[*next].is_none())
            .collect::<Vec<_>>();
        children.sort_by_key(|child| (std::cmp::Reverse(weights[*child]), *child));
        children.dedup();
        let mut directions = open_directions(graph, systems, points, atom, children.len());
        for child in children {
            // The freest direction for the heaviest child.
            let freedom = |direction: f64| {
                let probe = polar(origin, BOND_LENGTH, direction);
                nearest(points, atom, probe).min(2.7 * BOND_LENGTH)
            };
            let mut best = None::<(usize, f64)>;
            for (slot, direction) in directions.iter().enumerate() {
                let free = freedom(*direction);
                if best.is_none_or(|(_, most)| free > most + 1e-6) {
                    best = Some((slot, free));
                }
            }
            let Some((slot, _)) = best else {
                break;
            };
            let direction = directions.remove(slot);
            let spot = polar(origin, graph.length(atom, child), direction);
            match systems.of_atom[child] {
                Some(system) => order.extend(systems.attach(graph, system, child, spot, direction, points)),
                None => {
                    points[child] = Some(spot);
                    order.push(child);
                }
            }
        }
    }
}

/// How many atoms hang from each atom when the component is walked from `roots`.
fn branch_weights(graph: &Graph, roots: &[usize]) -> Vec<usize> {
    let mut parent = vec![None; graph.len()];
    let mut seen = vec![false; graph.len()];
    for root in roots {
        seen[*root] = true;
    }
    let mut order = roots.to_vec();
    let mut at = 0;
    while let Some(atom) = order.get(at).copied() {
        at += 1;
        for next in &graph.around[atom] {
            if !std::mem::replace(&mut seen[*next], true) {
                parent[*next] = Some(atom);
                order.push(*next);
            }
        }
    }
    let mut weights = vec![1; graph.len()];
    for atom in order.iter().rev() {
        if let Some(parent) = parent[*atom] {
            weights[parent] += weights[*atom];
        }
    }
    weights
}

/// Directions for `count` new bonds of `atom`: evenly inside its widest gap, or at 120° to
/// its only bond. The second case gives both sides to choose from.
fn open_directions(
    graph: &Graph,
    systems: &rings::Systems,
    points: &[Option<Point>],
    atom: usize,
    count: usize,
) -> Vec<f64> {
    let Some(origin) = points[atom] else {
        return Vec::new();
    };
    if count == 0 {
        return Vec::new();
    }
    let taken = graph.around[atom]
        .iter()
        .filter_map(|next| Some((*next, angle_to(origin, points[*next]?))))
        .collect::<Vec<_>>();
    match taken.as_slice() {
        [] if count == 1 => vec![std::f64::consts::FRAC_PI_6],
        [] => (0..count)
            .map(|slot| std::f64::consts::FRAC_PI_6 + std::f64::consts::TAU * slot as f64 / count as f64)
            .collect(),
        [(_, only)] if count == 1 && !graph.linear[atom] => {
            let turn = 2.0 * std::f64::consts::FRAC_PI_3;
            vec![only + turn, only - turn]
        }
        taken => {
            let (from, width) = systems.widest_gap(atom, taken);
            (1..=count)
                .map(|slot| from + width * slot as f64 / (count + 1) as f64)
                .collect()
        }
    }
}

fn nearest(points: &[Option<Point>], except: usize, probe: Point) -> f64 {
    points
        .iter()
        .enumerate()
        .filter(|(index, _)| *index != except)
        .filter_map(|(_, point)| *point)
        .map(|point| distance(point, probe))
        .fold(f64::INFINITY, f64::min)
}

/// Turn, and mirror if it fits better, a component onto where it was drawn.
fn lay_over(component: &[usize], before: &[Point], points: &mut [Point]) {
    let from = centroid(component, points);
    let to = centroid(component, before);
    let fit = |mirror: f64| {
        let (mut dot, mut cross) = (0.0, 0.0);
        for atom in component {
            let [x, y] = [mirror * (points[*atom][0] - from[0]), points[*atom][1] - from[1]];
            let [u, v] = [before[*atom][0] - to[0], before[*atom][1] - to[1]];
            dot += x * u + y * v;
            cross += x * v - y * u;
        }
        (dot.hypot(cross), cross.atan2(dot))
    };
    let (straight, mirrored) = (fit(1.0), fit(-1.0));
    let (mirror, angle) = if mirrored.0 > straight.0 * (1.0 + 1e-9) {
        (-1.0, mirrored.1)
    } else {
        (1.0, straight.1)
    };
    let (sine, cosine) = angle.sin_cos();
    for atom in component {
        let [x, y] = [mirror * (points[*atom][0] - from[0]), points[*atom][1] - from[1]];
        points[*atom] = [to[0] + x * cosine - y * sine, to[1] + x * sine + y * cosine];
    }
}

/// Turn a component by steps of 30° so that it is wider than tall.
fn lay_flat(component: &[usize], points: &mut [Point]) {
    let turned = |step: u32, point: Point| {
        let (sine, cosine) = (f64::from(step) * std::f64::consts::FRAC_PI_6).sin_cos();
        [point[0] * cosine - point[1] * sine, point[0] * sine + point[1] * cosine]
    };
    let height = |step: u32| {
        let (low, high) = component
            .iter()
            .map(|atom| turned(step, points[*atom])[1])
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), y| {
                (low.min(y), high.max(y))
            });
        high - low
    };
    let mut best = (0, height(0));
    for step in 1..6 {
        let tall = height(step);
        // A drawing that is as tall either way stays as it was built.
        if tall < best.1 - 0.4 {
            best = (step, tall);
        }
    }
    for atom in component {
        points[*atom] = turned(best.0, points[*atom]);
    }
}

/// Put the components side by side, centred on the origin.
fn pack(components: &[Vec<usize>], points: &mut [Point]) {
    let mut cursor = 0.0;
    for component in components {
        let [low, high] = bounds(component, points);
        let shift = [cursor - low[0], -f64::midpoint(low[1], high[1])];
        for atom in component {
            points[*atom] = [points[*atom][0] + shift[0], points[*atom][1] + shift[1]];
        }
        cursor += high[0] - low[0] + COMPONENT_GAP;
    }
    let every = (0..points.len()).collect::<Vec<_>>();
    let center = centroid(&every, points);
    for point in points {
        *point = [point[0] - center[0], point[1] - center[1]];
    }
}

/// Move a component to the right until it is clear of the ones before it.
fn push_apart(components: &[Vec<usize>], points: &mut [Point]) {
    for (index, component) in components.iter().enumerate() {
        for _ in 0..components.len() {
            let [low, high] = bounds(component, points);
            let obstacle = components[..index].iter().find_map(|other| {
                let [other_low, other_high] = bounds(other, points);
                let boxes_meet = (0..2)
                    .all(|axis| low[axis] - TOO_CLOSE < other_high[axis] && other_low[axis] - TOO_CLOSE < high[axis]);
                let meet = boxes_meet
                    && component
                        .iter()
                        .any(|a| other.iter().any(|b| distance(points[*a], points[*b]) < TOO_CLOSE));
                meet.then_some(other_high[0])
            });
            let Some(edge) = obstacle else {
                break;
            };
            let shift = edge + COMPONENT_GAP - low[0];
            for atom in component {
                points[*atom][0] += shift;
            }
        }
    }
}

fn bounds(component: &[usize], points: &[Point]) -> [Point; 2] {
    component
        .iter()
        .fold([[f64::INFINITY; 2], [f64::NEG_INFINITY; 2]], |[low, high], atom| {
            let [x, y] = points[*atom];
            [[low[0].min(x), low[1].min(y)], [high[0].max(x), high[1].max(y)]]
        })
}

fn centroid(component: &[usize], points: &[Point]) -> Point {
    let sum = component.iter().fold([0.0; 2], |sum, atom| {
        [sum[0] + points[*atom][0], sum[1] + points[*atom][1]]
    });
    sum.map(|value| value / component.len().max(1) as f64)
}

fn polar(origin: Point, length: f64, angle: f64) -> Point {
    [origin[0] + length * angle.cos(), origin[1] + length * angle.sin()]
}

fn angle_to(from: Point, to: Point) -> f64 {
    (to[1] - from[1]).atan2(to[0] - from[0])
}

fn distance(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Whether the segments `a`-`b` and `c`-`d` cross.
fn cross(a: Point, b: Point, c: Point, d: Point) -> bool {
    let turn = |a: Point, b: Point, c: Point| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    turn(a, b, c) * turn(a, b, d) < 0.0 && turn(c, d, a) * turn(c, d, b) < 0.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::ChemDocument;
    use crate::templates::{RingTemplate, add_ring};
    use crisol_chem_core::{BondOrder, DocumentId, Element};

    fn carbon() -> Element {
        Element::from_symbol("C").expect("carbon")
    }

    #[test]
    fn a_zigzag_chain_has_uniform_bonds_and_120_degree_angles() {
        let mut molecule = Molecule2D::new();
        let ids = (0..5)
            .map(|index| molecule.add_atom(carbon(), [index as f64 * 1.1, (index % 2) as f64 * 0.7, 0.0]))
            .collect::<Vec<_>>();
        for pair in ids.windows(2) {
            molecule.add_bond(pair[0], pair[1], BondOrder::Single).expect("bond");
        }
        optimize_layout(&mut molecule);
        let points = ids
            .iter()
            .map(|id| {
                let atom = molecule.atom(*id).expect("atom");
                [atom.position[0], atom.position[1]]
            })
            .collect::<Vec<_>>();
        for pair in points.windows(2) {
            let length = (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]);
            assert!((length - BOND_LENGTH).abs() < 0.08, "{length}");
        }
        for triple in points.windows(3) {
            let a = [triple[0][0] - triple[1][0], triple[0][1] - triple[1][1]];
            let b = [triple[2][0] - triple[1][0], triple[2][1] - triple[1][1]];
            let angle = ((a[0] * b[0] + a[1] * b[1]) / (a[0].hypot(a[1]) * b[0].hypot(b[1]))).acos();
            assert!((angle.to_degrees() - 120.0).abs() < 8.0, "{angle}");
        }
    }

    #[test]
    fn a_collinear_three_atom_chain_opens_to_120() {
        let mut molecule = Molecule2D::new();
        let a = molecule.add_atom(carbon(), [-1.5, 0.0, 0.0]);
        let b = molecule.add_atom(carbon(), [0.0, 0.0, 0.0]);
        let c = molecule.add_atom(carbon(), [1.5, 0.0, 0.0]);
        molecule.add_bond(a, b, BondOrder::Single).expect("bond");
        molecule.add_bond(b, c, BondOrder::Single).expect("bond");
        optimize_layout(&mut molecule);
        let a = molecule.atom(a).expect("a");
        let b = molecule.atom(b).expect("b");
        let c = molecule.atom(c).expect("c");
        let u = [a.position[0] - b.position[0], a.position[1] - b.position[1]];
        let v = [c.position[0] - b.position[0], c.position[1] - b.position[1]];
        let angle = ((u[0] * v[0] + u[1] * v[1]) / (u[0].hypot(u[1]) * v[0].hypot(v[1]))).acos();
        assert!((angle.to_degrees() - 120.0).abs() < 8.0, "{}", angle.to_degrees());
    }

    #[test]
    fn a_distorted_benzene_becomes_regular() {
        let mut molecule = Molecule2D::new();
        let ids = add_ring(&mut molecule, RingTemplate::Benzene, [0.0, 0.0], 0.0);
        for (index, id) in ids.iter().enumerate() {
            let atom = molecule.atom_mut(*id).expect("atom");
            atom.position[0] *= 0.6 + index as f64 * 0.08;
            atom.position[1] *= 0.5;
        }
        optimize_layout(&mut molecule);
        let points = ids
            .iter()
            .map(|id| {
                let atom = molecule.atom(*id).expect("atom");
                [atom.position[0], atom.position[1]]
            })
            .collect::<Vec<_>>();
        for (left, right) in points.iter().zip(points.iter().cycle().skip(1)).take(6) {
            let length = (right[0] - left[0]).hypot(right[1] - left[1]);
            assert!((length - BOND_LENGTH).abs() < 0.1, "{length}");
        }
    }

    #[test]
    fn a_five_membered_ring_uses_its_own_interior_angle() {
        let mut molecule = Molecule2D::new();
        let ids = add_ring(&mut molecule, RingTemplate::Cyclopentadiene, [0.0, 0.0], 0.0);
        for (index, id) in ids.iter().enumerate() {
            let atom = molecule.atom_mut(*id).expect("atom");
            atom.position[0] *= 0.8 + index as f64 * 0.05;
            atom.position[1] *= 0.7;
        }
        optimize_layout(&mut molecule);
        let points = ids
            .iter()
            .map(|id| {
                let atom = molecule.atom(*id).expect("atom");
                [atom.position[0], atom.position[1]]
            })
            .collect::<Vec<_>>();
        for index in 0..points.len() {
            let previous = points[(index + points.len() - 1) % points.len()];
            let center = points[index];
            let next = points[(index + 1) % points.len()];
            let a = [previous[0] - center[0], previous[1] - center[1]];
            let b = [next[0] - center[0], next[1] - center[1]];
            let angle = ((a[0] * b[0] + a[1] * b[1]) / (a[0].hypot(a[1]) * b[0].hypot(b[1]))).acos();
            assert!((angle.to_degrees() - 108.0).abs() < 8.0, "{}", angle.to_degrees());
        }
    }

    #[test]
    fn the_optimizer_is_idempotent_and_keeps_the_centre() {
        let mut molecule = Molecule2D::new();
        let a = molecule.add_atom(carbon(), [4.0, 3.0, 0.0]);
        let b = molecule.add_atom(carbon(), [4.6, 3.2, 0.0]);
        molecule.add_bond(a, b, BondOrder::Single).expect("bond");
        let before = centroid(&[0, 1], &positions(&molecule));
        optimize_layout(&mut molecule);
        let first = molecule.atoms.iter().map(|atom| atom.position).collect::<Vec<_>>();
        optimize_layout(&mut molecule);
        let second = molecule.atoms.iter().map(|atom| atom.position).collect::<Vec<_>>();
        let moved = first
            .iter()
            .zip(&second)
            .map(|(a, b)| (a[0] - b[0]).hypot(a[1] - b[1]))
            .fold(0.0_f64, f64::max);
        assert!(moved < 1.0e-9, "{moved}");
        let after = centroid(&[0, 1], &positions(&molecule));
        assert!((before[0] - after[0]).abs() < 1.0e-9);
        assert!((before[1] - after[1]).abs() < 1.0e-9);
    }

    #[test]
    fn unbound_atoms_on_top_of_each_other_separate() {
        let mut molecule = Molecule2D::new();
        let a = molecule.add_atom(carbon(), [0.0, 0.0, 0.0]);
        let b = molecule.add_atom(carbon(), [0.0, 0.0, 0.0]);
        optimize_layout(&mut molecule);
        let a = molecule.atom(a).expect("a");
        let b = molecule.atom(b).expect("b");
        let distance = (a.position[0] - b.position[0]).hypot(a.position[1] - b.position[1]);
        assert!(distance > 1.2, "{distance}");
    }

    #[test]
    fn overlapping_atoms_separate() {
        let mut molecule = Molecule2D::new();
        let a = molecule.add_atom(carbon(), [0.0, 0.0, 0.0]);
        let b = molecule.add_atom(carbon(), [0.01, 0.0, 0.0]);
        let c = molecule.add_atom(carbon(), [0.0, 0.01, 0.0]);
        molecule.add_bond(a, b, BondOrder::Single).expect("bond");
        molecule.add_bond(a, c, BondOrder::Single).expect("bond");
        optimize_layout(&mut molecule);
        let a = molecule.atom(a).expect("atom");
        let b = molecule.atom(b).expect("atom");
        let c = molecule.atom(c).expect("atom");
        let ab = (a.position[0] - b.position[0]).hypot(a.position[1] - b.position[1]);
        let ac = (a.position[0] - c.position[0]).hypot(a.position[1] - c.position[1]);
        let bc = (b.position[0] - c.position[0]).hypot(b.position[1] - c.position[1]);
        assert!(ab > 1.2 && ac > 1.2 && bc > 1.8, "{ab} {ac} {bc}");
    }

    #[test]
    fn a_ring_document_stays_valid() {
        let mut document = ChemDocument::new(DocumentId::new(1), "layout");
        add_ring(&mut document.molecule, RingTemplate::Pyridine, [0.0, 0.0], 0.0);
        document.molecule.validate().expect("valid");
        optimize_layout(&mut document.molecule);
        document.molecule.validate().expect("valid");
    }
}
