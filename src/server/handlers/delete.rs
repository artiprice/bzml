//! # Asset Deletion Handler
//!
//! Removes an asset from the tiered cache and best-effort deletes the underlying B2 object.

#![forbid(unsafe_code)]

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use tracing::warn;

use crate::server::state::AppState;

/// Deletes an asset by its B2 object key (cache tiers first, then a best-effort remote delete).
///
/// The cache removal is what the UI actually reflects, so it determines the response status.
/// A failed remote B2 delete is logged but does not fail the request — this pipeline's assets
/// are not always guaranteed to exist as real B2 objects (e.g. demo/synthetic entries), and the
/// cache is the source of truth for what the library displays.
pub async fn delete_asset_handler(
    State(state): State<AppState>,
    Path(key): Path<String>,
) -> Response {
    if let Err(e) = state.cache.remove(&key) {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Failed to remove asset from cache: {e}"),
        )
            .into_response();
    }

    // Best-effort remote delete only when a bucket is connected; the cache removal above is the
    // source of truth for what the library shows.
    if let Some(storage) = state.storage() {
        if let Err(e) = storage.delete_object(&key).await {
            warn!("B2 object delete failed for '{key}' (local cache entry already removed): {e}");
        }
    }

    StatusCode::OK.into_response()
}
