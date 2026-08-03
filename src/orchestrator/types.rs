//! # Orchestrator Payload Types
//!
//! Defines structured JSON output types returned by the Python `genblaze` worker script.

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

use crate::domain::{Asset, LineageRecord};

/// A concrete model chosen by the user for a generation, resolved from the model registry and
/// threaded through the batcher to the worker.
///
/// This is what connects "Register Model" to generation: the transform handler looks the selected
/// model up in the registry and passes this compact description down so the worker can (a) route to
/// the right execution path (local weights vs external API) and (b) record which model produced the
/// asset in its provenance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelSelection {
    /// Registry id of the chosen model (`mdl_...`).
    pub id: String,
    /// Display name (also written into lineage as the provider/model label).
    pub name: String,
    /// Execution target for the model.
    pub target: ModelTarget,
}

/// Where/how a chosen model runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModelTarget {
    /// A local Hugging Face model identified by its repo id, optionally with a resolved on-disk path.
    LocalHuggingFace {
        /// Repo id (e.g. `stabilityai/sdxl-turbo`).
        repo_id: String,
        /// Resolved local weights path, if the model has been downloaded.
        local_path: Option<String>,
        /// Whether the local weights are downloaded and ready.
        ready: bool,
    },
    /// An external API endpoint with an optional key.
    ExternalApi {
        /// Endpoint URL.
        endpoint_url: String,
        /// Optional API key/token.
        api_key: Option<String>,
    },
}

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
