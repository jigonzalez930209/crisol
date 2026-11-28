//! Every core error is a typed `thiserror` error, `Send + Sync + 'static` (CORE-API-03).
#![cfg(all(
    feature = "serde",
    feature = "spec",
    feature = "protocol",
    feature = "extensions",
    feature = "agent",
    feature = "state",
    feature = "storage"
))]
#![allow(clippy::unwrap_used, clippy::expect_used)]

// spec: CORE-API-03
use std::error::Error;

use crisol_core::color::ParseRgbaError;
use crisol_core::commands::key::ParseKeyError;
use crisol_core::commands::keybindings::{KeybindingError, KeybindingsError};
use crisol_core::commands::{BindingError, CommandId, KeySequence, WhenError};
#[cfg(feature = "conformance")]
use crisol_core::data::conformance::ConformanceError;
use crisol_core::data::{DataError, QueryError};
use crisol_core::error::CoreError;
use crisol_core::extensions::ManifestError;
use crisol_core::jobs::JobError;
use crisol_core::locale::LocalizationError;
use crisol_core::protocol::{FrameError, ProtocolError};
use crisol_core::spec::patch::PatchError;
use crisol_core::state::layout::LayoutError;
use crisol_core::state::{HistoryError, JournalError, RecoveryError, SessionError};
use crisol_core::storage::StorageError;
use crisol_core::theme::ThemeImportError;

fn assert_error<E: Error + Send + Sync + 'static>() {}

#[test]
fn every_error_is_send_sync_static_and_typed() {
    assert_error::<ParseRgbaError>();
    assert_error::<ParseKeyError>();
    assert_error::<KeybindingError>();
    assert_error::<KeybindingsError>();
    assert_error::<BindingError>();
    assert_error::<WhenError>();
    #[cfg(feature = "conformance")]
    assert_error::<ConformanceError>();
    assert_error::<DataError>();
    assert_error::<QueryError>();
    assert_error::<CoreError>();
    assert_error::<ManifestError>();
    assert_error::<JobError>();
    assert_error::<LocalizationError>();
    assert_error::<FrameError>();
    assert_error::<ProtocolError>();
    assert_error::<PatchError>();
    assert_error::<LayoutError>();
    assert_error::<HistoryError>();
    assert_error::<JournalError>();
    assert_error::<RecoveryError>();
    assert_error::<SessionError>();
    assert_error::<StorageError>();
    assert_error::<ThemeImportError>();
}

#[test]
fn errors_keep_their_stable_messages() {
    assert!(PatchError::Missing("/x".to_owned()).to_string().contains("/x"));
    assert!(DataError::Connector("x".to_owned()).to_string().contains('x'));
    let conflict = BindingError::Conflict {
        sequence: KeySequence::parse("Ctrl+S").expect("sequence"),
        existing: CommandId::new("file.save"),
    };
    assert!(conflict.to_string().contains("bound"));
    assert!(CoreError::Invalid("bad").to_string().contains("bad"));
}
