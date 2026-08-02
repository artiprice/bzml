//! # BZML Main Binary Application Entry Point
//!
//! Boots the BZML engine: configuration, multi-tier cache, an optional Backblaze B2 connection
//! (the bucket can also be connected later from the UI), the Genblaze worker orchestrator, the
//! dynamic batcher, and the Axum web server.

#![forbid(unsafe_code)]

use std::net::SocketAddr;
use std::sync::{Arc, RwLock};

use tracing::{error, info, warn};
use tracing_subscriber::EnvFilter;

use bzml::batcher::DynamicBatcher;
use bzml::cache::CacheManager;
use bzml::config;
use bzml::orchestrator::PythonGenblazeWorker;
use bzml::server::state::RuntimeKeys;
use bzml::server::{start_server, AppState};
use bzml::storage::{new_shared_storage, B2StorageClient};

type MainResult<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

#[tokio::main]
async fn main() -> MainResult<()> {
    let env_filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info,bzml=debug"));

    tracing_subscriber::fmt()
        .with_env_filter(env_filter)
        .with_target(false)
        .init();

    info!("Starting BZML High-Performance Generative DAM Engine...");

    let settings = config::init().map_err(|e| {
        error!("Failed to initialize application configuration: {e}");
        Box::<dyn std::error::Error + Send + Sync>::from(e)
    })?;
    info!("Configuration initialized successfully");

    let cache_manager = CacheManager::new(
        settings.cache.l1_ram_capacity_items,
        &settings.cache.l2_disk_path,
    )
    .map_err(|e| {
        error!("Failed to initialize Cache Manager: {e}");
        Box::<dyn std::error::Error + Send + Sync>::from(e)
    })?;
    info!(
        "Cache Manager initialized (L1 Capacity: {}, L2 Path: '{}')",
        settings.cache.l1_ram_capacity_items,
        settings.cache.l2_disk_path.display()
    );

    match cache_manager.warmup() {
        Ok(count) => info!("Cache warmup completed. Loaded {count} assets into L1 RAM"),
        Err(e) => warn!("Cache warmup encountered a non-fatal warning: {e}"),
    }

    // Seed the default model/API catalog on first boot so the Model Manager is populated.
    match cache_manager.l2().seed_default_models_if_empty() {
        Ok(0) => info!("Model registry already initialized"),
        Ok(n) => info!("Seeded {n} default models into the registry"),
        Err(e) => warn!("Failed to seed default models (non-fatal): {e}"),
    }

    // Backblaze B2 is optional at boot: if credentials are present we connect immediately, otherwise
    // the server still starts and a bucket can be connected live from the UI.
    let initial_client = match B2StorageClient::new(&settings.b2) {
        Ok(client) => {
            info!(
                "Backblaze B2 Storage Client connected to bucket '{}'",
                client.bucket_name()
            );
            Some(client)
        }
        Err(e) => {
            warn!(
                "Starting without a Backblaze B2 connection ({e}). \
                 Connect a bucket from the UI to enable remote storage."
            );
            None
        }
    };
    let shared_storage = new_shared_storage(initial_client);

    // Initialize shared container for dynamic runtime API keys.
    let runtime_keys = Arc::new(RwLock::new(RuntimeKeys::default()));

    // Initialize worker orchestrator.
    let worker_orchestrator =
        PythonGenblazeWorker::new(settings.worker.clone(), runtime_keys.clone());

    // Spawn dynamic batcher actor, sharing the same hot-swappable storage handle.
    let dynamic_batcher = DynamicBatcher::spawn(
        &settings.cache,
        worker_orchestrator.clone(),
        shared_storage.clone(),
    );
    info!(
        "Dynamic Request Aggregator actor spawned (Window: {}ms, Max Batch Size: {})",
        settings.cache.batch_window_ms, settings.cache.max_batch_size
    );

    let app_state = AppState::new(
        settings,
        cache_manager,
        dynamic_batcher,
        shared_storage,
        worker_orchestrator,
        runtime_keys,
        None,
    );

    let host = &settings.server.host;
    let port = settings.server.port;
    let addr_str = format!("{host}:{port}");
    let addr: SocketAddr = addr_str.parse().map_err(|e| {
        error!("Invalid server address string '{addr_str}': {e}");
        Box::<dyn std::error::Error + Send + Sync>::from(e)
    })?;

    info!("BZML Axum Web Server listening on http://{addr}");

    start_server(app_state, addr).await.map_err(|e| {
        error!("Axum HTTP server execution error: {e}");
        e
    })?;

    Ok(())
}
