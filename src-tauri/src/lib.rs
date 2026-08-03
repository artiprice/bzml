//! # BZML Desktop Application Entry Library (Tauri v2 Integration)
//!
//! Initializes and spawns the embedded Axum web server on a dynamically allocated free port,
//! injects a secret authentication token into `AppState` for browser security isolation,
//! and navigates the Tauri WebView window to the local server endpoint.

#![forbid(unsafe_code)]

use std::sync::{Arc, RwLock};
use tauri::Manager;
use tokio::net::TcpListener;
use tracing::{error, info, warn};

use bzml::batcher::DynamicBatcher;
use bzml::cache::CacheManager;
use bzml::config;
use bzml::orchestrator::PythonGenblazeWorker;
use bzml::server::create_router;
use bzml::server::state::{AppState, RuntimeKeys};
use bzml::storage::{B2StorageClient, ConnectionEntry, ConnectionRegistry, LocalStore};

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
    // 1. Generate secret UUID token for security isolation against external browsers
    let secret_token = uuid::Uuid::new_v4().to_string();

    // 2. Initialize BZML AppState with `Some(secret_token)`
    let app_state = init_bzml_app_state(Some(secret_token.clone())).await?;

    // 3. Bind to port 0 (OS automatically allocates an available free ephemeral port)
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let bound_port = listener.local_addr()?.port();
    let dynamic_url_str = format!("http://127.0.0.1:{bound_port}/?auth={secret_token}");

    info!("BZML Desktop embedded Axum server listening on http://127.0.0.1:{bound_port}");

    // 4. Create router and spawn Axum HTTP server task
    let router = create_router(app_state);
    tokio::spawn(async move {
        if let Err(e) = axum::serve(listener, router).await {
            error!("Axum server error in Tauri desktop runtime: {e}");
        }
    });

    // 5. Verify server binding readiness by actively probing TCP socket acceptance before webview navigation
    let mut server_ready = false;
    for _ in 0..40 {
        if tokio::net::TcpStream::connect(("127.0.0.1", bound_port))
            .await
            .is_ok()
        {
            server_ready = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }

    if !server_ready {
        warn!("Embedded Axum server binding probe timed out, proceeding with webview navigation");
    } else {
        info!("Confirmed embedded Axum server binding readiness on 127.0.0.1:{bound_port}");
    }

    // 6. Navigate the main Tauri webview window to the dynamic local server URL with retries
    let target_url: tauri::Url = dynamic_url_str.parse()?;

    for attempt in 1..=10 {
        if let Some(window) = handle.get_webview_window("main") {
            info!("Navigating main webview window to local server URL (attempt {attempt})");
            if let Err(e) = window.navigate(target_url.clone()) {
                error!("Failed to navigate main webview window on attempt {attempt}: {e}");
            } else {
                let _ = window.show();
                let _ = window.set_focus();
                info!("Successfully navigated main webview window to embedded Axum server");
                return Ok(());
            }
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }

    error!("Failed to locate or navigate webview window 'main'");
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
    let _ = cache_manager.l2().seed_default_models_if_empty();

    // Backblaze B2 is optional at boot: connect immediately if credentials are present, otherwise
    // start without a bucket (one can be connected live from the UI). The client lives behind a
    // hot-swappable shared handle used by both the HTTP handlers and the batcher.
    // start without a bucket (one or more can be connected live from the UI). The clients live in a
    // shared connection registry used by both the HTTP handlers and the batcher.
    let initial_entry = match B2StorageClient::new(&settings.b2) {
        Ok(client) => {
            info!(
                "Backblaze B2 connected to bucket '{}'",
                client.bucket_name()
            );
            Some(ConnectionEntry {
                id: ConnectionRegistry::id_for_bucket(client.bucket_name()),
                bucket_name: client.bucket_name().to_string(),
                endpoint_url: settings.b2.endpoint_url.clone(),
                region: settings.b2.region.clone(),
                client,
            })
        }
        Err(e) => {
            info!("Starting without a B2 connection ({e}); connect a bucket from the UI.");
            None
        }
    };
    let connections = ConnectionRegistry::with_initial(initial_entry);

    let local_assets_root = settings
        .cache
        .l2_disk_path
        .parent()
        .unwrap_or_else(|| std::path::Path::new("data"))
        .join("local_assets");
    let local_store = LocalStore::open(&local_assets_root)?;

    let runtime_keys = Arc::new(RwLock::new(RuntimeKeys::default()));
    let worker_orchestrator =
        PythonGenblazeWorker::new(settings.worker.clone(), runtime_keys.clone());

    let dynamic_batcher = DynamicBatcher::spawn(
        &settings.cache,
        worker_orchestrator.clone(),
        connections.clone(),
        local_store.clone(),
    );

    Ok(AppState::new(
        settings,
        cache_manager,
        dynamic_batcher,
        connections,
        local_store,
        worker_orchestrator,
        runtime_keys,
        tauri_secret_token,
    ))
}
