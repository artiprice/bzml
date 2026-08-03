//! # Axum Web Server & Presentation Layer Module
//!
//! Provides the primary HTTP web server, routing, middleware pipeline, HTMX UI rendering,
//! dynamic runtime key configuration, and security isolation for Tauri desktop execution.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod handlers;
pub mod state;
pub mod views;

use std::net::SocketAddr;
use std::time::Duration;

use axum::Router;
use axum::extract::{Request, State};
use axum::http::{StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::Response;
use axum::routing::{delete, get, post};
use tower_http::cors::CorsLayer;
use tower_http::timeout::TimeoutLayer;
use tower_http::trace::TraceLayer;

// ---> CHANGED: Added the 4 model handlers to the imports here
pub use handlers::{
    activate_connection_handler, add_model_handler, connect_bucket_handler,
    connection_status_handler, delete_asset_handler, delete_model_handler,
    disconnect_connection_handler, get_model_manager_handler, get_settings_handler, health_handler,
    index_handler, lineage_handler, list_connections_handler, list_models_json_handler,
    model_status_handler, open_asset_handler, search_handler, sync_bucket_handler,
    transform_handler, trigger_download_handler, update_settings_handler, upload_asset_handler,
};
pub use state::AppState;

/// Middleware enforcing security isolation when running inside the Tauri desktop environment.
///
/// If `state.tauri_secret_token` is `None` (e.g. running in Docker or standalone Web server mode),
/// unrestricted access is granted to all HTTP clients and browsers.
///
/// If `state.tauri_secret_token` is `Some(token)` (e.g. running inside Tauri desktop app),
/// access is granted ONLY if the request carries a valid `auth` query parameter or matching
/// `bzml_auth` HTTP cookie.
///
/// # Errors
/// Returns [`StatusCode::FORBIDDEN`] if `tauri_secret_token` is configured and credentials are missing or invalid.
pub async fn tauri_security_middleware(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    // 1. If running standalone / Docker (token is None), allow unrestricted browser access
    let Some(secret_token) = &state.tauri_secret_token else {
        return Ok(next.run(req).await);
    };

    // 2. If running inside Tauri, verify authentication cookie
    let has_valid_cookie = req
        .headers()
        .get(header::COOKIE)
        .and_then(|c| c.to_str().ok())
        .is_some_and(|cookie_str| cookie_str.contains(&format!("bzml_auth={secret_token}")));

    if has_valid_cookie {
        return Ok(next.run(req).await);
    }

    // 3. Verify custom auth headers (x-bzml-auth or Authorization: Bearer <secret_token>)
    if let Some(header_token) = req
        .headers()
        .get("x-bzml-auth")
        .and_then(|h| h.to_str().ok())
        && header_token == secret_token
    {
        return Ok(next.run(req).await);
    }

    if let Some(auth_header) = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|h| h.to_str().ok())
        && (auth_header.strip_prefix("Bearer ") == Some(secret_token)
            || auth_header == secret_token)
    {
        return Ok(next.run(req).await);
    }

    // 4. Verify authentication token in URL query parameter (?auth=secret_token)
    let uri = req.uri();
    let auth_token_in_url = uri.query().and_then(|q| {
        q.split('&').find_map(|pair| {
            let mut parts = pair.split('=');
            if parts.next() == Some("auth") {
                parts.next()
            } else {
                None
            }
        })
    });

    if let Some(token_in_url) = auth_token_in_url
        && token_in_url == secret_token
    {
        let mut response = next.run(req).await;
        let cookie_header = format!("bzml_auth={secret_token}; SameSite=Strict; HttpOnly; Path=/");
        if let Ok(header_val) = cookie_header.parse() {
            response
                .headers_mut()
                .insert(header::SET_COOKIE, header_val);
        }
        return Ok(response);
    }

    // Block unauthorized external browsers when running in Tauri desktop mode
    Err(StatusCode::FORBIDDEN)
}

/// Initializes and constructs the Axum application router with all handlers and middleware.
pub fn create_router(app_state: AppState) -> Router {
    // The upload route needs a larger body limit than the default 2 MB. It is mounted on its own
    // sub-router with a dedicated `DefaultBodyLimit` so ordinary form posts keep the small default.
    let upload_router = Router::new()
        .route("/api/v1/upload", post(upload_asset_handler))
        .layer(axum::extract::DefaultBodyLimit::max(
            app_state.settings.server.max_body_limit_bytes,
        ));

    Router::new()
        .route("/", get(index_handler))
        .route("/api/v1/search", post(search_handler))
        .route("/api/v1/transform", post(transform_handler))
        .route("/api/v1/sync", post(sync_bucket_handler))
        // In-UI view (inline) or download (?download=1) — streams bytes through the server.
        .route("/api/v1/assets/open/{*key}", get(open_asset_handler))
        // Provenance / lineage for an asset key.
        .route("/api/v1/lineage/{*key}", get(lineage_handler))
        .route("/api/v1/assets/{*key}", delete(delete_asset_handler))
        .route(
            "/api/v1/settings",
            get(get_settings_handler).post(update_settings_handler),
        )
        // Live bucket connection (connect without a .env file). Multiple connections supported.
        .route("/api/v1/connection", post(connect_bucket_handler))
        .route("/api/v1/connection/status", get(connection_status_handler))
        .route("/api/v1/connections", get(list_connections_handler))
        .route(
            "/api/v1/connections/{id}/activate",
            post(activate_connection_handler),
        )
        .route(
            "/api/v1/connections/{id}",
            delete(disconnect_connection_handler),
        )
        // Model & API registry endpoints.
        .route("/api/v1/models", get(get_model_manager_handler))
        .route("/api/v1/models/list", get(list_models_json_handler))
        .route("/api/v1/models/add", post(add_model_handler))
        .route(
            "/api/v1/models/download/{id}",
            post(trigger_download_handler),
        )
        .route("/api/v1/models/{id}/status", get(model_status_handler))
        .route("/api/v1/models/{id}", delete(delete_model_handler))
        .route("/health", get(health_handler))
        .merge(upload_router)
        .layer(middleware::from_fn_with_state(
            app_state.clone(),
            tauri_security_middleware,
        ))
        .layer(TraceLayer::new_for_http())
        .layer(CorsLayer::permissive())
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            Duration::from_secs(30),
        ))
        .with_state(app_state)
}

/// Starts the Axum HTTP web server on the specified address.
///
/// If `addr` specifies port `0` (e.g. `0.0.0.0:0` or `127.0.0.1:0`), the operating system
/// will automatically allocate an available ephemeral free port.
///
/// # Errors
/// Returns an error if the TCP socket listener cannot be bound or server execution fails.
pub async fn start_server(
    app_state: AppState,
    addr: SocketAddr,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let router = create_router(app_state);
    let listener = tokio::net::TcpListener::bind(addr).await?;
    let local_addr = listener.local_addr()?;

    tracing::info!("BZML Axum Web Server listening on http://{local_addr}");

    axum::serve(listener, router).await?;
    Ok(())
}
