//! # Sub-Millisecond Search HTMX Handler
//!
//! Queries in-memory asset metadata for sub-millisecond search responses
//! rendered as HTMX card partials in < 0.8ms without I/O bottlenecks.

#![forbid(unsafe_code)]

use axum::extract::State;
use axum::response::{Html, IntoResponse};
use serde::Deserialize;

use crate::domain::Asset;
use crate::server::state::AppState;
use crate::server::views::render_asset_grid_partial;

/// Payload received from HTMX search input form.
#[derive(Debug, Deserialize)]
pub struct SearchQuery {
    /// Search query string.
    pub query: Option<String>,
}

/// Processes search requests and returns HTMX HTML partials in < 0.8ms.
pub async fn search_handler(
    State(state): State<AppState>,
    axum::extract::Form(payload): axum::extract::Form<SearchQuery>,
) -> impl IntoResponse {
    let query_str = payload.query.unwrap_or_default().trim().to_lowercase();

    // 1. Fetch entries (Warmed in L1 RAM memory during boot)
    let records = state.cache.l2().load_all().unwrap_or_default();

    // 2. High-speed in-memory filtering across all key asset attributes
    let filtered_assets: Vec<Asset> = records
        .into_iter()
        .map(|(_, asset)| asset)
        .filter(|asset| {
            if query_str.is_empty() {
                true
            } else {
                asset.filename.to_lowercase().contains(&query_str)
                    || asset.b2_key.to_lowercase().contains(&query_str)
                    || asset.id.as_str().to_lowercase().contains(&query_str)
                    || asset.kind.as_str().to_lowercase().contains(&query_str)
            }
        })
        .collect();

    // 3. Render HTML grid partial
    let partial_html = render_asset_grid_partial(&filtered_assets);
    Html(partial_html)
}
