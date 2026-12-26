//! Extension registry: an index, checksums, signatures, and update checks.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::ExtensionError;

/// One published extension.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct RegistryEntry {
    /// Extension id.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Version.
    pub version: String,
    /// Download URL.
    pub url: String,
    /// SHA-256 of the module, as lowercase hex without a prefix.
    pub sha256: String,
    /// Optional signature, checked by the caller's verifier.
    #[serde(default)]
    pub signature: Option<String>,
    /// Short description.
    #[serde(default)]
    pub description: String,
}

/// A registry index.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ExtensionRegistry {
    /// Index version.
    pub version: u32,
    /// Entries by id.
    pub entries: Vec<RegistryEntry>,
}

impl ExtensionRegistry {
    /// The current index version.
    pub const VERSION: u32 = 1;

    /// Parse a JSON registry index.
    ///
    /// # Errors
    /// When the JSON is invalid or a hash is malformed.
    pub fn from_json(text: &str) -> Result<Self, ExtensionError> {
        let registry: Self = serde_json::from_str(text).map_err(|error| ExtensionError::Runtime(error.to_string()))?;
        for entry in &registry.entries {
            if entry.sha256.len() != 64 || !entry.sha256.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                return Err(ExtensionError::Checksum {
                    expected: entry.sha256.clone(),
                    actual: "malformed sha256".to_owned(),
                });
            }
            if !entry.url.starts_with("https://") {
                return Err(ExtensionError::Runtime("registry URLs must use https://".to_owned()));
            }
        }
        Ok(registry)
    }

    /// Serialize the index.
    ///
    /// # Errors
    /// When the index cannot be serialized.
    pub fn to_json(&self) -> Result<String, ExtensionError> {
        serde_json::to_string_pretty(self).map_err(|error| ExtensionError::Runtime(error.to_string()))
    }

    /// Verify `bytes` against `entry`'s checksum.
    ///
    /// # Errors
    /// When the hash does not match.
    pub fn verify(&self, entry: &RegistryEntry, bytes: &[u8]) -> Result<(), ExtensionError> {
        let actual = hex(&Sha256::digest(bytes));
        if actual.eq_ignore_ascii_case(&entry.sha256) {
            Ok(())
        } else {
            Err(ExtensionError::Checksum {
                expected: entry.sha256.clone(),
                actual,
            })
        }
    }

    /// Entries newer than the installed version, or missing locally.
    pub fn updates(&self, installed: &BTreeMap<String, String>) -> Vec<RegistryEntry> {
        self.entries
            .iter()
            .filter(|entry| match installed.get(&entry.id) {
                None => true,
                Some(version) => version_key(version)
                    .is_none_or(|installed| version_key(&entry.version).is_some_and(|candidate| candidate > installed)),
            })
            .cloned()
            .collect()
    }

    /// Find an entry by id.
    pub fn get(&self, id: &str) -> Option<&RegistryEntry> {
        self.entries.iter().find(|entry| entry.id == id)
    }
}

fn version_key(version: &str) -> Option<(u64, u64, u64)> {
    let core = version.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    // A missing minor or patch is zero: `1.0` is the same release as `1.0.0`.
    let major = parts.next()?.parse().ok()?;
    let mut rest = || parts.next().map_or(Some(0), |part| part.parse().ok());
    Some((major, rest()?, rest()?))
}

/// Lowercase hexadecimal.
pub(crate) fn hex(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        text.push_str(&format!("{byte:02x}"));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry() -> RegistryEntry {
        RegistryEntry {
            id: "com.example.hello".to_owned(),
            name: "Hello".to_owned(),
            version: "1.0.0".to_owned(),
            url: "https://example.invalid/hello.wasm".to_owned(),
            sha256: hex(&Sha256::digest(b"module")),
            signature: None,
            description: String::new(),
        }
    }

    #[test]
    fn an_index_round_trips_and_verifies_a_module() {
        let registry = ExtensionRegistry {
            version: ExtensionRegistry::VERSION,
            entries: vec![entry()],
        };
        let json = registry.to_json().expect("json");
        let restored = ExtensionRegistry::from_json(&json).expect("parse");
        assert_eq!(restored, registry);
        restored.verify(&entry(), b"module").expect("verify");
        assert!(restored.verify(&entry(), b"tampered").is_err());
    }

    #[test]
    fn updates_include_new_and_missing_extensions() {
        let entry = entry();
        let registry = ExtensionRegistry {
            version: 1,
            entries: vec![entry.clone()],
        };
        let installed = BTreeMap::from([(entry.id.clone(), "0.9.0".to_owned())]);
        assert_eq!(registry.updates(&installed), [entry]);
        let installed = BTreeMap::from([("com.example.hello".to_owned(), "1.0.0".to_owned())]);
        assert!(registry.updates(&installed).is_empty());
    }

    #[test]
    fn a_malformed_hash_or_cleartext_url_is_rejected() {
        let json = r#"{"version":1,"entries":[{"id":"x","name":"x","version":"1","url":"u","sha256":"nope"}]}"#;
        assert!(ExtensionRegistry::from_json(json).is_err());
        let json = r#"{"version":1,"entries":[{"id":"x","name":"x","version":"1","url":"http://example/x","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}]}"#;
        assert!(ExtensionRegistry::from_json(json).is_err());
    }

    #[test]
    fn updates_do_not_downgrade_an_installed_version() {
        let mut newer = entry();
        newer.version = "2.0.0".to_owned();
        let registry = ExtensionRegistry {
            version: 1,
            entries: vec![newer],
        };
        let installed = BTreeMap::from([("com.example.hello".to_owned(), "1.5.0".to_owned())]);
        assert_eq!(registry.updates(&installed).len(), 1);
        let installed = BTreeMap::from([("com.example.hello".to_owned(), "2.1.0".to_owned())]);
        assert!(registry.updates(&installed).is_empty());
    }

    #[test]
    fn a_two_part_version_is_not_reported_as_outdated() {
        let registry = ExtensionRegistry {
            version: ExtensionRegistry::VERSION,
            entries: vec![entry()],
        };
        let installed = |version: &str| BTreeMap::from([("com.example.hello".to_owned(), version.to_owned())]);
        assert!(registry.updates(&installed("1.0")).is_empty());
        assert!(registry.updates(&installed("1")).is_empty());
        assert_eq!(registry.updates(&installed("0.9")).len(), 1);
    }
}
