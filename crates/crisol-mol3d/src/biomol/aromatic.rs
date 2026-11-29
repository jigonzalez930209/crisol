use super::*;
use crate::measure::{centroid, mean_plane_normal};

pub(super) fn aromatic_pairs(scene: &Mol3dScene) -> Vec<((AtomId, Vec3), (AtomId, Vec3))> {
    let rings = aromatic_rings(scene);
    let mut pairs = Vec::new();
    for (index, first) in rings.iter().enumerate() {
        for second in &rings[index + 1..] {
            let distance = (first.1 - second.1).length();
            if !(3.2..=4.6).contains(&distance) {
                continue;
            }
            let parallel = first.2.dot(second.2).abs();
            if parallel < 0.75 {
                continue;
            }
            pairs.push(((first.0, first.1), (second.0, second.1)));
        }
    }
    pairs
}

fn aromatic_rings(scene: &Mol3dScene) -> Vec<(AtomId, Vec3, Vec3)> {
    let mut adjacency = BTreeMap::<AtomId, Vec<AtomId>>::new();
    for bond in &scene.bonds {
        adjacency.entry(bond.a).or_default().push(bond.b);
        adjacency.entry(bond.b).or_default().push(bond.a);
    }
    // Look atoms up once. `scene.atom(id)` scans the whole list, and the ring search asked
    // for it at every step from every atom: cubic on a protein.
    let positions: BTreeMap<AtomId, Vec3> = scene.atoms.iter().map(|atom| (atom.id, atom.position)).collect();
    let eligible: BTreeSet<AtomId> = scene
        .atoms
        .iter()
        .filter(|atom| matches!(atom.element.symbol(), "C" | "N" | "O" | "S"))
        .map(|atom| atom.id)
        .collect();
    // A dense cluster (one atom with thousands of neighbours) turns the bounded ring
    // walk into an exponential search. Skip over-coordinated atoms and cap results.
    const MAX_DEGREE: usize = 16;
    const MAX_RINGS: usize = 10_000;
    adjacency.retain(|_, neighbors| neighbors.len() <= MAX_DEGREE);
    let mut rings = Vec::<Vec<AtomId>>::new();
    let mut seen = BTreeSet::<Vec<AtomId>>::new();
    for start in adjacency.keys().filter(|id| eligible.contains(id)) {
        if rings.len() >= MAX_RINGS {
            break;
        }
        let mut path = vec![*start];
        let mut visited = BTreeSet::from([*start]);
        collect_rings(
            &eligible,
            &adjacency,
            *start,
            &mut path,
            &mut visited,
            &mut seen,
            &mut rings,
        );
    }
    let mut result = Vec::new();
    // `collect_rings` already keeps one entry per atom set; checking `seen` again here
    // discarded every ring, so π-stacking was never reported.
    for ring in rings {
        let points = ring
            .iter()
            .filter_map(|id| positions.get(id).copied())
            .collect::<Vec<_>>();
        if points.len() != ring.len() || points.len() < 5 {
            continue;
        }
        let Some(center) = centroid(&points) else {
            continue;
        };
        let Some(plane) = mean_plane_normal(&points) else {
            continue;
        };
        let rms = (points
            .iter()
            .map(|point| (*point - center).dot(plane).powi(2))
            .sum::<f64>()
            / points.len() as f64)
            .sqrt();
        if rms < 0.15 {
            result.push((ring[0], center, plane));
        }
    }
    result
}

fn collect_rings(
    eligible: &BTreeSet<AtomId>,
    adjacency: &BTreeMap<AtomId, Vec<AtomId>>,
    start: AtomId,
    path: &mut Vec<AtomId>,
    visited: &mut BTreeSet<AtomId>,
    seen: &mut BTreeSet<Vec<AtomId>>,
    rings: &mut Vec<Vec<AtomId>>,
) {
    if path.len() > 6 {
        return;
    }
    let Some(neighbors) = path.last().and_then(|last| adjacency.get(last)) else {
        return;
    };
    for next in neighbors {
        if *next == start && path.len() >= 5 {
            let mut key = path.clone();
            key.sort();
            if seen.insert(key) {
                rings.push(path.clone());
            }
            continue;
        }
        if visited.contains(next) || !eligible.contains(next) {
            continue;
        }
        visited.insert(*next);
        path.push(*next);
        collect_rings(eligible, adjacency, start, path, visited, seen, rings);
        path.pop();
        visited.remove(next);
    }
}
