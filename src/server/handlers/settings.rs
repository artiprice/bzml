//! # Dynamic Runtime Settings Handler
//!
//! Updates the full set of Genblaze provider API keys on the fly from the UI Settings modal, so a
//! user can switch on cloud generation without restarting the server. Only non-empty submitted
//! fields overwrite existing keys, so leaving a field blank preserves whatever was set before.

#![forbid(unsafe_code)]

use axum::extract::State;
use axum::response::{Html, IntoResponse};
use serde::Deserialize;

use crate::server::state::AppState;

/// Request form payload for updating runtime API keys (all optional).
#[derive(Debug, Deserialize, Default)]
pub struct UpdateKeysRequest {
    /// `OPENAI_API_KEY`.
    pub openai_api_key: Option<String>,
    /// `GMI_API_KEY`.
    pub gmi_api_key: Option<String>,
    /// `REPLICATE_API_TOKEN`.
    pub replicate_api_token: Option<String>,
    /// `ELEVENLABS_API_KEY`.
    pub elevenlabs_api_key: Option<String>,
    /// `GEMINI_API_KEY`.
    pub gemini_api_key: Option<String>,
    /// `RUNWAYML_API_SECRET`.
    pub runway_api_secret: Option<String>,
    /// `LUMAAI_API_KEY`.
    pub luma_api_key: Option<String>,
    /// `STABILITY_API_KEY`.
    pub stability_api_key: Option<String>,
}

/// Updates runtime provider keys and returns an HTMX status partial reflecting the new state.
pub async fn update_settings_handler(
    State(state): State<AppState>,
    axum::extract::Form(payload): axum::extract::Form<UpdateKeysRequest>,
) -> impl IntoResponse {
    let mut updated = 0usize;

    if let Ok(mut keys) = state.runtime_keys.write() {
        let mut apply = |field: &mut Option<String>, value: Option<String>| {
            if let Some(v) = value {
                let trimmed = v.trim().to_string();
                if !trimmed.is_empty() {
                    *field = Some(trimmed);
                    updated += 1;
                }
            }
        };

        apply(&mut keys.openai_api_key, payload.openai_api_key);
        apply(&mut keys.gmi_api_key, payload.gmi_api_key);
        apply(&mut keys.replicate_api_token, payload.replicate_api_token);
        apply(&mut keys.elevenlabs_api_key, payload.elevenlabs_api_key);
        apply(&mut keys.gemini_api_key, payload.gemini_api_key);
        apply(&mut keys.runway_api_secret, payload.runway_api_secret);
        apply(&mut keys.luma_api_key, payload.luma_api_key);
        apply(&mut keys.stability_api_key, payload.stability_api_key);
    }

    let message = if updated == 0 {
        "No keys changed. Enter at least one provider key to enable cloud generation.".to_string()
    } else {
        format!(
            "{updated} provider key{} updated. Genblaze cloud generation is now active.",
            if updated == 1 { "" } else { "s" }
        )
    };

    Html(format!(
        r#"<div class="p-3 bg-emerald-900/40 border border-emerald-500 text-emerald-200 text-xs rounded-lg flex items-center space-x-2">
            <span>&#10003;</span>
            <span>{message}</span>
        </div>"#
    ))
}
