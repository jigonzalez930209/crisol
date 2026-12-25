//! What grows from one arm of an atom, and how the sequence rules compare two of them.

use std::cmp::Ordering;

use crisol_chem_core::Element;

use super::Label;

/// Every atom has this many places for children; the empty ones rank below hydrogen.
/// They keep the children of one atom from being compared with those of the next.
const PLACES: usize = 8;

/// The rules that compare atom by atom, in their order. Rule 4b comes before `PSEUDO`.
const NUMBER: usize = 0;
const PSEUDO: usize = 5;
const HAND: usize = 6;

/// What the rules compare of one atom, larger first.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Key {
    /// Rule 1a: twelve times the atomic number, so that the mean of an aromatic ring is whole.
    pub(super) number: u32,
    /// Rule 1b: a copy that closes a ring is higher the nearer its atom is to the root.
    pub(super) nearness: u32,
    /// Rule 2: thousandths of the mass.
    pub(super) mass: u32,
    /// Rule 3: `Z` before `E` before other bonds.
    geometry: u8,
    /// Rule 4a: chiral units before pseudoasymmetric ones before the rest.
    chirality: u8,
    /// Rule 4c: `r` before `s`.
    pseudo: u8,
    /// Rules 4b and 5: 1 for `R`, -1 for `S`.
    hand: i8,
}

impl Key {
    pub(super) fn new(element: Element) -> Self {
        Self {
            number: 12 * u32::from(element.atomic_number()),
            mass: (element.atomic_mass() * 1000.0) as u32,
            ..Self::default()
        }
    }

    pub(super) fn is_hydrogen(&self) -> bool {
        self.number == 12
    }

    pub(super) fn set_centre(&mut self, label: Label) {
        if label.pseudo {
            self.chirality = self.chirality.max(1);
            self.pseudo = if label.first { 2 } else { 1 };
        } else {
            self.set_hand(label);
        }
    }

    pub(super) fn set_double_bond(&mut self, label: Label) {
        if label.pseudo {
            // As mirror images they are for the later rules to tell apart.
            self.set_hand(label);
        } else {
            self.geometry = if label.first { 2 } else { 1 };
            self.chirality = self.chirality.max(1);
        }
    }

    fn set_hand(&mut self, label: Label) {
        self.chirality = 2;
        self.hand = if label.first { 1 } else { -1 };
    }

    fn compare(&self, other: &Self, rule: usize) -> Ordering {
        match rule {
            NUMBER => self.number.cmp(&other.number),
            1 => self.nearness.cmp(&other.nearness),
            2 => self.mass.cmp(&other.mass),
            3 => self.geometry.cmp(&other.geometry),
            4 => self.chirality.cmp(&other.chirality),
            PSEUDO => self.pseudo.cmp(&other.pseudo),
            _ => self.hand.cmp(&other.hand),
        }
    }
}

/// Which rule told two branches apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Decision {
    /// Rule 1a, the only one that holds for a digraph that was cut.
    Number,
    /// Rules 1b to 4a.
    BeforePairs,
    /// Rules 4b and 4c.
    Pairs,
    /// Rule 5: the branches are mirror images.
    Mirror,
    /// None of them.
    Alike,
}

/// Which atoms, sphere by sphere, have the hand of the reference.
type Likes = Vec<Vec<bool>>;

/// An arm, sphere by sphere. The atoms of each are in the order of their parents.
#[derive(Debug)]
pub(super) struct Branch {
    keys: Vec<Vec<Key>>,
    /// Where some atom has a hand, what rule 4b needs.
    hands: Option<Hands>,
}

#[derive(Clone, Debug)]
struct Hands {
    /// How many `R` and `S` each set of atoms has that the rules up to 4a do not tell apart.
    counts: Vec<Vec<[u32; 2]>>,
    /// The atoms like `R` and like `S`, each with its branches in the order that suits it.
    likes: [Likes; 2],
}

impl Hands {
    fn of(hand: i8) -> Self {
        let is = [hand > 0, hand < 0];
        Self {
            counts: vec![vec![is.map(u32::from)]],
            likes: is.map(|like| vec![vec![like]]),
        }
    }

    /// The likes with the reference that rule 4b takes, the hand that the highest atoms
    /// have most of. Where they have as many of both, both are taken, the better first.
    fn by_reference(&self) -> [Option<&Likes>; 2] {
        let [right, left] = &self.likes;
        let first = self.counts.iter().flatten().find(|count| **count != [0, 0]);
        match first.map(|[rights, lefts]| rights.cmp(lefts)) {
            None => [None, None],
            Some(Ordering::Greater) => [Some(right), None],
            Some(Ordering::Less) => [Some(left), None],
            Some(Ordering::Equal) => [Some(right.max(left)), Some(right.min(left))],
        }
    }
}

impl Branch {
    /// The place of a lone pair, or of an atom that is not there.
    pub(super) fn empty() -> Self {
        Self {
            keys: vec![vec![Key::default()]],
            hands: None,
        }
    }

    /// An atom at the edge of a digraph that was cut.
    pub(super) fn cut(key: Key) -> Self {
        Self {
            keys: vec![vec![key]],
            hands: None,
        }
    }

    pub(super) fn new(key: Key, mut children: Vec<Self>) -> Self {
        children.sort_by(|a, b| b.compare(a).0);
        children.resize_with(children.len().max(PLACES), Self::empty);
        let mut keys = vec![vec![key]];
        for child in &children {
            append(&mut keys, &child.keys);
        }
        let has_hands = key.hand != 0 || children.iter().any(|child| child.hands.is_some());
        Self {
            keys,
            hands: has_hands.then(|| Self::join_hands(key, &children)),
        }
    }

    fn join_hands(key: Key, children: &[Self]) -> Hands {
        let mut joined = Hands::of(key.hand);
        let alike = |a: &Self, b: &Self| !matches!(a.compare(b).1, Decision::Number | Decision::BeforePairs);
        for set in children.chunk_by(alike) {
            let hands = set
                .iter()
                .map(|child| child.hands.clone().unwrap_or_else(|| child.no_hands()))
                .collect::<Vec<_>>();
            let mut counts: Vec<Vec<[u32; 2]>> = Vec::new();
            for hand in &hands {
                add(&mut counts, &hand.counts);
            }
            append(&mut joined.counts, &counts);
            for (side, joined) in joined.likes.iter_mut().enumerate() {
                let mut likes = hands.iter().filter_map(|hand| hand.likes.get(side)).collect::<Vec<_>>();
                likes.sort_by(|a, b| b.cmp(a));
                for likes in likes {
                    append(joined, likes);
                }
            }
        }
        joined
    }

    /// Hands of the right shape for a branch without any.
    fn no_hands(&self) -> Hands {
        let likes = self
            .keys
            .iter()
            .map(|sphere| vec![false; sphere.len()])
            .collect::<Vec<_>>();
        Hands {
            counts: Vec::new(),
            likes: [likes.clone(), likes],
        }
    }

    /// How this branch ranks against `other`, and by which rule.
    pub(super) fn compare(&self, other: &Self) -> (Ordering, Decision) {
        for rule in NUMBER..=HAND {
            if rule == PSEUDO {
                let order = self.by_pairs(other);
                if order != Ordering::Equal {
                    return (order, Decision::Pairs);
                }
            }
            let order = self.by_key(other, rule);
            if order != Ordering::Equal {
                let decision = match rule {
                    NUMBER => Decision::Number,
                    PSEUDO => Decision::Pairs,
                    HAND => Decision::Mirror,
                    _ => Decision::BeforePairs,
                };
                return (order, decision);
            }
        }
        (Ordering::Equal, Decision::Alike)
    }

    fn by_key(&self, other: &Self, rule: usize) -> Ordering {
        let spheres = self.keys.iter().zip(&other.keys);
        spheres
            .flat_map(|(a, b)| a.iter().zip(b))
            .map(|(a, b)| a.compare(b, rule))
            .find(|order| *order != Ordering::Equal)
            .unwrap_or(Ordering::Equal)
    }

    /// Rule 4b: like pairs of hands before unlike ones.
    fn by_pairs(&self, other: &Self) -> Ordering {
        match (&self.hands, &other.hands) {
            (Some(a), Some(b)) => a.by_reference().cmp(&b.by_reference()),
            _ => Ordering::Equal,
        }
    }
}

/// Adds the spheres of a child below those of its parent.
fn append<T: Clone>(spheres: &mut Vec<Vec<T>>, child: &[Vec<T>]) {
    for (sphere, items) in child.iter().enumerate() {
        match spheres.get_mut(sphere + 1) {
            Some(sphere) => sphere.extend_from_slice(items),
            None => spheres.push(items.clone()),
        }
    }
}

/// Adds up the counts of branches of the same shape.
fn add(sum: &mut Vec<Vec<[u32; 2]>>, counts: &[Vec<[u32; 2]>]) {
    for (sphere, counts) in counts.iter().enumerate() {
        match sum.get_mut(sphere) {
            Some(sum) => {
                for (sum, count) in sum.iter_mut().zip(counts) {
                    *sum = [sum[0] + count[0], sum[1] + count[1]];
                }
            }
            None => sum.push(counts.clone()),
        }
    }
}
