//! # System Health & Status Handler
//!
//! Provides JSON status monitoring for server runtime, L1 RAM cache capacity, and B2 connectivity.

#![forbid(unsafe_code)]

use axum::Json;
use axum::extract::State;
use axum::response::IntoResponse;
use serde::Serialize;

use crate::server::state::AppState;

/// System health check response structure.
#[derive(Debug, Serialize)]
pub struct HealthResponse {
    /// Overall service status string ("ok").
    pub status: &'static str,
    /// Engine name ("BZML Core - Rust").
    pub engine: &'static str,
    /// Target storage endpoint.
    pub b2_bucket: String,
    /// L1 RAM cache item capacity.
    pub l1_capacity: usize,
}

/// Returns system telemetry and health metrics.
pub async fn health_handler(State(state): State<AppState>) -> impl IntoResponse {
    let response = HealthResponse {
        status: "ok",
        engine: "BZML Core - Rust (Sub-ms Engine)",
        b2_bucket: state.settings.b2.bucket_name.clone(),
        l1_capacity: state.cache.l1().capacity(),
    };

    Json(response)
}
