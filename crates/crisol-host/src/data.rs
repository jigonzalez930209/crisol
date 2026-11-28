//! Large data buffers registered with a host.

use std::collections::BTreeMap;
use std::sync::Arc;

use crisol_core::data::Dataset;

pub use crisol_core::protocol::{BufferColumn, DataBuffer, dataset_from_columns};

/// A map of named datasets, shared by the runtime.
pub type Datasets = BTreeMap<String, Arc<Dataset>>;
