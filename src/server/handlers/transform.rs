//! # AI Transformation Handler
//!
//! Submits generative AI requests to the dynamic batcher actor and returns updated HTMX cards.

#![forbid(unsafe_code)]

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use serde::Deserialize;

use crate::domain::model_registry::{ModelEntry, ModelTargetKind};
use crate::domain::{AssetId, TransformationKind};
use crate::orchestrator::{ModelSelection, ModelTarget};
use crate::server::state::AppState;
use crate::server::views::render_asset_card_partial;

/// Payload submitted for AI transformation requests.
#[derive(Debug, Deserialize)]
pub struct TransformRequest {
    /// Target asset identifier.
    pub asset_id: String,
    /// Requested transformation type.
    pub transformation: String,
    /// Prompt or instructions for the AI model.
    pub prompt: String,
    /// Optional registry id (`mdl_...`) of the model to generate with. When omitted, the engine
    /// picks a default (native generator, or a default cloud provider if keys are set).
    #[serde(default)]
    pub model_id: Option<String>,
}

/// Handles AI transformation requests asynchronously through the dynamic batcher.
pub async fn transform_handler(
    State(state): State<AppState>,
    axum::extract::Form(payload): axum::extract::Form<TransformRequest>,
) -> Response {
    let asset_id = match AssetId::new(payload.asset_id) {
        Ok(id) => id,
        Err(e) => {
            return (StatusCode::BAD_REQUEST, format!("Invalid Asset ID: {e}")).into_response();
        }
    };

    let transformation = match payload.transformation.parse::<TransformationKind>() {
        Ok(kind) => kind,
        Err(e) => {
            return (
                StatusCode::BAD_REQUEST,
                format!("Invalid Transformation Kind: {e}"),
            )
                .into_response();
        }
    };

    // Resolve the optional selected model from the registry into a compact selection the worker
    // can act on. An unknown/absent id simply means "use the default routing".
    let model_selection = match &payload.model_id {
        Some(id) if !id.trim().is_empty() => match state.cache.l2().get_model(id) {
            Ok(Some(entry)) => Some(model_entry_to_selection(&entry)),
            Ok(None) => {
                return (
                    StatusCode::BAD_REQUEST,
                    format!("Selected model '{id}' is not registered."),
                )
                    .into_response();
            }
            Err(e) => {
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("Failed to look up model '{id}': {e}"),
                )
                    .into_response();
            }
        },
        _ => None,
    };

    match state
        .batcher
        .submit(asset_id, transformation, payload.prompt, model_selection)
        .await
    {
        Ok(new_asset) => {
            let _ = state
                .cache
                .insert(new_asset.b2_key.clone(), new_asset.clone());
            let card_html = render_asset_card_partial(&new_asset);
            Html(card_html).into_response()
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Batcher execution failed: {e}"),
        )
            .into_response(),
    }
}

/// Converts a registry [`ModelEntry`] into the compact [`ModelSelection`] the worker consumes.
fn model_entry_to_selection(entry: &ModelEntry) -> ModelSelection {
    let target = match &entry.kind {
        ModelTargetKind::LocalHuggingFace {
            repo_id,
            local_path,
        } => ModelTarget::LocalHuggingFace {
            repo_id: repo_id.clone(),
            local_path: local_path
                .as_ref()
                .map(|p| p.to_string_lossy().into_owned()),
            ready: matches!(
                entry.status,
                crate::domain::model_registry::ModelStatus::Ready
            ),
        },
        ModelTargetKind::ExternalApi {
            endpoint_url,
            api_key,
        } => ModelTarget::ExternalApi {
            endpoint_url: endpoint_url.clone(),
            api_key: api_key.clone(),
        },
    };
    ModelSelection {
        id: entry.id.clone(),
        name: entry.name.clone(),
        target,
    }
}
