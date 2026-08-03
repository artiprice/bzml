//! # Inference Task Specification
//!
//! Defines the payload and oneshot response channel for individual AI transformation requests.

#![forbid(unsafe_code)]

use std::fmt;

use tokio::sync::oneshot;

use crate::domain::{Asset, AssetId, TransformationKind};
use crate::orchestrator::ModelSelection;

/// Response type returned to the waiting HTTP handler via `oneshot::Receiver`.
pub type TaskResponse = Result<Asset, String>;

/// Individual inference task submitted to the dynamic aggregator actor.
pub struct InferenceTask {
    /// Target asset identifier.
    pub asset_id: AssetId,
    /// Transformation type requested (outpainting, teaser, voiceover).
    pub transformation: TransformationKind,
    /// Text prompt or AI parameters.
    pub prompt: String,
    /// The user-selected model for this generation, if any (from the model registry). `None` means
    /// "let the worker pick a default" (native procedural generator, or a default cloud provider).
    pub model: Option<ModelSelection>,
    /// Oneshot channel sender to transmit the completed `Asset` or error back to the caller.
    pub response_tx: oneshot::Sender<TaskResponse>,
}

impl InferenceTask {
    /// Constructs a new `InferenceTask` with a paired response channel.
    #[must_use]
    pub fn new(
        asset_id: AssetId,
        transformation: TransformationKind,
        prompt: impl Into<String>,
        model: Option<ModelSelection>,
        response_tx: oneshot::Sender<TaskResponse>,
    ) -> Self {
        Self {
            asset_id,
            transformation,
            prompt: prompt.into(),
            model,
            response_tx,
        }
    }
}

impl fmt::Debug for InferenceTask {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InferenceTask")
            .field("asset_id", &self.asset_id)
            .field("transformation", &self.transformation)
            .field("prompt", &self.prompt)
            .finish()
    }
}
