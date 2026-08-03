//! # Bucket Sync Handler
//!
//! Scans the configured B2 bucket for objects not yet known to the local cache and imports
//! them as library entries, so pre-existing real bucket contents (uploaded some other way)
//! become visible in BZML rather than only assets created through the transform pipeline.

#![forbid(unsafe_code)]

use std::time::{SystemTime, UNIX_EPOCH};

use axum::Json;
use axum::extract::State;
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use tracing::warn;

use crate::domain::{Asset, AssetId, AssetKind};
use crate::server::state::AppState;

/// Summary of a completed bucket sync pass.
#[derive(Debug, Serialize)]
pub struct SyncResponse {
    /// Objects scanned in the bucket, excluding `.lineage.json` sidecars.
    pub total_scanned: usize,
    /// Objects newly imported into the local cache.
    pub imported: usize,
    /// Objects already present in the local cache (left untouched).
    pub skipped: usize,
    /// Objects that failed to import (metadata fetch or cache write error).
    pub failed: usize,
}

/// Scans the bucket and imports any object not already represented in the local cache.
///
/// Each newly discovered key gets a real `HEAD` request for its content type/length, so
/// imported entries carry accurate metadata rather than guesses.
pub async fn sync_bucket_handler(State(state): State<AppState>) -> Response {
    let Some(storage) = state.storage() else {
        return (
            axum::http::StatusCode::SERVICE_UNAVAILABLE,
            "No Backblaze B2 bucket is connected. Connect a bucket before syncing.",
        )
            .into_response();
    };

    let keys = match storage.list_keys(None, None).await {
        Ok(keys) => keys,
        Err(e) => {
            return (
                axum::http::StatusCode::BAD_GATEWAY,
                format!("Failed to list bucket objects: {e}"),
            )
                .into_response();
        }
    };

    let mut summary = SyncResponse {
        total_scanned: keys.len(),
        imported: 0,
        skipped: 0,
        failed: 0,
    };

    for key in keys {
        let already_known = matches!(state.cache.l2().get(&key), Ok(Some(_)));
        if already_known {
            summary.skipped += 1;
            continue;
        }

        match import_object(&state, &storage, &key).await {
            Ok(()) => summary.imported += 1,
            Err(e) => {
                warn!("Failed to import bucket object '{key}' during sync: {e}");
                summary.failed += 1;
            }
        }
    }

    Json(summary).into_response()
}

/// Fetches real metadata for a single bucket object and inserts it into the cache as a new
/// library entry.
async fn import_object(
    state: &AppState,
    storage: &crate::storage::B2StorageClient,
    key: &str,
) -> Result<(), String> {
    let metadata = storage
        .head_asset(key)
        .await
        .map_err(|e| format!("HEAD request failed: {e}"))?;

    let filename = key
        .rsplit('/')
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or(key)
        .to_string();

    let kind = AssetKind::from_mime_type(&metadata.mime_type);

    let asset_id = AssetId::new(format!("synced:{key}"))
        .map_err(|e| format!("Invalid synced asset id for key '{key}': {e}"))?;

    let created_at_unix_timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let asset = Asset {
        id: asset_id,
        b2_bucket: storage.bucket_name().to_string(),
        b2_key: key.to_string(),
        filename,
        kind,
        metadata,
        created_at_unix_timestamp,
    };

    state
        .cache
        .insert(key.to_string(), asset)
        .map_err(|e| format!("Cache insert failed: {e}"))
}
