//! The permission model of one MCP session.

use std::collections::HashSet;

/// Read/write permissions for one MCP session.
#[derive(Clone)]
#[non_exhaustive]
/// # Example
///
/// ```
/// use crisol_core::agent::Permissions;
/// ```
pub struct Permissions {
    /// When true (the default), every mutating tool is denied.
    pub read_only: bool,
    /// When set, commands outside this set are denied.
    pub allowed_commands: Option<HashSet<String>>,
    /// Commands that need `arguments.confirmation` to match `confirmation_token`.
    pub sensitive_commands: HashSet<String>,
    /// The confirmation value for sensitive commands.
    pub confirmation_token: Option<String>,
}

impl std::fmt::Debug for Permissions {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Permissions")
            .field("read_only", &self.read_only)
            .field("allowed_commands", &self.allowed_commands)
            .field("sensitive_commands", &self.sensitive_commands)
            .field(
                "confirmation_token",
                &self.confirmation_token.as_ref().map(|_| "[redacted]"),
            )
            .finish()
    }
}

impl Default for Permissions {
    fn default() -> Self {
        Self {
            read_only: true,
            allowed_commands: None,
            sensitive_commands: HashSet::new(),
            confirmation_token: None,
        }
    }
}

impl Permissions {
    /// Allow reads and writes.
    pub fn read_write() -> Self {
        Self {
            read_only: false,
            ..Self::default()
        }
    }

    /// Allow only these commands.
    pub fn allow_commands<I, S>(mut self, commands: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.allowed_commands = Some(commands.into_iter().map(Into::into).collect());
        self
    }

    /// Require a confirmation value for these commands.
    pub fn confirm<I, S>(mut self, commands: I, token: impl Into<String>) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.sensitive_commands.extend(commands.into_iter().map(Into::into));
        self.confirmation_token = Some(token.into());
        self
    }

    /// Require confirmation for these commands without configuring a value.
    ///
    /// Every call is refused with `ConfirmationRequired` until a
    /// token is configured, which is the safe default for `--read-write` without a secret.
    pub fn require_confirmation<I, S>(mut self, commands: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.sensitive_commands.extend(commands.into_iter().map(Into::into));
        self.confirmation_token = None;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_does_not_print_the_confirmation_token() {
        let permissions = Permissions::read_write().confirm(["delete"], "super-secret");
        let text = format!("{permissions:?}");
        assert!(!text.contains("super-secret"), "{text}");
        assert!(text.contains("redacted"), "{text}");
    }
}
