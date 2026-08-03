//! # Model Manager Web Handlers
//!
//! HTMX and JSON endpoints for registering HF repos, custom API endpoints, and downloading models.

#![forbid(unsafe_code)]

use std::time::{SystemTime, UNIX_EPOCH};

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use serde::Deserialize;

use crate::domain::model_registry::{ModelClass, ModelEntry, ModelStatus, ModelTargetKind};
use crate::orchestrator::downloader::ModelDownloader;
use crate::server::state::AppState;
use crate::server::views::models::render_model_manager_modal;

/// Request payload for adding a new AI model or custom API endpoint.
#[derive(Debug, Deserialize)]
pub struct AddModelRequest {
    /// Unique display name for the model/API.
    pub name: String,
    /// Functional modality class (e.g. "text_to_image").
    pub class: String,
    /// Target execution type ("local_hf" or "external_api").
    pub target_type: String,
    /// Hugging Face repository ID or remote API URL.
    pub repo_or_url: String,
    /// Optional API key or bearer token for external endpoints.
    pub api_key: Option<String>,
}

/// Renders the Model & API Manager HTMX Modal.
pub async fn get_model_manager_handler(State(state): State<AppState>) -> Response {
    // Execute disk path validation check on open
    let _ = state.cache.l2().verify_and_sync_model_paths();

    let models = state.cache.l2().list_models().unwrap_or_default();
    let html = render_model_manager_modal(&models);
    Html(html).into_response()
}

/// Registers a new Hugging Face repo or Custom API endpoint.
pub async fn add_model_handler(
    State(state): State<AppState>,
    axum::extract::Form(payload): axum::extract::Form<AddModelRequest>,
) -> Response {
    let name = match ModelEntry::validate_name(&payload.name) {
        Ok(n) => n,
        Err(e) => return (StatusCode::BAD_REQUEST, e.to_string()).into_response(),
    };

    let class: ModelClass = match payload.class.parse() {
        Ok(c) => c,
        Err(e) => return (StatusCode::BAD_REQUEST, e.to_string()).into_response(),
    };

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let id = format!("mdl_{now}_{}", uuid::Uuid::new_v4().simple());

    let (kind, status) = if payload.target_type == "external_api" {
        (
            ModelTargetKind::ExternalApi {
                endpoint_url: payload.repo_or_url.trim().to_string(),
                api_key: payload.api_key.filter(|k| !k.trim().is_empty()),
            },
            ModelStatus::Ready,
        )
    } else {
        (
            ModelTargetKind::LocalHuggingFace {
                repo_id: payload.repo_or_url.trim().to_string(),
                local_path: None,
            },
            ModelStatus::NotDownloaded,
        )
    };

    let entry = ModelEntry {
        id,
        name,
        class,
        kind,
        status,
        registered_at_unix: now,
    };

    if let Err(e) = state.cache.l2().save_model(&entry) {
        return (StatusCode::CONFLICT, e.to_string()).into_response();
    }

    Html(r#"<div class="p-3 bg-emerald-900/40 text-emerald-200 text-xs rounded-lg">Model/API Registered Successfully!</div>"#).into_response()
}

/// Triggers background downloading of local model files.
pub async fn trigger_download_handler(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Response {
    let downloader = ModelDownloader::new(state.cache.clone(), "./data/models");
    downloader.spawn_download_task(id);

    (StatusCode::ACCEPTED, "Download started in background").into_response()
}

/// Deletes a model registration entry.
pub async fn delete_model_handler(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Response {
    if let Err(e) = state.cache.l2().delete_model(&id) {
        return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response();
    }
    StatusCode::OK.into_response()
}
