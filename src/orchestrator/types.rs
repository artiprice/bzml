//! # Orchestrator Payload Types
//!
//! Defines structured JSON output types returned by the Python `genblaze` worker script.

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

use crate::domain::{Asset, LineageRecord};

/// Combined result returned by the Python worker script via stdout JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkerResult {
    /// The newly generated or transformed asset.
    pub asset: Asset,
    /// The immutable lineage provenance record associated with the generation.
    pub lineage: LineageRecord,
    /// Base64-encoded raw bytes of the generated file, to be uploaded to B2 at `asset.b2_key`
    /// by the caller (the worker process itself never touches B2 directly).
    pub file_content_base64: String,
}

impl WorkerResult {
    /// Creates a new `WorkerResult` wrapping an asset, its lineage record, and the generated
    /// file's base64-encoded bytes.
    #[must_use]
    pub fn new(asset: Asset, lineage: LineageRecord, file_content_base64: String) -> Self {
        Self {
            asset,
            lineage,
            file_content_base64,
        }
    }
}
