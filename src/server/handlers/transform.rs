//! # AI Transformation Handler
//!
//! Submits generative AI requests to the dynamic batcher actor and returns updated HTMX cards.

#![forbid(unsafe_code)]

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use serde::Deserialize;

use crate::domain::{AssetId, TransformationKind};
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

    match state
        .batcher
        .submit(asset_id, transformation, payload.prompt)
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
