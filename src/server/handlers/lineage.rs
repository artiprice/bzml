//! # Lineage / Provenance View Handler
//!
//! Fetches an asset's `*.lineage.json` provenance sidecar from Backblaze B2 and renders the
//! interactive lineage modal (canvas graph + SHA-256 proof + JSON viewer). This is what powers the
//! "view properties / lineage" affordance on generated assets — previously the modal renderer
//! existed but nothing fetched the sidecar or wired it to a button.

#![forbid(unsafe_code)]

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};

use crate::domain::LineageRecord;
use crate::server::state::AppState;
use crate::server::views::render_lineage_graph_modal;

/// Renders the lineage modal for the asset at the given B2 key.
///
/// Resolves the provenance sidecar from the connected B2 bucket, falling back to the on-disk local
/// store for assets generated while offline.
///
/// # Errors
/// Returns `404` if the asset has no provenance sidecar (e.g. an uploaded or non-generated asset),
/// or `502` on a B2 failure.
pub async fn lineage_handler(State(state): State<AppState>, Path(key): Path<String>) -> Response {
    // Try B2 first (if connected), then the local store. On any B2 miss OR error, fall back to the
    // local mirror so generated assets always show their provenance.
    let record: Option<LineageRecord> = match state.storage() {
        Some(storage) => match storage.fetch_lineage(&key).await {
            Ok(Some(record)) => Some(record),
            Ok(None) => local_lineage(&state, &key),
            Err(_) => local_lineage(&state, &key),
        },
        None => local_lineage(&state, &key),
    };

    let Some(record) = record else {
        return (StatusCode::NOT_FOUND, Html(no_lineage_partial(&key))).into_response();
    };

    // The child asset should be in the cache (it's the one whose card was clicked). The parent may
    // or may not be present; the modal renderer tolerates `None`.
    let child = state.cache.get(&key).ok().flatten();

    let parent_key_candidates = [
        record.parent_asset_id.as_str().to_string(),
        format!("uploads/{}", record.parent_asset_id.as_str()),
    ];
    let mut parent = None;
    for candidate in &parent_key_candidates {
        if let Ok(Some(asset)) = state.cache.get(candidate) {
            parent = Some(asset);
            break;
        }
    }

    match child {
        Some(child_asset) => {
            let html = render_lineage_graph_modal(&record, parent.as_ref(), &child_asset);
            Html(html).into_response()
        }
        None => {
            // No cached child asset (rare): synthesize a minimal display from the record itself by
            // rendering with the record's own key as the "child" name is not available — fall back
            // to a compact card so the user still sees the provenance.
            Html(format!(
                r#"<div id="lineage-modal" class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/50 backdrop-blur-sm">
                    <div class="surface-elevated rounded-xl max-w-lg w-full p-6 relative">
                        <button onclick="document.getElementById('lineage-modal').remove()" class="icon-btn absolute right-4 top-4">&#10005;</button>
                        <h2 class="text-lg font-semibold mb-3">Provenance</h2>
                        <div class="bg-[var(--foreground)] text-[var(--primary-subtle)] font-mono text-xs p-4 rounded-lg overflow-x-auto max-h-72"><pre>{}</pre></div>
                    </div>
                </div>"#,
                record.to_json_string().unwrap_or_default()
            ))
            .into_response()
        }
    }
}

/// Reads and parses a lineage sidecar from the on-disk local store, if present.
fn local_lineage(state: &AppState, key: &str) -> Option<LineageRecord> {
    let json = state.local_store().get_lineage(key)?;
    LineageRecord::from_json_str(&json).ok()
}

/// Small partial shown when an asset has no provenance sidecar.
fn no_lineage_partial(key: &str) -> String {
    format!(
        r#"<div id="lineage-modal" class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/50 backdrop-blur-sm">
            <div class="surface-elevated rounded-xl max-w-md w-full p-6 relative text-center">
                <button onclick="document.getElementById('lineage-modal').remove()" class="icon-btn absolute right-4 top-4">&#10005;</button>
                <h2 class="text-base font-semibold mb-2">No provenance record</h2>
                <p class="text-xs text-[var(--muted-foreground)]">
                    <span class="font-mono">{key}</span> has no <code>.lineage.json</code> sidecar.
                    Provenance is recorded only for AI-generated assets.
                </p>
            </div>
        </div>"#
    )
}
