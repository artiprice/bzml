//! # Shared Server Application State
//!
//! Encapsulates thread-safe references to application configuration, runtime keys, the multi-tier
//! cache manager, the dynamic request batcher, and a **hot-swappable** Backblaze B2 storage client.
//!
//! The storage client lives behind an `ArcSwap` so a bucket connection can be (re)configured live
//! from the UI — without a `.env` file and without restarting the server. Handlers always read the
//! current client via [`AppState::storage`].

#![forbid(unsafe_code)]

use std::sync::{Arc, RwLock};

use crate::batcher::DynamicBatcher;
use crate::cache::CacheManager;
use crate::config::Settings;
use crate::orchestrator::PythonGenblazeWorker;
use crate::storage::{B2StorageClient, ConnectionRegistry, LocalStore};
// Re-export shared-storage/registry primitives so existing imports keep working.
pub use crate::storage::{ConnectionEntry, ConnectionInfo, SharedStorage, new_shared_storage};

/// Dynamic runtime API keys, updated live via the UI Settings modal.
///
/// Field names mirror the environment variables the Genblaze worker reads, so forwarding is a
/// direct 1:1 mapping. Every field is optional — only the providers a user actually configures need
/// a value.
#[derive(Debug, Default, Clone)]
pub struct RuntimeKeys {
    /// `OPENAI_API_KEY` — OpenAI Sora / DALL·E / TTS.
    pub openai_api_key: Option<String>,
    /// `GMI_API_KEY` — GMICloud video/image/audio.
    pub gmi_api_key: Option<String>,
    /// `REPLICATE_API_TOKEN` — Replicate (Flux, SDXL, ...).
    pub replicate_api_token: Option<String>,
    /// `ELEVENLABS_API_KEY` — ElevenLabs TTS + SFX.
    pub elevenlabs_api_key: Option<String>,
    /// `GEMINI_API_KEY` — Google Veo / Imagen.
    pub gemini_api_key: Option<String>,
    /// `RUNWAYML_API_SECRET` — Runway Gen video.
    pub runway_api_secret: Option<String>,
    /// `LUMAAI_API_KEY` — Luma Dream Machine video.
    pub luma_api_key: Option<String>,
    /// `STABILITY_API_KEY` — Stability AI Stable Audio (music).
    pub stability_api_key: Option<String>,
}

impl RuntimeKeys {
    /// Returns `true` if at least one provider key is configured (non-empty).
    #[must_use]
    pub fn has_any(&self) -> bool {
        [
            &self.openai_api_key,
            &self.gmi_api_key,
            &self.replicate_api_token,
            &self.elevenlabs_api_key,
            &self.gemini_api_key,
            &self.runway_api_secret,
            &self.luma_api_key,
            &self.stability_api_key,
        ]
        .iter()
        .any(|k| k.as_ref().is_some_and(|v| !v.trim().is_empty()))
    }

    /// Yields `(ENV_VAR_NAME, value)` pairs for every configured key, for subprocess forwarding.
    #[must_use]
    pub fn env_pairs(&self) -> Vec<(&'static str, String)> {
        let mut pairs = Vec::new();
        let mut push = |name: &'static str, value: &Option<String>| {
            if let Some(v) = value
                && !v.trim().is_empty()
            {
                pairs.push((name, v.clone()));
            }
        };
        push("OPENAI_API_KEY", &self.openai_api_key);
        push("GMI_API_KEY", &self.gmi_api_key);
        push("REPLICATE_API_TOKEN", &self.replicate_api_token);
        push("ELEVENLABS_API_KEY", &self.elevenlabs_api_key);
        push("GEMINI_API_KEY", &self.gemini_api_key);
        push("RUNWAYML_API_SECRET", &self.runway_api_secret);
        push("LUMAAI_API_KEY", &self.luma_api_key);
        push("STABILITY_API_KEY", &self.stability_api_key);
        pairs
    }
}

/// Global shared state instance passed across Axum HTTP handlers.
#[derive(Clone)]
pub struct AppState {
    /// Application configuration settings.
    pub settings: &'static Settings,
    /// Multi-tier cache manager instance.
    pub cache: CacheManager,
    /// Dynamic request batcher for GPU/AI tasks.
    pub batcher: DynamicBatcher,
    /// Registry of one-or-more live Backblaze B2 connections, shared with the batcher.
    ///
    /// Multiple buckets can be connected at once; one is marked active. Empty means "not connected
    /// yet" — the UI can connect a bucket live.
    connections: ConnectionRegistry,
    /// On-disk fallback store for asset bytes + lineage when no B2 bucket is connected, so
    /// generation, in-UI viewing, and provenance all work fully offline.
    local_store: LocalStore,
    /// Python Genblaze worker process orchestrator.
    pub worker: PythonGenblazeWorker,
    /// Live dynamic API keys updated from the UI Settings modal.
    pub runtime_keys: Arc<RwLock<RuntimeKeys>>,
    /// Secret authentication token for Tauri window isolation (`None` in Docker/Web).
    pub tauri_secret_token: Option<String>,
}

impl AppState {
    /// Constructs a new `AppState` instance with all shared services.
    ///
    /// `connections` may start empty so the server can boot with no bucket configured and be
    /// connected later from the UI.
    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        settings: &'static Settings,
        cache: CacheManager,
        batcher: DynamicBatcher,
        connections: ConnectionRegistry,
        local_store: LocalStore,
        worker: PythonGenblazeWorker,
        runtime_keys: Arc<RwLock<RuntimeKeys>>,
        tauri_secret_token: Option<String>,
    ) -> Self {
        Self {
            settings,
            cache,
            batcher,
            connections,
            local_store,
            worker,
            runtime_keys,
            tauri_secret_token,
        }
    }

    /// Returns the on-disk local asset store (offline fallback for bytes + lineage).
    #[must_use]
    pub fn local_store(&self) -> &LocalStore {
        &self.local_store
    }

    /// Returns the registry of all live connections.
    #[must_use]
    pub fn connections(&self) -> &ConnectionRegistry {
        &self.connections
    }

    /// Returns the **active** connection's storage client, or `None` if nothing is connected.
    ///
    /// A `B2StorageClient` is a cheap `Arc`-backed handle, so this clone is inexpensive. Existing
    /// handlers call this and therefore always operate on whichever connection is currently active.
    #[must_use]
    pub fn storage(&self) -> Option<B2StorageClient> {
        self.connections.active_client()
    }

    /// Returns `true` if at least one bucket is connected.
    #[must_use]
    pub fn is_connected(&self) -> bool {
        self.connections.is_connected()
    }

    /// The active connection's bucket name, if any.
    #[must_use]
    pub fn connected_bucket(&self) -> Option<String> {
        self.connections.active_bucket()
    }
}
