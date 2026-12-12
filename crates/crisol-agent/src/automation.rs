//! Recorded flows and headless replay.
//!
//! A flow is a list of commands and patches. It can be recorded from a journal and
//! replayed against a `Host` with no window, which is the layer above `egui_kittest` for
//! CI: find a node by accessible name, run the command, compare the resulting spec.

use crisol_core::state::CommandJournal;
use crisol_host::Patch;
#[cfg(feature = "ui")]
use crisol_host::{Host, HostEvent, Message, Request};

use crate::access::{AccessNode, find_node};
#[cfg(feature = "replay")]
use crate::mcp::policy::{
    check_patch_effect, declared_commands, disabled_commands, patch_path_is_allowed, patch_paths,
};
#[cfg(feature = "replay")]
use crisol_core::agent::Permissions;

/// One recorded step.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "step", rename_all = "snake_case")]
#[non_exhaustive]
pub enum AutomationStep {
    /// Run a command id.
    Command {
        /// Command id.
        id: String,
    },
    /// Apply a patch.
    Patch {
        /// The patch.
        patch: Patch,
    },
}

/// A recorded flow.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Automation {
    /// Steps in order.
    pub steps: Vec<AutomationStep>,
}

impl Automation {
    /// An empty flow.
    pub fn new() -> Self {
        Self::default()
    }

    /// Record every command in a journal as a replayable flow.
    pub fn from_journal(journal: &CommandJournal) -> Self {
        Self {
            steps: journal
                .entries
                .iter()
                .map(|entry| AutomationStep::Command {
                    id: entry.command.to_string(),
                })
                .collect(),
        }
    }

    /// Append a command step.
    pub fn command(&mut self, id: impl Into<String>) -> &mut Self {
        self.steps.push(AutomationStep::Command { id: id.into() });
        self
    }

    /// Append a patch step.
    pub fn patch(&mut self, patch: Patch) -> &mut Self {
        self.steps.push(AutomationStep::Patch { patch });
        self
    }

    /// Replay the flow on a host under an explicit permission model.
    ///
    /// # Errors
    /// When a step is denied or a patch cannot be applied.
    #[cfg(feature = "replay")]
    pub fn replay(&self, host: &mut Host, permissions: &Permissions) -> Result<Vec<HostEvent>, AutomationError> {
        let mut events = Vec::new();
        // Frozen before the first step, as MCP freezes them at startup: a patch step
        // cannot declare a command and then run it.
        let declared = declared_commands(host.spec());
        let disabled = disabled_commands(host.spec());
        for step in &self.steps {
            match step {
                AutomationStep::Command { id } => {
                    // A recorded flow is still untrusted input: it must obey the same
                    // allow-list, read-only flag, and confirmation policy as MCP.
                    let permitted = permissions.allowed_commands.as_ref().map_or_else(
                        || declared.contains(id) && !disabled.contains(id),
                        |allowed| allowed.contains(id),
                    );
                    if permissions.read_only || permissions.sensitive_commands.contains(id) || !permitted {
                        return Err(AutomationError::Denied(id.clone()));
                    }
                    let _ = host.handle(Message::Request {
                        id: 0,
                        request: Request::RunCommand { id: id.clone() },
                    });
                }
                AutomationStep::Patch { patch } => {
                    if permissions.read_only {
                        return Err(AutomationError::Denied("apply_patch".to_owned()));
                    }
                    if let Some(path) = patch_paths(patch).into_iter().find(|path| !patch_path_is_allowed(path)) {
                        return Err(AutomationError::Denied(path.to_owned()));
                    }
                    host.apply_checked(patch, check_patch_effect)
                        .map_err(|error| AutomationError::Patch(error.to_string()))?;
                }
            }
            events.extend(host.frame());
        }
        Ok(events)
    }

    /// The step that targets a node, when the node was found by accessible name.
    pub fn target(nodes: &[AccessNode], name: &str, role: Option<&str>) -> Option<String> {
        find_node(nodes, name, role).and_then(|node| node.id.clone())
    }
}

/// Why a replay failed.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum AutomationError {
    /// A patch was rejected.
    Patch(String),
    /// The permission model refused a step.
    Denied(String),
}

impl std::fmt::Display for AutomationError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Patch(error) => write!(formatter, "patch failed: {error}"),
            Self::Denied(id) => write!(formatter, "the flow is not allowed to run `{id}`"),
        }
    }
}

impl std::error::Error for AutomationError {}
