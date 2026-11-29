use super::*;

impl ExtensionManager {
    pub(super) fn verify_checksum(&self, manifest: &ExtensionManifest, directory: &Path) -> Result<(), ExtensionError> {
        self.module_bytes(manifest, directory).map(|_| ())
    }

    /// Read the module and verify the manifest checksum against those exact bytes.
    pub(super) fn module_bytes(
        &self,
        manifest: &ExtensionManifest,
        directory: &Path,
    ) -> Result<Vec<u8>, ExtensionError> {
        let root = std::fs::canonicalize(directory).map_err(|error| ExtensionError::Io(error.to_string()))?;
        let path = std::fs::canonicalize(manifest.module_path(directory))
            .map_err(|error| ExtensionError::Io(error.to_string()))?;
        // A symlink inside the extension directory must not escape it.
        if !path.starts_with(&root) {
            return Err(ExtensionError::Io(
                "the module path escapes the extension directory".to_owned(),
            ));
        }
        let bytes = std::fs::read(&path).map_err(|error| ExtensionError::Io(error.to_string()))?;
        if let Some(expected) = &manifest.checksum {
            let actual = format!("sha256:{}", hex(&Sha256::digest(&bytes)));
            if !actual.eq_ignore_ascii_case(expected.trim()) {
                return Err(ExtensionError::Checksum {
                    expected: expected.clone(),
                    actual,
                });
            }
        }
        match (&self.verifier, manifest.signature.as_ref()) {
            (Some(_), None) => {
                return Err(ExtensionError::Signature(
                    "a configured verifier requires a signature".to_owned(),
                ));
            }
            (None, Some(_)) => return Err(ExtensionError::Signature("no verifier is configured".to_owned())),
            (Some(verify), Some(_)) if !verify(&bytes, manifest) => {
                return Err(ExtensionError::Signature("the signature was rejected".to_owned()));
            }
            (Some(_), Some(_)) | (None, None) => {}
        }
        Ok(bytes)
    }
}
