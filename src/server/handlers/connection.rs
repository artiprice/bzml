//! # Multi-Connection Bucket Handlers
//!
//! Manages **several** live Backblaze B2 connections at once, entered directly in the UI (no `.env`
//! required). Users can add multiple buckets, switch which one is active, operate on a specific
//! connection by id, and disconnect individual connections — all without restarting the server.
//!
//! Endpoints:
//! * `POST   /api/v1/connection`              — add/replace a connection (validates creds, makes active)
//! * `GET    /api/v1/connection/status`       — active connection summary (back-compat)
//! * `GET    /api/v1/connections`             — list all connections (JSON)
//! * `POST   /api/v1/connections/{id}/activate` — switch the active connection
//! * `DELETE /api/v1/connections/{id}`        — disconnect one connection

#![forbid(unsafe_code)]

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use serde::Deserialize;

use crate::config::B2Config;
use crate::server::state::AppState;
use crate::storage::{B2StorageClient, ConnectionEntry, ConnectionRegistry};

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

/// Adds (or replaces) a B2 connection and makes it active, keeping any other connections intact.
///
/// Validates the credentials with a cheap bounded listing call before committing. Returns an HTMX
/// status partial for inline display in the modal.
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
        endpoint_url: endpoint_url.clone(),
        region: region.clone(),
    };

    let client = match B2StorageClient::new(&config) {
        Ok(client) => client,
        Err(e) => return error_partial(&format!("Invalid connection details: {e}")),
    };

    // Validate credentials with a cheap, bounded listing call before registering.
    match client.list_keys(None, Some(1)).await {
        Ok(_) => {
            let bucket = client.bucket_name().to_string();
            let entry = ConnectionEntry {
                id: ConnectionRegistry::id_for_bucket(&bucket),
                bucket_name: bucket.clone(),
                endpoint_url,
                region,
                client,
            };
            state.connections().insert(entry);
            let total = state.connections().len();
            success_partial(&bucket, total)
        }
        Err(e) => error_partial(&format!(
            "Could not reach the bucket with those credentials: {e}"
        )),
    }
}

/// Returns a summary of the active connection (kept for back-compat with the status badge).
pub async fn connection_status_handler(State(state): State<AppState>) -> Response {
    let connected = state.is_connected();
    let bucket = state.connected_bucket().unwrap_or_default();
    axum::Json(serde_json::json!({
        "connected": connected,
        "bucket": bucket,
        "count": state.connections().len(),
    }))
    .into_response()
}

/// Lists all registered connections (JSON array), with the active one flagged.
pub async fn list_connections_handler(State(state): State<AppState>) -> Response {
    axum::Json(state.connections().list()).into_response()
}

/// Switches the active connection to the given id.
pub async fn activate_connection_handler(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Response {
    if state.connections().set_active(&id) {
        let bucket = state.connected_bucket().unwrap_or_default();
        axum::Json(serde_json::json!({ "active": id, "bucket": bucket })).into_response()
    } else {
        (
            StatusCode::NOT_FOUND,
            format!("No connection with id '{id}'"),
        )
            .into_response()
    }
}

/// Disconnects a single connection by id. If it was active, another is promoted automatically.
pub async fn disconnect_connection_handler(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Response {
    if state.connections().remove(&id) {
        axum::Json(serde_json::json!({
            "removed": id,
            "remaining": state.connections().len(),
            "active": state.connections().active_id(),
        }))
        .into_response()
    } else {
        (
            StatusCode::NOT_FOUND,
            format!("No connection with id '{id}'"),
        )
            .into_response()
    }
}

/// Green success partial for the connection modal.
fn success_partial(bucket: &str, total: usize) -> Response {
    let others = total.saturating_sub(1);
    let suffix = if others > 0 {
        format!(" You now have {total} connections; switch between them in the sidebar.")
    } else {
        String::new()
    };
    Html(format!(
        r#"<div class="p-3 bg-emerald-900/40 border border-emerald-500 text-emerald-200 text-xs rounded-lg flex items-center gap-2">
            <span>&#10003;</span>
            <span>Connected to bucket <strong>{bucket}</strong> and made it active.{suffix}</span>
        </div>"#
    ))
    .into_response()
}

/// Red error partial for the connection modal.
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
