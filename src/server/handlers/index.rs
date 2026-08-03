//! # Index Page Handler
//!
//! Renders the primary Single Page Interface HTML shell with shadcn/ui-style aesthetics.

#![forbid(unsafe_code)]

use axum::extract::State;
use axum::response::{Html, IntoResponse};

use crate::server::state::AppState;
use crate::server::views::render_index_page;

/// Serves the root HTML document with the shadcn/ui-style UI.
pub async fn index_handler(State(_state): State<AppState>) -> impl IntoResponse {
    let html_content = render_index_page();
    Html(html_content)
}
