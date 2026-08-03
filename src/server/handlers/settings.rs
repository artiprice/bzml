//! # Dynamic Runtime Settings Handler
//!
//! Updates the full set of Genblaze provider API keys on the fly from the UI Settings modal, so a
//! user can switch on cloud generation without restarting the server. Only non-empty submitted
//! fields overwrite existing keys, so leaving a field blank preserves whatever was set before.

#![forbid(unsafe_code)]

use std::collections::HashMap;

use axum::extract::{Query, State};
use axum::http::HeaderMap;
use axum::response::{Html, IntoResponse, Json};
use serde::{Deserialize, Serialize};

use crate::server::state::{AppState, RuntimeKeys};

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

/// Status of an individual Cloud AI Provider API key.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderKeyStatus {
    /// Provider display name.
    pub provider: String,
    /// Corresponding environment variable name.
    pub env_var: String,
    /// Whether the key is configured in state.
    pub configured: bool,
    /// Masked key string if configured (e.g. `sk-p••••3a4f`).
    pub masked_key: Option<String>,
}

/// Structured JSON response returned when GET `/api/v1/settings` is requested with JSON format.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettingsStatusResponse {
    /// Count of configured provider keys.
    pub configured_count: usize,
    /// Total count of supported cloud AI providers (8).
    pub total_providers: usize,
    /// Detailed provider status list.
    pub providers: Vec<ProviderKeyStatus>,
}

/// Helper function to produce a masked representation of an API key.
#[must_use]
pub fn mask_api_key(key: Option<&String>) -> Option<String> {
    key.and_then(|k| {
        let trimmed = k.trim();
        if trimmed.is_empty() {
            None
        } else if trimmed.len() <= 8 {
            Some("••••••••".to_string())
        } else {
            let prefix = &trimmed[..4];
            let suffix = &trimmed[trimmed.len() - 4..];
            Some(format!("{prefix}••••{suffix}"))
        }
    })
}

/// Builds statuses for all 8 supported Cloud AI providers.
#[must_use]
pub fn build_provider_statuses(keys: Option<&RuntimeKeys>) -> Vec<ProviderKeyStatus> {
    let get_status = |provider: &str, env_var: &str, key_opt: Option<&Option<String>>| {
        let key = key_opt.and_then(|k| k.as_ref());
        let configured = key.is_some_and(|k| !k.trim().is_empty());
        let masked_key = if configured { mask_api_key(key) } else { None };
        ProviderKeyStatus {
            provider: provider.to_string(),
            env_var: env_var.to_string(),
            configured,
            masked_key,
        }
    };

    vec![
        get_status("OpenAI", "OPENAI_API_KEY", keys.map(|k| &k.openai_api_key)),
        get_status(
            "Google Gemini",
            "GEMINI_API_KEY",
            keys.map(|k| &k.gemini_api_key),
        ),
        get_status(
            "ElevenLabs",
            "ELEVENLABS_API_KEY",
            keys.map(|k| &k.elevenlabs_api_key),
        ),
        get_status(
            "Replicate",
            "REPLICATE_API_TOKEN",
            keys.map(|k| &k.replicate_api_token),
        ),
        get_status(
            "RunwayML",
            "RUNWAYML_API_SECRET",
            keys.map(|k| &k.runway_api_secret),
        ),
        get_status("Luma AI", "LUMAAI_API_KEY", keys.map(|k| &k.luma_api_key)),
        get_status(
            "Stability AI",
            "STABILITY_API_KEY",
            keys.map(|k| &k.stability_api_key),
        ),
        get_status("GMI Cloud", "GMI_API_KEY", keys.map(|k| &k.gmi_api_key)),
    ]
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

    let keys_guard = state.runtime_keys.read().ok();
    let providers = build_provider_statuses(keys_guard.as_deref());
    let configured_count = providers.iter().filter(|p| p.configured).count();

    let status_bg = if updated == 0 {
        "bg-amber-900/40 border-amber-500 text-amber-200"
    } else {
        "bg-emerald-900/40 border-emerald-500 text-emerald-200"
    };

    let mut status_items_html = String::new();
    for p in &providers {
        let badge = if p.configured {
            let masked = p.masked_key.as_deref().unwrap_or("••••••••");
            format!(
                r#"<span class="text-[10px] px-2 py-0.5 rounded bg-emerald-950 text-emerald-400 border border-emerald-800 font-medium" title="{masked}">✓ Configured ({masked})</span>"#
            )
        } else {
            r#"<span class="text-[10px] px-2 py-0.5 rounded bg-amber-950 text-amber-400 border border-amber-800 font-medium">Not Set</span>"#.to_string()
        };

        status_items_html.push_str(&format!(
            r#"<div class="flex items-center justify-between py-1 border-b border-[var(--border)]/40 last:border-0">
                <span class="text-xs">{name} <span class="text-[10px] font-mono text-[var(--muted-foreground)]">({env_var})</span></span>
                {badge}
            </div>"#,
            name = p.provider,
            env_var = p.env_var,
            badge = badge
        ));
    }

    Html(format!(
        r#"<div class="space-y-2">
            <div class="p-3 {status_bg} border text-xs rounded-lg flex items-center space-x-2">
                <span>✓</span>
                <span>{message}</span>
            </div>
            <div class="p-3 bg-[var(--muted)]/40 rounded-lg border border-[var(--border)] text-xs space-y-1">
                <div class="text-[11px] font-semibold text-[var(--foreground)] mb-1 flex items-center justify-between">
                    <span>Provider Status Summary</span>
                    <span class="text-[10px] text-[var(--muted-foreground)]">{configured_count}/{total} Configured</span>
                </div>
                {status_items_html}
            </div>
        </div>"#,
        total = providers.len()
    ))
}

/// Returns current runtime key configuration status as an HTML partial or JSON structure.
pub async fn get_settings_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> impl IntoResponse {
    let keys_guard = state.runtime_keys.read().ok();
    let providers = build_provider_statuses(keys_guard.as_deref());
    let configured_count = providers.iter().filter(|p| p.configured).count();

    let wants_json = query
        .get("format")
        .is_some_and(|f| f.eq_ignore_ascii_case("json"))
        || headers
            .get(axum::http::header::ACCEPT)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|a| a.contains("application/json") && !a.contains("text/html"));

    if wants_json {
        let response = SettingsStatusResponse {
            configured_count,
            total_providers: providers.len(),
            providers,
        };
        return Json(response).into_response();
    }

    let badge = |configured: bool, masked: Option<&str>| {
        if configured {
            let masked_text = masked.unwrap_or("••••••••");
            format!(
                r#"<span class="text-[10px] px-2 py-0.5 rounded bg-emerald-950 text-emerald-400 border border-emerald-800 font-medium" title="{masked_text}">✓ Configured</span>"#
            )
        } else {
            r#"<span class="text-[10px] px-2 py-0.5 rounded bg-amber-950 text-amber-400 border border-amber-800 font-medium">Not Set</span>"#.to_string()
        }
    };

    let is_htmx_status_container =
        headers.get("hx-target").and_then(|v| v.to_str().ok()) == Some("#settings-status");

    if is_htmx_status_container {
        let mut status_items_html = String::new();
        for p in &providers {
            let b = badge(p.configured, p.masked_key.as_deref());
            status_items_html.push_str(&format!(
                r#"<div class="flex items-center justify-between py-1 border-b border-[var(--border)]/40 last:border-0">
                    <span class="text-xs">{name} <span class="text-[10px] font-mono text-[var(--muted-foreground)]">({env_var})</span></span>
                    {b}
                </div>"#,
                name = p.provider,
                env_var = p.env_var,
                b = b
            ));
        }

        return Html(format!(
            r#"<div class="p-3 bg-[var(--muted)]/40 rounded-lg border border-[var(--border)] text-xs space-y-1">
                <div class="text-[11px] font-semibold text-[var(--foreground)] mb-1 flex items-center justify-between">
                    <span>Provider Status Summary</span>
                    <span class="text-[10px] text-[var(--muted-foreground)]">{configured_count}/{total} Configured</span>
                </div>
                {status_items_html}
            </div>"#,
            total = providers.len()
        ))
        .into_response();
    }

    let find_badge = |env_var: &str| {
        providers.iter().find(|p| p.env_var == env_var).map_or_else(
            || badge(false, None),
            |p| badge(p.configured, p.masked_key.as_deref()),
        )
    };

    Html(format!(
        r#"<div id='settings-modal' class='fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/60 backdrop-blur-sm'>
            <div class='surface-elevated rounded-xl max-w-lg w-full p-6 relative overflow-hidden max-h-[90vh] flex flex-col'>
                <button onclick="document.getElementById('settings-modal').remove()" class='icon-btn absolute right-4 top-4' aria-label='Close'>✕</button>
                <h2 class='text-base font-semibold mb-1 flex items-center gap-2'>
                    <span>🔑</span>
                    <span>Cloud AI Provider API Keys & Tokens</span>
                </h2>
                <p class='text-xs text-[var(--muted-foreground)] mb-4'>
                    Enter API keys to enable remote cloud AI models (OpenAI, Gemini, ElevenLabs, Replicate, RunwayML, Luma, Stability, GMI).
                </p>

                <form hx-post='/api/v1/settings' hx-target='#settings-status' class='overflow-y-auto flex-1 pr-1 space-y-3.5'>
                    <div class='p-3 bg-[var(--muted)]/50 rounded-lg border border-[var(--border)] space-y-3'>
                        <div>
                            <div class='flex items-center justify-between mb-1'>
                                <label class='text-xs font-medium'>OpenAI API Key (OPENAI_API_KEY)</label>
                                {openai_badge}
                            </div>
                            <input type='password' name='openai_api_key' placeholder='sk-proj-...' class='field w-full px-3 py-1.5 text-xs rounded-md'>
                        </div>

                        <div>
                            <div class='flex items-center justify-between mb-1'>
                                <label class='text-xs font-medium'>Google Gemini API Key (GEMINI_API_KEY)</label>
                                {gemini_badge}
                            </div>
                            <input type='password' name='gemini_api_key' placeholder='AIzaSy...' class='field w-full px-3 py-1.5 text-xs rounded-md'>
                        </div>

                        <div>
                            <div class='flex items-center justify-between mb-1'>
                                <label class='text-xs font-medium'>ElevenLabs API Key (ELEVENLABS_API_KEY)</label>
                                {elevenlabs_badge}
                            </div>
                            <input type='password' name='elevenlabs_api_key' placeholder='sk_...' class='field w-full px-3 py-1.5 text-xs rounded-md'>
                        </div>

                        <div>
                            <div class='flex items-center justify-between mb-1'>
                                <label class='text-xs font-medium'>Replicate API Token (REPLICATE_API_TOKEN)</label>
                                {replicate_badge}
                            </div>
                            <input type='password' name='replicate_api_token' placeholder='r8_...' class='field w-full px-3 py-1.5 text-xs rounded-md'>
                        </div>

                        <div>
                            <div class='flex items-center justify-between mb-1'>
                                <label class='text-xs font-medium'>RunwayML API Secret (RUNWAYML_API_SECRET)</label>
                                {runway_badge}
                            </div>
                            <input type='password' name='runway_api_secret' placeholder='key_...' class='field w-full px-3 py-1.5 text-xs rounded-md'>
                        </div>

                        <div>
                            <div class='flex items-center justify-between mb-1'>
                                <label class='text-xs font-medium'>Luma AI API Key (LUMAAI_API_KEY)</label>
                                {luma_badge}
                            </div>
                            <input type='password' name='luma_api_key' placeholder='luma-...' class='field w-full px-3 py-1.5 text-xs rounded-md'>
                        </div>

                        <div>
                            <div class='flex items-center justify-between mb-1'>
                                <label class='text-xs font-medium'>Stability AI API Key (STABILITY_API_KEY)</label>
                                {stability_badge}
                            </div>
                            <input type='password' name='stability_api_key' placeholder='sk-...' class='field w-full px-3 py-1.5 text-xs rounded-md'>
                        </div>

                        <div>
                            <div class='flex items-center justify-between mb-1'>
                                <label class='text-xs font-medium'>GMI Cloud API Key (GMI_API_KEY)</label>
                                {gmi_badge}
                            </div>
                            <input type='password' name='gmi_api_key' placeholder='gmi_...' class='field w-full px-3 py-1.5 text-xs rounded-md'>
                        </div>
                    </div>

                    <div id='settings-status'></div>
                    <button type='submit' class='btn btn-primary w-full py-2 text-xs font-medium'>Save & Activate Cloud AI Keys</button>
                </form>
            </div>
        </div>"#,
        openai_badge = find_badge("OPENAI_API_KEY"),
        gemini_badge = find_badge("GEMINI_API_KEY"),
        elevenlabs_badge = find_badge("ELEVENLABS_API_KEY"),
        replicate_badge = find_badge("REPLICATE_API_TOKEN"),
        runway_badge = find_badge("RUNWAYML_API_SECRET"),
        luma_badge = find_badge("LUMAAI_API_KEY"),
        stability_badge = find_badge("STABILITY_API_KEY"),
        gmi_badge = find_badge("GMI_API_KEY"),
    ))
    .into_response()
}
