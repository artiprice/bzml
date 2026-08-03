//! # BZML Desktop Application Entry Library (Tauri v2 Integration)
//!
//! Initializes and spawns the embedded Axum web server on a dynamically allocated free port,
//! injects a secret authentication token into `AppState` for browser security isolation,
//! and navigates the Tauri WebView window to the local server endpoint.

#![forbid(unsafe_code)]

use std::sync::{Arc, RwLock};
use tauri::Manager;
use tokio::net::TcpListener;
use tracing::{error, info};

use bzml::batcher::DynamicBatcher;
use bzml::cache::CacheManager;
use bzml::config;
use bzml::orchestrator::PythonGenblazeWorker;
use bzml::server::create_router;
use bzml::server::state::{AppState, RuntimeKeys};
use bzml::storage::B2StorageClient;

/// Main Tauri desktop application runner.
///
/// Spawns the embedded Axum web server on an OS-assigned ephemeral free port,
/// generates a random session token for security isolation against external browsers,
/// and runs the Tauri runtime loop.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let handle = app.handle().clone();

            // Spawns background embedded Axum server inside Tauri's Tokio runtime
            tauri::async_runtime::spawn(async move {
                if let Err(e) = spawn_embedded_server(handle).await {
                    error!("Failed to initialize embedded Axum server inside Tauri: {e}");
                }
            });

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

/// Spawns the embedded Axum server, binds to an OS-assigned free port, and navigates the main webview window.
async fn spawn_embedded_server(
    handle: tauri::AppHandle,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // 1. Bind to port 0 (OS automatically allocates an available free ephemeral port)
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let bound_port = listener.local_addr()?.port();

    // 2. Generate secret UUID token for security isolation against external browsers
    let secret_token = uuid::Uuid::new_v4().to_string();

    // 3. Construct the dynamic local URL with authentication query parameter
    let dynamic_url_str = format!("http://127.0.0.1:{bound_port}/?auth={secret_token}");
    info!("BZML Desktop embedded Axum server listening on http://127.0.0.1:{bound_port}");

    // 4. Navigate the main Tauri webview window to the dynamic server URL
    if let Some(window) = handle.get_webview_window("main") {
        if let Ok(url) = dynamic_url_str.parse() {
            let _ = window.navigate(url);
        }
    }

    // 5. Initialize BZML AppState with `Some(secret_token)`
    let app_state = init_bzml_app_state(Some(secret_token)).await?;

    // 6. Serve Axum router on the bound listener
    let router = create_router(app_state);
    axum::serve(listener, router).await?;

    Ok(())
}

/// Initializes BZML core services and constructs `AppState`.
async fn init_bzml_app_state(
    tauri_secret_token: Option<String>,
) -> Result<AppState, Box<dyn std::error::Error + Send + Sync>> {
    let settings = config::init()?;

    let cache_manager = CacheManager::new(
        settings.cache.l1_ram_capacity_items,
        &settings.cache.l2_disk_path,
    )?;
    let _ = cache_manager.warmup();

    let storage_client = B2StorageClient::new(&settings.b2)?;
    let runtime_keys = Arc::new(RwLock::new(RuntimeKeys::default()));
    let worker_orchestrator =
        PythonGenblazeWorker::new(settings.worker.clone(), runtime_keys.clone());

    let dynamic_batcher = DynamicBatcher::spawn(
        &settings.cache,
        worker_orchestrator.clone(),
        storage_client.clone(),
    );

    Ok(AppState::new(
        settings,
        cache_manager,
        dynamic_batcher,
        storage_client,
        worker_orchestrator,
        runtime_keys,
        tauri_secret_token,
    ))
}
