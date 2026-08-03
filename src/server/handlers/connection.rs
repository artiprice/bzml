//! # Runtime Bucket Connection Handler
//!
//! Connects (or reconnects) the engine to a Backblaze B2 bucket using credentials entered directly
//! in the UI — no `.env` file required. On success the shared, hot-swappable storage client is
//! atomically replaced, so both the HTTP handlers and the background batcher immediately use the
//! new bucket. A lightweight `list_keys` call validates the credentials before the swap.

#![forbid(unsafe_code)]

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use serde::Deserialize;

use crate::config::B2Config;
use crate::server::state::AppState;
use crate::storage::B2StorageClient;

/// Form payload for connecting to a bucket from the UI.
#[derive(Debug, Deserialize)]
pub struct ConnectRequest {
    /// B2 Key ID / account ID.
    pub key_id: String,
    /// B2 Application Key (secret).
    pub application_key: String,
    /// Target bucket name.
    pub bucket_name: String,
    /// Optional S3 endpoint (defaults to the eu-central-003 host if blank).
    pub endpoint_url: Option<String>,
    /// Optional region (defaults to eu-central-003 if blank).
    pub region: Option<String>,
}

/// Attempts a live bucket connection and swaps in the new client on success.
///
/// Returns an HTMX status partial (success or error) suitable for inline display in the modal.
pub async fn connect_bucket_handler(
    State(state): State<AppState>,
    axum::extract::Form(payload): axum::extract::Form<ConnectRequest>,
) -> Response {
    let endpoint_url = payload
        .endpoint_url
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "s3.eu-central-003.backblazeb2.com".to_string());
    let region = payload
        .region
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "eu-central-003".to_string());

    let config = B2Config {
        key_id: payload.key_id.trim().to_string(),
        application_key: payload.application_key.trim().to_string(),
        bucket_name: payload.bucket_name.trim().to_string(),
        endpoint_url,
        region,
    };

    let client = match B2StorageClient::new(&config) {
        Ok(client) => client,
        Err(e) => return error_partial(&format!("Invalid connection details: {e}")),
    };

    // Validate the credentials with a cheap, bounded listing call before committing the swap.
    match client.list_keys(None, Some(1)).await {
        Ok(_) => {
            let bucket = client.bucket_name().to_string();
            state.set_storage(client);
            Html(format!(
                r#"<div class="p-3 bg-emerald-900/40 border border-emerald-500 text-emerald-200 text-xs rounded-lg flex items-center gap-2">
                    <span>&#10003;</span>
                    <span>Connected to bucket <strong>{bucket}</strong>. The library now serves this bucket.</span>
                </div>"#
            ))
            .into_response()
        }
        Err(e) => error_partial(&format!(
            "Could not reach the bucket with those credentials: {e}"
        )),
    }
}

/// Returns a status JSON describing whether a bucket is currently connected (for UI badges).
pub async fn connection_status_handler(State(state): State<AppState>) -> Response {
    let connected = state.is_connected();
    let bucket = state.connected_bucket().unwrap_or_default();
    axum::Json(serde_json::json!({
        "connected": connected,
        "bucket": bucket,
    }))
    .into_response()
}

/// Renders a red error status partial for the connection modal.
fn error_partial(message: &str) -> Response {
    (
        StatusCode::OK, // HTMX swaps the partial regardless; the message conveys failure.
        Html(format!(
            r#"<div class="p-3 bg-red-900/40 border border-red-500 text-red-200 text-xs rounded-lg flex items-center gap-2">
                <span>&#9888;</span>
                <span>{message}</span>
            </div>"#
        )),
    )
        .into_response()
}
