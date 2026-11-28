//! Reaction schemes: reactants, products, agents, and conditions.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// One reaction step.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Reaction {
    /// Stable id.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Reactant structure ids.
    #[serde(default)]
    pub reactants: Vec<String>,
    /// Product structure ids.
    #[serde(default)]
    pub products: Vec<String>,
    /// Catalysts, solvents, or reagents.
    #[serde(default)]
    pub agents: Vec<String>,
    /// Free-form conditions (temperature, time, yield).
    #[serde(default)]
    pub conditions: BTreeMap<String, String>,
}

impl Reaction {
    /// A reaction between two lists of structure ids.
    pub fn new(id: impl Into<String>, reactants: Vec<String>, products: Vec<String>) -> Self {
        Self {
            id: id.into(),
            name: String::new(),
            reactants,
            products,
            agents: Vec::new(),
            conditions: BTreeMap::new(),
        }
    }

    /// Add a condition.
    pub fn condition(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.conditions.insert(key.into(), value.into());
        self
    }
}

/// A sequence of reactions drawn left to right.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ReactionScheme {
    /// Scheme name.
    pub name: String,
    /// Reactions in order.
    #[serde(default)]
    pub reactions: Vec<Reaction>,
}

impl ReactionScheme {
    /// An empty scheme.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            reactions: Vec::new(),
        }
    }

    /// Append a reaction.
    pub fn push(&mut self, reaction: Reaction) {
        self.reactions.push(reaction);
    }

    /// Every structure id referenced by the scheme.
    pub fn structures(&self) -> Vec<&str> {
        let mut ids: Vec<&str> = self
            .reactions
            .iter()
            .flat_map(|reaction| reaction.reactants.iter().chain(&reaction.products))
            .map(String::as_str)
            .collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scheme_lists_its_distinct_structures() {
        let mut scheme = ReactionScheme::new("synthesis");
        let mut reaction = Reaction::new("step-1", vec!["a".to_owned(), "b".to_owned()], vec!["c".to_owned()])
            .condition("temperature", "25 C");
        reaction.agents.push("Pd/C".to_owned());
        scheme.push(reaction);
        assert_eq!(scheme.structures(), ["a", "b", "c"]);
        assert_eq!(scheme.reactions[0].conditions["temperature"], "25 C");
    }
}
