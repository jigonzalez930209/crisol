//! Backbone traces, their secondary structure, and the ribbons drawn along them.

use std::collections::BTreeMap;

use super::{BackboneTrace, RibbonMesh, SecondaryStructure};
use crate::math::Vec3;
use crate::scene::{Atom3D, Mol3dScene};

/// Consecutive alpha carbons are 3.8 Å apart; farther than this, residues are missing.
const CHAIN_BREAK: f64 = 5.0;

/// Points of the smooth curve between two residues.
const SUBDIVISIONS: usize = 6;

/// Extract CA traces from a biomolecular scene.
///
/// A chain with missing residues gives one trace for each stretch.
pub fn backbone_traces(scene: &Mol3dScene) -> Vec<BackboneTrace> {
    let mut chains = BTreeMap::<&str, Vec<(&Atom3D, &str, i32)>>::new();
    for atom in &scene.atoms {
        // A calcium ion is also named `CA`.
        let is_alpha = atom.element.symbol() == "C"
            && atom
                .label
                .as_deref()
                .is_some_and(|label| label.eq_ignore_ascii_case("CA") || label.eq_ignore_ascii_case("Cα"));
        if let Some(residue) = atom.residue.as_ref().filter(|_| is_alpha) {
            chains
                .entry(&residue.chain)
                .or_default()
                .push((atom, &residue.name, residue.number));
        }
    }
    let mut traces = Vec::new();
    for (chain, mut atoms) in chains {
        atoms.sort_by_key(|(_, _, number)| *number);
        // One residue modelled twice has two alpha carbons in the same place.
        atoms.dedup_by(|b, a| a.2 == b.2 && (a.0.position - b.0.position).length() < 2.0);
        let stretches = atoms.chunk_by(|a, b| (a.0.position - b.0.position).length() <= CHAIN_BREAK);
        for stretch in stretches.filter(|stretch| stretch.len() >= 3) {
            let points = stretch.iter().map(|(atom, _, _)| atom.position).collect::<Vec<_>>();
            traces.push(BackboneTrace {
                chain: chain.to_owned(),
                residues: stretch
                    .iter()
                    .map(|(_, name, number)| ((*name).to_owned(), *number))
                    .collect(),
                secondary: classify(&points),
                points,
            });
        }
    }
    traces
}

/// Assign secondary structure from the distances between alpha carbons.
///
/// Three residues along a helix are one turn, about 5 Å apart; along a strand they are
/// about 10 Å apart. One window of four residues may also be a tight turn, so a helix
/// needs two in a row.
fn classify(points: &[Vec3]) -> Vec<SecondaryStructure> {
    let mut assignment = vec![SecondaryStructure::Loop; points.len()];
    let span = |index: usize, step: usize| (points[index + step] - points[index]).length();
    let windows = points.len().saturating_sub(3);
    for index in 0..windows {
        if span(index, 3) > 8.8 && span(index, 2) > 6.0 && span(index + 1, 2) > 6.0 {
            assignment[index..index + 4].fill(SecondaryStructure::Sheet);
        }
    }
    let turn = |index: usize| span(index, 3) < 6.4 && span(index, 2) < 6.2 && span(index + 1, 2) < 6.2;
    for index in 0..windows.saturating_sub(1) {
        if turn(index) && turn(index + 1) {
            assignment[index..index + 5].fill(SecondaryStructure::Helix);
        }
    }
    assignment
}

/// Build smooth ribbon strips for every CA trace.
pub fn ribbon_meshes(scene: &Mol3dScene) -> Vec<RibbonMesh> {
    backbone_traces(scene).iter().map(ribbon_mesh).collect()
}

/// Build one ribbon strip with Catmull-Rom smoothing.
///
/// The strip is as wide as the structure of each residue, and lies along the axis of a
/// helix and in the plane of a sheet.
pub fn ribbon_mesh(trace: &BackboneTrace) -> RibbonMesh {
    let count = trace.points.len();
    if count < 2 {
        return RibbonMesh::default();
    }
    let kind_of = |residue: usize| trace.secondary.get(residue).copied().unwrap_or_default();
    // The carbons of a strand zigzag across the sheet; the ribbon runs through the middle.
    let path = (0..count)
        .map(|index| {
            let here = trace.points[index];
            if index == 0 || index + 1 == count || kind_of(index) != SecondaryStructure::Sheet {
                return here;
            }
            here * 0.5 + (trace.points[index - 1] + trace.points[index + 1]) * 0.25
        })
        .collect::<Vec<_>>();
    let curve = catmull_rom(&path, SUBDIVISIONS);
    let sides = sides(&trace.points);
    let width_of = |residue: usize| match kind_of(residue) {
        SecondaryStructure::Helix => 1.3,
        SecondaryStructure::Sheet => 1.1,
        SecondaryStructure::Loop => 0.3,
    };
    let mut mesh = RibbonMesh::default();
    let mut previous = sides[0];
    for (index, point) in curve.iter().enumerate() {
        let tangent = (curve[(index + 1).min(curve.len() - 1)] - curve[index.saturating_sub(1)]).normalized();
        let position = index as f64 / SUBDIVISIONS as f64;
        let residue = (position as usize).min(count - 2);
        let t = position - residue as f64;
        let side = sides[residue].lerp(sides[residue + 1], t);
        let side = side - tangent * side.dot(tangent);
        let side = if side.length() > 1.0e-3 {
            side.normalized()
        } else {
            previous
        };
        previous = side;
        let width = width_of(residue) * (1.0 - t) + width_of(residue + 1) * t;
        mesh.vertices.extend([*point - side * width, *point + side * width]);
        mesh.secondary.extend([kind_of(position.round() as usize); 2]);
        if index > 0 {
            let base = index * 2;
            mesh.triangles.push([base - 2, base - 1, base]);
            mesh.triangles.push([base - 1, base + 1, base]);
        }
    }
    mesh
}

/// The direction across the ribbon at each residue: the binormal of the chain, turned so
/// that it never flips from one residue to the next.
fn sides(points: &[Vec3]) -> Vec<Vec3> {
    let binormal = |index: usize| {
        let index = index.clamp(1, points.len().saturating_sub(2).max(1));
        let ahead = *points.get(index + 1)? - points[index];
        let side = (points[index] - points[index - 1]).cross(ahead);
        (side.length() > 1.0e-2).then(|| side.normalized())
    };
    let any = |along: Vec3| {
        let reference = if along.y.abs() < 0.9 {
            Vec3::new(0.0, 1.0, 0.0)
        } else {
            Vec3::new(1.0, 0.0, 0.0)
        };
        along.cross(reference).normalized()
    };
    let mut previous = (0..points.len())
        .find_map(binormal)
        .unwrap_or_else(|| any((points[1] - points[0]).normalized()));
    (0..points.len())
        .map(|index| {
            // A straight stretch has no binormal of its own.
            let side = binormal(index).unwrap_or(previous);
            previous = if side.dot(previous) < 0.0 { -side } else { side };
            previous
        })
        .collect()
}

fn catmull_rom(points: &[Vec3], subdivisions: usize) -> Vec<Vec3> {
    let mut result = Vec::with_capacity(points.len() * subdivisions);
    for index in 0..points.len().saturating_sub(1) {
        let p0 = points[index.saturating_sub(1)];
        let p1 = points[index];
        let p2 = points[index + 1];
        let p3 = points[(index + 2).min(points.len() - 1)];
        for step in 0..subdivisions {
            let t = step as f64 / subdivisions as f64;
            let t2 = t * t;
            let t3 = t2 * t;
            let point = (p1 * 2.0
                + (p2 - p0) * t
                + (p0 * 2.0 - p1 * 5.0 + p2 * 4.0 - p3) * t2
                + (p1 * 3.0 - p0 - p2 * 3.0 + p3) * t3)
                * 0.5;
            result.push(point);
        }
    }
    result.extend(points.last());
    result
}
