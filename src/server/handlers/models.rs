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
        // A unique-name violation is the common case (the model is already registered) — show a
        // clear, styled message rather than a raw error string.
        let msg = e.to_string();
        let friendly = if msg.contains("already taken") {
            "A model or API with this name is already registered. Pick a different display name, or use the existing entry below."
        } else {
            "Could not register the model. Please check the details and try again."
        };
        return (
            StatusCode::CONFLICT,
            Html(format!(
                r#"<div class="p-3 bg-amber-900/40 border border-amber-500 text-amber-200 text-xs rounded-lg">{friendly}</div>"#
            )),
        )
            .into_response();
    }

    Html(r#"<div class="p-3 bg-emerald-900/40 text-emerald-200 text-xs rounded-lg">Model/API Registered Successfully!</div>"#).into_response()
}

/// Returns the registered models as JSON for populating generation model selectors.
///
/// Shape: `[{ "id", "name", "class", "kind": "local"|"external", "ready": bool }]`. Only models
/// usable for generation are relevant to the caller; the UI can filter by `class` and `ready`.
pub async fn list_models_json_handler(State(state): State<AppState>) -> Response {
    match state.cache.l2().list_models() {
        Ok(models) => {
            let items: Vec<_> = models
                .iter()
                .map(|m| {
                    let (kind, ready) = match &m.kind {
                        ModelTargetKind::LocalHuggingFace { .. } => {
                            ("local", matches!(m.status, ModelStatus::Ready))
                        }
                        // External APIs are always "ready" to call.
                        ModelTargetKind::ExternalApi { .. } => ("external", true),
                    };
                    serde_json::json!({
                        "id": m.id,
                        "name": m.name,
                        "class": m.class.as_str(),
                        "kind": kind,
                        "ready": ready,
                    })
                })
                .collect();
            axum::Json(items).into_response()
        }
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

/// Triggers background downloading of local model files.
///
/// Guards against duplicate downloads: if the model is already `Downloading` or already `Ready`,
/// the request is rejected with `409 Conflict` instead of spawning a second concurrent task that
/// would corrupt the on-disk file. This is the server-side half of the "don't download twice" fix.
pub async fn trigger_download_handler(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Response {
    let l2 = state.cache.l2();

    match l2.get_model(&id) {
        Ok(Some(entry)) => {
            if matches!(entry.kind, ModelTargetKind::ExternalApi { .. }) {
                return (
                    StatusCode::BAD_REQUEST,
                    "External API targets are not downloadable.",
                )
                    .into_response();
            }
            match &entry.status {
                ModelStatus::Downloading { progress_pct } => {
                    return (
                        StatusCode::CONFLICT,
                        format!("Model is already downloading ({progress_pct:.0}%)."),
                    )
                        .into_response();
                }
                ModelStatus::Ready => {
                    return (StatusCode::CONFLICT, "Model is already downloaded.").into_response();
                }
                _ => {}
            }
        }
        Ok(None) => return (StatusCode::NOT_FOUND, "Model not found.").into_response(),
        Err(e) => return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }

    // Optimistically flip status to Downloading(0%) *before* spawning, so a second near-simultaneous
    // click observes the Downloading state above and is rejected (closes the double-click race).
    if let Ok(Some(mut entry)) = l2.get_model(&id) {
        entry.status = ModelStatus::Downloading { progress_pct: 0.0 };
        let _ = l2.save_model(&entry);
    }

    let downloader = ModelDownloader::new(state.cache.clone(), "./data/models");
    downloader.spawn_download_task(id);

    (StatusCode::ACCEPTED, "Download started in background").into_response()
}

/// Returns the live download status of a model as JSON, for real-time progress polling.
///
/// Response shape: `{ "id", "status": "downloading|ready|not_downloaded|error|missing",
/// "progress_pct": <number|null>, "message": <string|null> }`.
pub async fn model_status_handler(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Response {
    match state.cache.l2().get_model(&id) {
        Ok(Some(entry)) => {
            let (status, progress, message) = match &entry.status {
                ModelStatus::Ready => ("ready", Some(100.0f32), None),
                ModelStatus::NotDownloaded => ("not_downloaded", None, None),
                ModelStatus::Downloading { progress_pct } => {
                    ("downloading", Some(*progress_pct), None)
                }
                ModelStatus::MissingOrUnreachable(m) => ("missing", None, Some(m.clone())),
                ModelStatus::Error(m) => ("error", None, Some(m.clone())),
            };
            axum::Json(serde_json::json!({
                "id": entry.id,
                "status": status,
                "progress_pct": progress,
                "message": message,
            }))
            .into_response()
        }
        Ok(None) => (StatusCode::NOT_FOUND, "Model not found.").into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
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
