//! # Asset View / Download Handler
//!
//! Streams asset bytes **through the server** so any asset kind (image, video, audio, PDF, text,
//! ...) renders inline in the app UI — no new browser tab, no external presigned-URL round trip.
//!
//! Two behaviours on the same object key:
//! * default (`/api/v1/assets/open/{key}`): inline `Content-Disposition`, for embedding in the
//!   in-UI viewer via `<img>` / `<video>` / `<iframe>` / fetch.
//! * `?download=1`: attachment `Content-Disposition`, so the browser saves the file with its
//!   original name — this is the working "download" affordance.

#![forbid(unsafe_code)]

use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;

use crate::server::state::AppState;

/// Query options for the view/download endpoint.
#[derive(Debug, Deserialize, Default)]
pub struct ViewQuery {
    /// When truthy (`1`/`true`), serve as a download attachment instead of inline.
    #[serde(default)]
    pub download: Option<String>,
}

/// Serves an object's bytes inline (default) or as a download attachment (`?download=1`).
///
/// # Errors
/// Returns `503` if no bucket is connected, `404` if the object is absent, or `502` on other B2
/// failures.
pub async fn open_asset_handler(
    State(state): State<AppState>,
    Path(key): Path<String>,
    Query(query): Query<ViewQuery>,
) -> Response {
    // Resolve the bytes: prefer the connected B2 bucket; fall back to the on-disk local store so
    // assets generated/uploaded while offline are still viewable.
    let resolved: Option<(Vec<u8>, String)> = match state.storage() {
        Some(storage) => match storage.download_object(&key).await {
            Ok(pair) => Some(pair),
            Err(crate::storage::StorageError::ObjectNotFound(_)) => {
                // Not in the bucket — maybe it was created offline; try the local store.
                state.local_store().get_blob(&key)
            }
            Err(e) => {
                return (
                    StatusCode::BAD_GATEWAY,
                    format!("Failed to fetch asset '{key}': {e}"),
                )
                    .into_response();
            }
        },
        None => state.local_store().get_blob(&key),
    };

    let Some((bytes, content_type)) = resolved else {
        return (StatusCode::NOT_FOUND, format!("Asset '{key}' not found")).into_response();
    };

    let filename = key
        .rsplit('/')
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or("asset");
    let is_download = matches!(
        query.download.as_deref(),
        Some("1") | Some("true") | Some("yes")
    );
    let disposition = if is_download {
        format!("attachment; filename=\"{}\"", sanitize_filename(filename))
    } else {
        format!("inline; filename=\"{}\"", sanitize_filename(filename))
    };

    let mut response = Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, content_type)
        .header(header::CONTENT_DISPOSITION, disposition)
        // Allow the browser to range-request media (seek in video/audio).
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CACHE_CONTROL, "private, max-age=60")
        .body(Body::from(bytes))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response());

    response
        .headers_mut()
        .entry(header::X_CONTENT_TYPE_OPTIONS)
        .or_insert_with(|| header::HeaderValue::from_static("nosniff"));
    response
}

/// Strips characters that would break a `Content-Disposition` filename or enable header injection.
fn sanitize_filename(name: &str) -> String {
    name.chars()
        .filter(|c| !matches!(c, '"' | '\\' | '\r' | '\n'))
        .take(200)
        .collect()
}
