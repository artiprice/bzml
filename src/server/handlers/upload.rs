//! # Asset Upload Handler
//!
//! Accepts `multipart/form-data` uploads (documents, images, video, audio, ...) from the UI, stores
//! each file in the connected Backblaze B2 bucket under an `uploads/` prefix, records it in the
//! tiered cache with accurate metadata, and returns the rendered asset card(s) for immediate display.
//!
//! MIME type is resolved by sniffing the leading bytes (`infer`) and falling back to the filename
//! extension (`mime_guess`), so the in-UI viewer classifies each asset correctly regardless of how
//! the browser labelled it.

#![forbid(unsafe_code)]

use std::time::{SystemTime, UNIX_EPOCH};

use axum::extract::{Multipart, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};

use crate::domain::{Asset, AssetId, AssetKind, AssetMetadata};
use crate::server::state::AppState;
use crate::server::views::render_asset_card_partial;
use crate::util::sha256_hex;

/// Handles one or more uploaded files, returning concatenated asset-card HTML.
///
/// # Errors
/// Returns `503` if no bucket is connected, `400` on a malformed multipart body, or `502` if a B2
/// upload fails.
pub async fn upload_asset_handler(
    State(state): State<AppState>,
    mut multipart: Multipart,
) -> Response {
    // Uploads work with or without a connected bucket: with B2 they go to the bucket, without they
    // are stored on disk in the local store (still viewable in the UI).
    let storage = state.storage();

    let mut cards_html = String::new();
    let mut uploaded = 0usize;

    loop {
        let field = match multipart.next_field().await {
            Ok(Some(field)) => field,
            Ok(None) => break,
            Err(e) => {
                return (StatusCode::BAD_REQUEST, format!("Malformed upload: {e}")).into_response();
            }
        };

        // Only process file parts (those with a filename).
        let Some(original_name) = field.file_name().map(String::from) else {
            continue;
        };

        let declared_type = field.content_type().map(str::to_string);

        let bytes = match field.bytes().await {
            Ok(b) => b.to_vec(),
            Err(e) => {
                return (
                    StatusCode::BAD_REQUEST,
                    format!("Failed to read uploaded file '{original_name}': {e}"),
                )
                    .into_response();
            }
        };

        if bytes.is_empty() {
            continue;
        }

        let mime_type = resolve_mime(&bytes, &original_name, declared_type.as_deref());
        let kind = AssetKind::from_mime_type(&mime_type);

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);

        let safe_name = sanitize_component(&original_name);
        let asset_key = format!("uploads/{now}_{safe_name}");
        let asset_id_str = format!("upload_{now}_{}", uuid::Uuid::new_v4().simple());

        let asset_id = match AssetId::new(&asset_id_str) {
            Ok(id) => id,
            Err(e) => {
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("Invalid asset id: {e}"),
                )
                    .into_response();
            }
        };

        let checksum = sha256_hex(&bytes);
        let (width, height) = image_dimensions(&bytes, kind);

        let metadata = match AssetMetadata::new(
            width,
            height,
            None,
            mime_type.clone(),
            bytes.len() as u64,
            checksum,
        ) {
            Ok(m) => m,
            Err(e) => {
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("Metadata error: {e}"),
                )
                    .into_response();
            }
        };

        let bucket_label = match &storage {
            Some(storage) => {
                if let Err(e) = storage.upload_object(&asset_key, bytes, &mime_type).await {
                    return (
                        StatusCode::BAD_GATEWAY,
                        format!("Failed to upload '{original_name}' to B2: {e}"),
                    )
                        .into_response();
                }
                storage.bucket_name().to_string()
            }
            None => {
                // Offline: persist bytes to the local store so the asset is viewable.
                if let Err(e) = state.local_store().put_blob(&asset_key, &bytes, &mime_type) {
                    return (
                        StatusCode::INTERNAL_SERVER_ERROR,
                        format!("Failed to store '{original_name}' locally: {e}"),
                    )
                        .into_response();
                }
                "local".to_string()
            }
        };

        let asset = Asset {
            id: asset_id,
            b2_bucket: bucket_label,
            b2_key: asset_key.clone(),
            filename: original_name,
            kind,
            metadata,
            created_at_unix_timestamp: now,
        };

        if let Err(e) = state.cache.insert(asset_key, asset.clone()) {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Stored the asset but failed to record it in the cache: {e}"),
            )
                .into_response();
        }

        cards_html.push_str(&render_asset_card_partial(&asset));
        uploaded += 1;
    }

    if uploaded == 0 {
        return (StatusCode::BAD_REQUEST, "No files were uploaded.").into_response();
    }

    Html(cards_html).into_response()
}

/// Resolves a MIME type from content sniffing, then filename extension, then the declared type.
fn resolve_mime(bytes: &[u8], filename: &str, declared: Option<&str>) -> String {
    // 1. Content sniffing is the most trustworthy for real media/document bytes.
    if let Some(kind) = infer::get(bytes) {
        return kind.mime_type().to_string();
    }
    // 2. Fall back to the filename extension.
    let guess = mime_guess::from_path(filename).first_raw();
    if let Some(m) = guess {
        return m.to_string();
    }
    // 3. Finally trust the browser-declared type, else a generic binary type.
    declared
        .filter(|d| !d.trim().is_empty() && *d != "application/octet-stream")
        .unwrap_or("application/octet-stream")
        .to_string()
}

/// Extracts pixel dimensions for raster images (best-effort; `None` for non-images or on failure).
fn image_dimensions(bytes: &[u8], kind: AssetKind) -> (Option<u32>, Option<u32>) {
    if kind != AssetKind::Image {
        return (None, None);
    }
    match image::load_from_memory(bytes) {
        Ok(img) => (Some(img.width()), Some(img.height())),
        Err(_) => (None, None),
    }
}

/// Sanitizes a filename into a safe B2 key component (no path separators or control chars).
fn sanitize_component(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            'a'..='z' | 'A'..='Z' | '0'..='9' | '.' | '-' | '_' => c,
            _ => '_',
        })
        .take(120)
        .collect();
    if cleaned.is_empty() {
        "file".to_string()
    } else {
        cleaned
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_mime_prefers_content_sniffing() {
        // Minimal PNG signature — infer should recognise it regardless of a wrong filename/ext.
        let png = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0];
        let mime = resolve_mime(&png, "misleading.txt", Some("text/plain"));
        assert_eq!(mime, "image/png");
    }

    #[test]
    fn resolve_mime_falls_back_to_extension() {
        let data = b"col1,col2\n1,2\n";
        let mime = resolve_mime(data, "data.csv", None);
        assert!(mime.starts_with("text/csv"));
    }

    #[test]
    fn sanitize_component_strips_paths() {
        assert_eq!(
            sanitize_component("../../etc/passwd"),
            "_________etc_passwd"
        );
        assert_eq!(sanitize_component(""), "file");
    }
}
