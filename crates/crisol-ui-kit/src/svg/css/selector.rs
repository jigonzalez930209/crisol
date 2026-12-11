//! CSS selectors: what they match, and reading them.

use super::*;

#[derive(Clone)]
pub(super) struct SimpleSelector {
    pub(super) compounds: Vec<CompoundSelector>,
    /// Between consecutive compounds: ' ' descendant, '>' child, '+' next sibling,
    /// '~' later sibling (Selectors Level 3 §8).
    pub(super) combinators: Vec<char>,
    pub(super) specificity: (u32, u32, u32),
}

/// `[name]` or `[name op value]`, op one of `=`, `~`, `^`, `$`, `*`, `|`.
pub(super) type AttributeSelector = (String, Option<(char, String)>);

#[derive(Clone, Default)]
pub(super) struct CompoundSelector {
    pub(super) tag: Option<String>,
    pub(super) id: Option<String>,
    pub(super) classes: Vec<String>,
    pub(super) attributes: Vec<AttributeSelector>,
    pub(super) first_child: bool,
    pub(super) last_child: bool,
    pub(super) root: bool,
    /// `:not(…)` arguments; each is a compound without its own `:not`.
    pub(super) nots: Vec<CompoundSelector>,
}

impl CompoundSelector {
    pub(super) fn matches(&self, node: roxmltree::Node<'_, '_>) -> bool {
        if self
            .tag
            .as_deref()
            .is_some_and(|tag| tag != "*" && tag != node.tag_name().name())
        {
            return false;
        }
        if self.id.as_deref().is_some_and(|id| node.attribute("id") != Some(id)) {
            return false;
        }
        let class_attribute = node.attribute("class").unwrap_or("");
        if self
            .classes
            .iter()
            .any(|class| !class_attribute.split_ascii_whitespace().any(|word| word == class))
        {
            return false;
        }
        if (self.first_child && node.prev_sibling_element().is_some())
            || (self.last_child && node.next_sibling_element().is_some())
            || (self.root && node.parent_element().is_some())
            || self.nots.iter().any(|not| not.matches(node))
        {
            return false;
        }
        self.attributes.iter().all(|(name, test)| {
            let Some(actual) = node.attribute(name.as_str()) else {
                return false;
            };
            let Some((op, value)) = test else {
                return true;
            };
            let value = value.as_str();
            match op {
                '=' => actual == value,
                '~' => actual.split_ascii_whitespace().any(|word| word == value),
                '^' => !value.is_empty() && actual.starts_with(value),
                '$' => !value.is_empty() && actual.ends_with(value),
                '*' => !value.is_empty() && actual.contains(value),
                '|' => actual == value || actual.strip_prefix(value).is_some_and(|rest| rest.starts_with('-')),
                _ => false,
            }
        })
    }

    pub(super) fn specificity(&self) -> (u32, u32, u32) {
        let mut total = (
            u32::from(self.id.is_some()),
            (self.classes.len() + self.attributes.len()) as u32
                + u32::from(self.first_child)
                + u32::from(self.last_child)
                + u32::from(self.root),
            u32::from(self.tag.as_deref().is_some_and(|tag| tag != "*")),
        );
        // `:not()` counts as its argument (Selectors Level 3 §16).
        for not in &self.nots {
            let (a, b, c) = not.specificity();
            total = (total.0 + a, total.1 + b, total.2 + c);
        }
        total
    }
}

impl SimpleSelector {
    /// Whether `node` matches. Each compound tested on a parent, ancestor or sibling during the walk
    /// adds one to `checks`; past `MAX_CSS_SELECTOR_CHECKS` the walk stops (the caller then refuses the
    /// document), so a flat run of siblings under `a ~ b` cannot cost one walk per element unbounded.
    pub(super) fn matches(&self, node: roxmltree::Node<'_, '_>, checks: &mut usize) -> bool {
        let Some(last) = self.compounds.last() else {
            return false;
        };
        if !last.matches(node) {
            return false;
        }
        let mut current = node;
        for index in (0..self.combinators.len()).rev() {
            let (Some(previous), Some(combinator)) = (self.compounds.get(index), self.combinators.get(index)) else {
                return false;
            };
            // shortcut: descendant and later-sibling steps take the nearest match without
            // backtracking, which misses a few long selector chains; fine for SVG styling.
            let mut step = |n: &roxmltree::Node<'_, '_>| {
                *checks = checks.saturating_add(1);
                *checks <= MAX_CSS_SELECTOR_CHECKS && previous.matches(*n)
            };
            let found = match combinator {
                '>' => current.parent_element().filter(&mut step),
                '+' => current.prev_sibling_element().filter(&mut step),
                ' ' => current.ancestors().skip(1).find(|n| n.is_element() && step(n)),
                '~' => {
                    let mut sibling = current.prev_sibling_element();
                    while let Some(candidate) = sibling {
                        if step(&candidate) {
                            break;
                        }
                        sibling = candidate.prev_sibling_element();
                    }
                    sibling
                }
                _ => None,
            };
            let Some(next) = found else {
                return false;
            };
            current = next;
        }
        true
    }
}

pub(super) fn parse_selector(raw: &str) -> Option<SimpleSelector> {
    let mut compounds = Vec::new();
    let mut combinators = Vec::new();
    let mut compound = String::new();
    let mut depth = 0usize;
    let mut pending_space = false;
    for ch in raw.chars() {
        if matches!(ch, '[' | '(') {
            depth += 1;
            compound.push(ch);
        } else if matches!(ch, ']' | ')') {
            depth = depth.saturating_sub(1);
            compound.push(ch);
        } else if depth == 0 && ch.is_ascii_whitespace() {
            if !compound.is_empty() {
                compounds.push(parse_compound(&compound)?);
                compound.clear();
                pending_space = true;
            }
        } else if depth == 0 && matches!(ch, '>' | '+' | '~') {
            if !compound.is_empty() {
                compounds.push(parse_compound(&compound)?);
                compound.clear();
            } else if compounds.is_empty() || combinators.len() == compounds.len() {
                return None;
            }
            pending_space = false;
            combinators.push(ch);
        } else {
            if pending_space {
                combinators.push(' ');
                pending_space = false;
            }
            compound.push(ch);
        }
    }
    if !compound.is_empty() {
        compounds.push(parse_compound(&compound)?);
    }
    if compounds.is_empty() || combinators.len() + 1 != compounds.len() {
        return None;
    }
    let specificity = compounds.iter().fold((0, 0, 0), |total, part| {
        let (a, b, c) = part.specificity();
        (total.0 + a, total.1 + b, total.2 + c)
    });
    Some(SimpleSelector {
        compounds,
        combinators,
        specificity,
    })
}

pub(super) fn parse_compound(raw: &str) -> Option<CompoundSelector> {
    let mut selector = CompoundSelector::default();
    let chars: Vec<char> = raw.chars().collect();
    let mut index = 0usize;
    let name_char = |ch: &char| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_');
    if chars
        .first()
        .is_some_and(|ch| *ch == '*' || ch.is_ascii_alphabetic() || *ch == '_')
    {
        let start = index;
        index += 1;
        while chars.get(index).is_some_and(|ch| name_char(ch) || *ch == '*') {
            index += 1;
        }
        selector.tag = Some(chars[start..index].iter().collect());
    }
    while let Some(&marker) = chars.get(index) {
        match marker {
            '#' | '.' => {
                index += 1;
                let start = index;
                while chars.get(index).is_some_and(name_char) {
                    index += 1;
                }
                if start == index {
                    return None;
                }
                let value: String = chars[start..index].iter().collect();
                if marker == '#' {
                    if selector.id.replace(value).is_some() {
                        return None;
                    }
                } else {
                    selector.classes.push(value);
                }
            }
            '[' => {
                index += 1;
                let start = index;
                while chars.get(index).is_some_and(|ch| *ch != ']') {
                    index += 1;
                }
                if index == chars.len() {
                    return None;
                }
                let content: String = chars[start..index].iter().collect();
                index += 1;
                selector.attributes.push(parse_attribute_selector(&content)?);
            }
            ':' => {
                index += 1;
                let start = index;
                while chars.get(index).is_some_and(name_char) {
                    index += 1;
                }
                let name: String = chars[start..index].iter().collect::<String>().to_ascii_lowercase();
                match name.as_str() {
                    "first-child" => selector.first_child = true,
                    "last-child" => selector.last_child = true,
                    "root" => selector.root = true,
                    "not" => {
                        if chars.get(index) != Some(&'(') {
                            return None;
                        }
                        let start = index + 1;
                        let end = start + chars.get(start..)?.iter().position(|ch| *ch == ')')?;
                        let inner: String = chars.get(start..end)?.iter().collect();
                        // One level only (Selectors Level 3): no recursion on hostile input.
                        if inner.contains(':') && inner.to_ascii_lowercase().contains(":not") {
                            return None;
                        }
                        selector.nots.push(parse_compound(inner.trim())?);
                        index = end + 1;
                    }
                    _ => return None,
                }
            }
            _ => return None,
        }
    }
    let empty = selector.tag.is_none()
        && selector.id.is_none()
        && selector.classes.is_empty()
        && selector.attributes.is_empty()
        && !selector.first_child
        && !selector.last_child
        && !selector.root
        && selector.nots.is_empty();
    (!empty).then_some(selector)
}

/// The inside of `[…]`: `name`, or `name` `op=` `value` with optional quotes.
pub(super) fn parse_attribute_selector(content: &str) -> Option<AttributeSelector> {
    let Some((left, value)) = content.split_once('=') else {
        let name = content.trim();
        return (!name.is_empty()).then(|| (name.to_string(), None));
    };
    let left = left.trim_end();
    let (name, op) = match left.chars().last() {
        Some(op @ ('~' | '^' | '$' | '*' | '|')) => (&left[..left.len() - 1], op),
        _ => (left, '='),
    };
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    let value = value.trim().trim_matches(['"', '\'']);
    Some((name.to_string(), Some((op, value.to_string()))))
}
