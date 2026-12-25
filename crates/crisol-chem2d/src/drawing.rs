//! What a document looks like, as lines, shapes and text.
//!
//! The editor and the SVG and PNG exporters draw the same marks, so a file shows what the
//! screen shows.

use std::collections::BTreeMap;

use crisol_chem_core::{AtomId, Bond, BondId, BondOrder, BondStereo};
use egui::{Pos2, Rect, Vec2, pos2, vec2};

use crate::annotations::{Annotation, ArrowKind, ConditionBox, PolymerBracket, ReactionArrow};
use crate::document::ChemDocument;
use crate::label::{HydrogenSide, Label, Run, Script, label, marked_runs};

/// Capital letters are this much of the font size tall.
pub(crate) const CAP_HEIGHT: f32 = 0.72;
/// The size of sub and superscripts relative to the text.
const SCRIPT_SIZE: f32 = 0.72;

/// The size of everything that is not a position.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Sizes {
    /// Length of one ångström.
    pub unit: f32,
    pub font: f32,
    /// Width of a bond line.
    pub line: f32,
    /// Between the lines of a multiple bond.
    pub gap: f32,
    /// Space around an atom label.
    pub margin: f32,
}

/// What a mark belongs to, which gives its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Owner {
    Atom(AtomId),
    Bond(BondId),
    /// The circle of an aromatic ring, by its place in [`Drawing::rings`].
    Ring(usize),
    Annotation,
}

#[derive(Clone, Debug)]
pub(crate) enum Shape {
    /// A line through every point, with round ends.
    Line {
        points: Vec<Pos2>,
        width: f32,
    },
    /// A filled convex shape.
    Fill(Vec<Pos2>),
    Circle {
        center: Pos2,
        radius: f32,
        width: f32,
    },
    Dot {
        center: Pos2,
        radius: f32,
    },
    /// Text that starts at `at`, on its baseline.
    Text {
        at: Pos2,
        text: String,
        size: f32,
    },
    /// The frame of a conditions box.
    Frame(Rect),
}

#[derive(Clone, Debug)]
pub(crate) struct Mark {
    pub owner: Owner,
    pub shape: Shape,
}

/// Every mark of a document, in drawing order.
#[derive(Debug, Default)]
pub(crate) struct Drawing {
    pub marks: Vec<Mark>,
    /// The atoms and bonds of each aromatic ring.
    pub rings: Vec<(Vec<AtomId>, Vec<BondId>)>,
    /// The box of each atom label.
    pub labels: BTreeMap<AtomId, Rect>,
}

impl Drawing {
    /// Draw `document` with its atoms at `place` and text as wide as `measure` says.
    pub fn new(
        document: &ChemDocument,
        sizes: Sizes,
        place: &dyn Fn([f64; 2]) -> Pos2,
        measure: &dyn Fn(&str, f32) -> f32,
    ) -> Self {
        let mut pen = Pen {
            sizes,
            measure,
            drawing: Self::default(),
        };
        pen.molecule(document, place);
        for annotation in &document.annotations {
            match annotation {
                Annotation::Arrow(arrow) => pen.arrow(arrow, place),
                Annotation::Conditions(conditions) => pen.conditions(conditions, place),
                Annotation::Polymer(bracket) => pen.bracket(bracket, place),
            }
        }
        pen.drawing
    }

    /// The box around every mark.
    pub fn bounds(&self, measure: &dyn Fn(&str, f32) -> f32) -> Rect {
        let mut bounds = Rect::NOTHING;
        for mark in &self.marks {
            bounds = bounds.union(match &mark.shape {
                Shape::Line { points, width } => Rect::from_points(points).expand(width / 2.0),
                Shape::Fill(points) => Rect::from_points(points),
                Shape::Circle { center, radius, .. } | Shape::Dot { center, radius } => {
                    Rect::from_center_size(*center, Vec2::splat(2.0 * radius))
                }
                Shape::Text { at, text, size } => Rect::from_min_max(
                    pos2(at.x, at.y - size),
                    pos2(at.x + measure(text, *size), at.y + 0.25 * size),
                ),
                Shape::Frame(rect) => *rect,
            });
        }
        bounds
    }
}

struct Pen<'a> {
    sizes: Sizes,
    measure: &'a dyn Fn(&str, f32) -> f32,
    drawing: Drawing,
}

impl Pen<'_> {
    fn add(&mut self, owner: Owner, shape: Shape) {
        self.drawing.marks.push(Mark { owner, shape });
    }

    fn line(&mut self, owner: Owner, a: Pos2, b: Pos2) {
        self.add(
            owner,
            Shape::Line {
                points: vec![a, b],
                width: self.sizes.line,
            },
        );
    }

    fn molecule(&mut self, document: &ChemDocument, place: &dyn Fn([f64; 2]) -> Pos2) {
        let molecule = &document.molecule;
        let places = molecule
            .atoms
            .iter()
            .map(|atom| (atom.id, place([atom.position[0], atom.position[1]])))
            .collect::<BTreeMap<_, _>>();
        // The labels first: bonds stop at them.
        let mut texts = Vec::new();
        let mut boxes = BTreeMap::new();
        for atom in &molecule.atoms {
            let at = places[&atom.id];
            if !at.is_finite() {
                continue;
            }
            if let Some(label) = label(molecule, atom.id) {
                let (marks, rects) = self.label(Owner::Atom(atom.id), at, &label);
                let whole = rects.iter().fold(Rect::NOTHING, |all, rect| all.union(*rect));
                self.drawing.labels.insert(atom.id, whole);
                boxes.insert(atom.id, rects);
                texts.extend(marks);
            }
        }

        // The ring whose inside a double bond is drawn on: an aromatic one, else the smallest.
        let mut inside = BTreeMap::<BondId, (bool, Pos2)>::new();
        for ring in molecule.rings() {
            let Some(center) = ring.centroid(molecule).map(place) else {
                continue;
            };
            for bond in &ring.bonds {
                let known = inside.entry(*bond).or_insert((ring.aromatic, center));
                if ring.aromatic && !known.0 {
                    *known = (true, center);
                }
            }
            if !ring.aromatic {
                continue;
            }
            let radius = ring
                .atoms
                .iter()
                .filter_map(|id| places.get(id))
                .map(|at| at.distance(center))
                .fold(f32::INFINITY, f32::min)
                * 0.6;
            let index = self.drawing.rings.len();
            self.drawing.rings.push((ring.atoms, ring.bonds));
            if radius.is_finite() && radius > 0.0 {
                let width = self.sizes.line;
                self.add(Owner::Ring(index), Shape::Circle { center, radius, width });
            }
        }

        for bond in &molecule.bonds {
            let (Some(a), Some(b)) = (places.get(&bond.a), places.get(&bond.b)) else {
                continue;
            };
            if !a.is_finite() || !b.is_finite() || a.distance(*b) <= f32::EPSILON {
                continue;
            }
            let end = |id: AtomId, other: AtomId, at: Pos2| End {
                at,
                label: boxes.get(&id).map_or(&[][..], Vec::as_slice),
                arms: molecule
                    .neighbors(id)
                    .into_iter()
                    .filter(|next| *next != other)
                    .filter_map(|next| places.get(&next))
                    .map(|next| *next - at)
                    .collect(),
            };
            let ends = [end(bond.a, bond.b, *a), end(bond.b, bond.a, *b)];
            self.bond(bond, &ends, inside.get(&bond.id).copied());
        }
        self.drawing.marks.extend(texts);
    }

    fn bond(&mut self, bond: &Bond, ends: &[End<'_>; 2], ring: Option<(bool, Pos2)>) {
        let owner = Owner::Bond(bond.id);
        let [from, to] = ends;
        let along = (to.at - from.at).normalized();
        let across = vec2(-along.y, along.x);
        let margin = self.sizes.margin;
        // One line of the bond, moved sideways, from label to label.
        let segment = |offset: Vec2, [cut_a, cut_b]: [f32; 2]| {
            let length = (to.at - from.at).length();
            let start = cut_a.max(leaves(from.at + offset, along, from.label, margin));
            let end = length - cut_b.max(leaves(to.at + offset, -along, to.label, margin));
            (start < end).then(|| [from.at + offset + along * start, from.at + offset + along * end])
        };
        let single = !matches!(bond.order, BondOrder::Double | BondOrder::Triple | BondOrder::Aromatic);
        let Some([a, b]) = segment(Vec2::ZERO, [0.0; 2]) else {
            return;
        };
        let length = a.distance(b);
        let gap = self.sizes.gap;
        let line = self.sizes.line;
        match (bond.stereo, bond.order) {
            (BondStereo::Wedge, _) if single => {
                let half = 0.6 * gap;
                self.add(owner, Shape::Fill(vec![a, b + across * half, b - across * half]));
            }
            (BondStereo::Hash, _) if single => {
                let count = (length / (2.6 * line)).round().clamp(4.0, 14.0);
                for step in 0..=count as u32 {
                    let t = step as f32 / count;
                    let half = across * (0.6 * gap * t).max(0.6 * line);
                    let middle = a + along * (length * t);
                    self.line(owner, middle - half, middle + half);
                }
            }
            (BondStereo::Wavy | BondStereo::Either, _) if single => {
                let waves = (length / (1.6 * gap)).round().max(2.0);
                let points = (0..=(waves as u32) * 8)
                    .map(|step| {
                        let t = step as f32 / (waves * 8.0);
                        let side = (t * waves * std::f32::consts::TAU).sin() * 0.45 * gap;
                        a + along * (length * t) + across * side
                    })
                    .collect();
                self.add(owner, Shape::Line { points, width: line });
            }
            (BondStereo::Dotted, _) => {
                let count = (length / (3.2 * line)).round().max(2.0);
                for step in 0..=count as u32 {
                    let center = a + along * (length * step as f32 / count);
                    self.add(
                        owner,
                        Shape::Dot {
                            center,
                            radius: 0.75 * line,
                        },
                    );
                }
            }
            (BondStereo::Either, BondOrder::Double) => {
                // Crossed lines: cis or trans is not known.
                let half = across * (0.5 * gap);
                self.line(owner, a + half, b - half);
                self.line(owner, a - half, b + half);
            }
            (_, BondOrder::Triple) => {
                self.line(owner, a, b);
                for side in [across * gap, across * -gap] {
                    if let Some([a, b]) = segment(side, [0.0; 2]) {
                        self.line(owner, a, b);
                    }
                }
            }
            (_, BondOrder::Double | BondOrder::Aromatic) => {
                let aromatic_ring = ring.is_some_and(|(aromatic, _)| aromatic);
                if aromatic_ring {
                    // The circle already says it.
                    self.line(owner, a, b);
                    return;
                }
                let Some(side) = inner_side(ends, across, ring.map(|(_, center)| center)) else {
                    for side in [across * (0.5 * gap), across * (-0.5 * gap)] {
                        if let Some([a, b]) = segment(side, [0.0; 2]) {
                            self.line(owner, a, b);
                        }
                    }
                    return;
                };
                self.line(owner, a, b);
                let cuts = [from.corner(along, side, gap), to.corner(-along, side, gap)];
                if let Some([a, b]) = segment(side * gap, cuts) {
                    if bond.order == BondOrder::Aromatic {
                        self.dashes(owner, a, b);
                    } else {
                        self.line(owner, a, b);
                    }
                }
            }
            (_, BondOrder::Dative) => {
                let head = (2.2 * gap).min(0.5 * length);
                self.line(owner, a, b - along * (0.8 * head));
                self.head(owner, b, along, head);
            }
            _ => self.line(owner, a, b),
        }
    }

    fn dashes(&mut self, owner: Owner, a: Pos2, b: Pos2) {
        let count = ((a.distance(b) / (3.0 * self.sizes.line)).round() as u32) | 1;
        for step in (0..count).step_by(2) {
            let at = |step: u32| a + (b - a) * (step as f32 / count as f32);
            self.line(owner, at(step), at(step + 1));
        }
    }

    /// The text of a label with its symbol centred on `at`, and the box of each run.
    fn label(&self, owner: Owner, at: Pos2, label: &Label) -> (Vec<Mark>, Vec<Rect>) {
        let font = self.sizes.font;
        let baseline = at.y + 0.5 * CAP_HEIGHT * font;
        let mut marks = Vec::new();
        let mut boxes = Vec::new();
        let mut write = |run: &Run, left: f32, baseline: f32| {
            let (size, y) = scripted(run.script, font, baseline);
            let width = (self.measure)(&run.text, size);
            boxes.push(Rect::from_min_max(
                pos2(left, y - CAP_HEIGHT * size),
                pos2(left + width, y),
            ));
            let shape = Shape::Text {
                at: pos2(left, y),
                text: run.text.clone(),
                size,
            };
            marks.push(Mark { owner, shape });
            width
        };
        let symbol = Run {
            text: label.symbol.clone(),
            script: Script::Normal,
        };
        let half = 0.5 * (self.measure)(&label.symbol, font);
        write(&symbol, at.x - half, baseline);
        let mut x = at.x + half;
        for run in &label.after {
            x += write(run, x, baseline);
        }
        let mut x = at.x - half;
        for run in label.before.iter().rev() {
            x -= (self.measure)(&run.text, scripted(run.script, font, 0.0).0);
            write(run, x, baseline);
        }
        if let Some((side, runs)) = &label.stacked {
            let step = if *side == HydrogenSide::Below { 1.0 } else { -1.0 } * font * 0.95;
            let first = runs.first().map_or(0.0, |run| (self.measure)(&run.text, font));
            let mut x = at.x - 0.5 * first;
            for run in runs {
                x += write(run, x, baseline + step);
            }
        }
        (marks, boxes)
    }

    fn runs(&mut self, owner: Owner, runs: &[Run], start: Pos2, font: f32) {
        let mut x = start.x;
        for run in runs {
            let (size, y) = scripted(run.script, font, start.y);
            let shape = Shape::Text {
                at: pos2(x, y),
                text: run.text.clone(),
                size,
            };
            self.add(owner, shape);
            x += (self.measure)(&run.text, size);
        }
    }

    fn head(&mut self, owner: Owner, tip: Pos2, direction: Vec2, size: f32) {
        let across = vec2(-direction.y, direction.x) * (0.42 * size);
        let base = tip - direction * size;
        self.add(owner, Shape::Fill(vec![tip, base + across, base - across]));
    }

    /// One side of an arrowhead, for a single electron.
    fn half_head(&mut self, owner: Owner, tip: Pos2, direction: Vec2, side: f32, size: f32) {
        let across = vec2(-direction.y, direction.x) * (0.5 * side * size);
        self.add(
            owner,
            Shape::Fill(vec![
                tip,
                tip - direction * size + across,
                tip - direction * (0.75 * size),
            ]),
        );
    }

    fn arrow(&mut self, arrow: &ReactionArrow, place: &dyn Fn([f64; 2]) -> Pos2) {
        let owner = Owner::Annotation;
        let (start, end) = (place(arrow.start), place(arrow.end));
        let delta = end - start;
        let length = delta.length();
        if !length.is_finite() || length <= 1e-3 {
            return;
        }
        let along = delta / length;
        let across = vec2(-along.y, along.x);
        let head = (0.6 * self.sizes.font).min(0.45 * length);
        let width = self.sizes.line;
        let bend = across * (arrow.bend as f32 * self.sizes.unit);
        let curve = |from: f32, to: f32| {
            // Straight lines need no more than their ends.
            let steps = if arrow.bend == 0.0 { 1 } else { 24 };
            (0..=steps)
                .map(|step| {
                    let t = from + (to - from) * step as f32 / steps as f32;
                    start + delta * t + bend * (2.0 * t * (1.0 - t))
                })
                .collect::<Vec<_>>()
        };
        // Where the curve arrives, and how much of it the head covers.
        let arrives = (delta - bend * 2.0).normalized();
        let leaves = (delta + bend * 2.0).normalized();
        let covered = 0.8 * head / length;
        let line = |points: Vec<Pos2>| Shape::Line { points, width };
        match arrow.kind {
            ArrowKind::Equilibrium => {
                let side = across * (0.22 * self.sizes.font);
                for (offset, tip, direction) in [(-side, end, along), (side, start, -along)] {
                    self.line(owner, start + offset, end + offset);
                    let outward = if direction == along { -1.0 } else { 1.0 };
                    // Harpoons: each head has only its outer half.
                    let out = across * (outward * 0.42 * head);
                    let tip = tip + offset;
                    self.add(
                        owner,
                        Shape::Fill(vec![tip, tip - direction * head + out, tip - direction * (0.7 * head)]),
                    );
                }
            }
            ArrowKind::Resonance => {
                self.add(owner, line(curve(covered, 1.0 - covered)));
                self.head(owner, end, arrives, head);
                self.head(owner, start, -leaves, head);
            }
            ArrowKind::Retrosynthesis => {
                let half = 0.22 * self.sizes.font;
                let open = 1.2 * head;
                for side in [across * half, across * -half] {
                    // The lines stop where they meet the open head.
                    self.line(owner, start + side, end + side - along * half);
                }
                let points = vec![
                    end - along * open + across * open,
                    end,
                    end - along * open - across * open,
                ];
                self.add(owner, line(points));
            }
            ArrowKind::Failed => {
                self.add(owner, line(curve(0.0, 1.0 - covered)));
                self.head(owner, end, arrives, head);
                let middle = start + delta * 0.5 + bend * 0.5;
                let arm = 0.45 * self.sizes.font;
                for turn in [vec2(1.0, 1.0), vec2(1.0, -1.0)] {
                    let stroke = (along * turn.x + across * turn.y) * (arm * 0.7);
                    self.line(owner, middle - stroke, middle + stroke);
                }
            }
            ArrowKind::FishhookOne => {
                self.add(owner, line(curve(0.0, 1.0 - 0.5 * covered)));
                let side = if arrow.bend < 0.0 { -1.0 } else { 1.0 };
                self.half_head(owner, end, arrives, side, head);
            }
            _ => {
                self.add(owner, line(curve(0.0, 1.0 - covered)));
                self.head(owner, end, arrives, head);
            }
        }
    }

    fn conditions(&mut self, conditions: &ConditionBox, place: &dyn Fn([f64; 2]) -> Pos2) {
        let origin = place(conditions.position);
        if !origin.is_finite() {
            return;
        }
        let font = 0.85 * self.sizes.font;
        let padding = 0.35 * font;
        let lines = conditions
            .lines
            .iter()
            .map(|line| marked_runs(line))
            .collect::<Vec<_>>();
        let widest = lines
            .iter()
            .map(|runs| {
                runs.iter()
                    .map(|run| (self.measure)(&run.text, scripted(run.script, font, 0.0).0))
                    .sum::<f32>()
            })
            .fold(0.0, f32::max);
        let size = vec2(
            (conditions.width as f32 * self.sizes.unit).max(widest + 2.0 * padding),
            1.35 * font * lines.len() as f32 + 2.0 * padding,
        );
        self.add(Owner::Annotation, Shape::Frame(Rect::from_min_size(origin, size)));
        for (index, runs) in lines.iter().enumerate() {
            let baseline = origin.y + padding + font * (1.0 + 1.35 * index as f32);
            self.runs(Owner::Annotation, runs, pos2(origin.x + padding, baseline), font);
        }
    }

    fn bracket(&mut self, bracket: &PolymerBracket, place: &dyn Fn([f64; 2]) -> Pos2) {
        let (start, end) = (place(bracket.start), place(bracket.end));
        if !start.is_finite() || !end.is_finite() {
            return;
        }
        let half = 0.6 * self.sizes.unit;
        let tick = 0.35 * half;
        // Both open towards the unit they enclose.
        let inward = if end.x < start.x { -tick } else { tick };
        for (at, tick) in [(start, inward), (end, -inward)] {
            let points = vec![
                pos2(at.x + tick, at.y - half),
                pos2(at.x, at.y - half),
                pos2(at.x, at.y + half),
                pos2(at.x + tick, at.y + half),
            ];
            let width = self.sizes.line;
            self.add(Owner::Annotation, Shape::Line { points, width });
        }
        let font = 0.85 * self.sizes.font;
        let at = pos2(start.x.max(end.x) + 0.3 * font, end.y + half + 0.4 * font);
        self.runs(Owner::Annotation, &marked_runs(&bracket.subscript), at, font);
    }
}

/// One end of a bond.
struct End<'a> {
    at: Pos2,
    /// The boxes of its label, if it has one.
    label: &'a [Rect],
    /// Towards its other neighbours.
    arms: Vec<Vec2>,
}

impl End<'_> {
    /// How far from this end the inner line of a double bond meets the next bond on its
    /// side, so that it does not stick out of the corner.
    fn corner(&self, along: Vec2, side: Vec2, gap: f32) -> f32 {
        if !self.label.is_empty() {
            return 0.0;
        }
        self.arms
            .iter()
            .map(|arm| arm.normalized())
            .filter(|arm| arm.dot(side) > 0.1)
            .map(|arm| {
                // Half way between both bonds.
                let half = 0.5 * along.dot(arm).clamp(-1.0, 1.0).acos();
                gap / half.tan().max(0.3)
            })
            .fold(0.0, f32::max)
    }
}

/// The side the second line of a double bond goes on, or `None` to draw both lines evenly
/// around the axis, as in a carbonyl.
fn inner_side(ends: &[End<'_>; 2], across: Vec2, ring: Option<Pos2>) -> Option<Vec2> {
    let toward = |amount: f32| if amount < 0.0 { -across } else { across };
    if let Some(center) = ring {
        let middle = ends[0].at + (ends[1].at - ends[0].at) * 0.5;
        return Some(toward(across.dot(center - middle)));
    }
    let on_side = |end: &End<'_>, side: Vec2| end.arms.iter().filter(|arm| arm.normalized().dot(side) > 0.1).count();
    let both_sides = |end: &End<'_>| on_side(end, across) > 0 && on_side(end, -across) > 0;
    let bare = |end: &End<'_>| end.arms.is_empty();
    // Cumulated double bonds go straight on: keep them on the axis.
    let straight = ends
        .iter()
        .any(|end| end.arms.len() == 1 && end.arms[0].normalized().dot(across).abs() < 0.1);
    if straight
        || ends.iter().all(bare)
        || ends.iter().any(|end| bare(end) && !end.label.is_empty())
        || (bare(&ends[0]) && both_sides(&ends[1]))
        || (bare(&ends[1]) && both_sides(&ends[0]))
    {
        return None;
    }
    let weight = |side: Vec2| ends.iter().map(|end| on_side(end, side)).sum::<usize>();
    Some(if weight(-across) > weight(across) {
        -across
    } else {
        across
    })
}

/// How far along `direction` a line that starts at `from` leaves the boxes around it.
fn leaves(from: Pos2, direction: Vec2, boxes: &[Rect], margin: f32) -> f32 {
    let mut reach = 0.0_f32;
    for rect in boxes {
        let rect = rect.expand(margin);
        let (mut enter, mut exit) = (f32::NEG_INFINITY, f32::INFINITY);
        for axis in 0..2 {
            let (low, high) = (rect.min[axis] - from[axis], rect.max[axis] - from[axis]);
            if direction[axis].abs() < 1e-6 {
                if low > 0.0 || high < 0.0 {
                    enter = f32::INFINITY;
                }
                continue;
            }
            let (near, far) = (low / direction[axis], high / direction[axis]);
            enter = enter.max(near.min(far));
            exit = exit.min(near.max(far));
        }
        if enter < exit {
            reach = reach.max(exit);
        }
    }
    reach
}

/// The size and baseline of a run on a line of text.
fn scripted(script: Script, font: f32, baseline: f32) -> (f32, f32) {
    match script {
        Script::Normal => (font, baseline),
        Script::Sub => (SCRIPT_SIZE * font, baseline + 0.18 * font),
        Script::Super => (SCRIPT_SIZE * font, baseline - 0.36 * font),
    }
}
