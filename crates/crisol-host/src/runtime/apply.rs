//! Applying patches to a running host.

use std::collections::BTreeMap;

use super::{Host, HostError, check_spec_json, seed};
use crate::patch::Patch;
use crate::spec::{HostSpec, SPEC_VERSION};

impl Host {
    /// Apply a patch to the spec, validating the result before replacing it.
    ///
    /// # Errors
    /// When the patch or the resulting spec is invalid.
    pub fn apply(&mut self, patch: &Patch) -> Result<(), HostError> {
        self.apply_checked(patch, |_, _| Ok(()))
    }

    /// Apply a patch only when `check` accepts the change from the current spec to the
    /// patched one. Callers that do not trust the patch use this to protect parts of the
    /// spec by what actually changes, whatever path the patch names.
    ///
    /// # Errors
    /// When `check` refuses, or the patch or the resulting spec is invalid.
    pub fn apply_checked(
        &mut self,
        patch: &Patch,
        check: impl FnOnce(&HostSpec, &HostSpec) -> Result<(), String>,
    ) -> Result<(), HostError> {
        let mut candidate = self.json.clone();
        patch
            .apply(&mut candidate)
            .map_err(|error| HostError::Patch(error.to_string()))?;
        // `serde_json` bounds the depth of text it parses, but successive patches can nest
        // a value one level deeper each time; rendering and dropping recurse on it.
        check_spec_json(&candidate).map_err(|error| HostError::Patch(error.to_string()))?;
        let spec: HostSpec =
            serde_json::from_value(candidate.clone()).map_err(|error| HostError::Spec(error.to_string()))?;
        if spec.version > SPEC_VERSION {
            return Err(HostError::UnsupportedVersion(spec.version));
        }
        check(&self.spec, &spec).map_err(HostError::Patch)?;
        // Widgets the patch did not touch keep what the user typed or picked; a widget
        // whose seeded value changed takes the new one.
        let (mut old_values, mut old_tabs) = (BTreeMap::new(), BTreeMap::new());
        seed::seed_widgets(&self.spec.widgets, &mut old_values, &mut old_tabs);
        let (user_values, user_tabs) = (std::mem::take(&mut self.values), std::mem::take(&mut self.tabs));
        self.json = candidate;
        self.spec = spec;
        self.seed_values();
        for (id, value) in user_values {
            if old_values.get(&id) == Some(&value) {
                continue;
            }
            if old_values.contains_key(&id) && old_values.get(&id) == self.values.get(&id) {
                self.values.insert(id, value);
            }
        }
        for (id, index) in user_tabs {
            if old_tabs.get(&id) == self.tabs.get(&id) && self.tabs.contains_key(&id) {
                self.tabs.insert(id, index);
            }
        }
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }
}
