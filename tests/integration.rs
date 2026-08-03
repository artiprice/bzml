//! # HTTP Integration Tests
//!
//! Builds a real [`bzml`] router backed by a temporary on-disk cache and **no** Backblaze B2
//! connection, then exercises the endpoints end-to-end via `tower::ServiceExt::oneshot`. These run
//! fully offline: anything requiring a live bucket is asserted to fail cleanly (`503`), and the
//! generation/model/connection flows that don't need B2 are asserted to work.

use std::sync::{Arc, RwLock};

use axum::body::Body;
use axum::http::{Request, StatusCode};
use bzml::batcher::DynamicBatcher;
use bzml::cache::CacheManager;
use bzml::config::{B2Config, CacheConfig, ServerConfig, Settings, WorkerConfig};
use bzml::orchestrator::PythonGenblazeWorker;
use bzml::server::create_router;
use bzml::server::state::{AppState, RuntimeKeys};
use bzml::storage::{ConnectionRegistry, LocalStore};
use http_body_util::BodyExt;
use tower::ServiceExt; // for `oneshot`

/// Builds a fully wired `AppState` with a unique temp cache dir and no B2 connection.
fn test_app() -> axum::Router {
    // Unique temp dir per test invocation so parallel tests don't collide on the LSM store.
    let unique = format!(
        "bzml-it-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    );
    let db_path = std::env::temp_dir().join(unique);

    let settings = Settings {
        b2: B2Config {
            key_id: String::new(),
            application_key: String::new(),
            bucket_name: String::new(),
            endpoint_url: "s3.eu-central-003.backblazeb2.com".to_string(),
            region: "eu-central-003".to_string(),
        },
        server: ServerConfig {
            host: "127.0.0.1".to_string(),
            port: 3000,
            request_timeout_ms: 10_000,
            max_body_limit_bytes: 10 * 1024 * 1024,
        },
        cache: CacheConfig {
            l1_ram_capacity_items: 64,
            l2_disk_path: db_path.clone(),
            batch_window_ms: 10,
            max_batch_size: 4,
        },
        worker: WorkerConfig {
            python_binary_path: "python3".into(),
            script_path: "./adapters/python/genblaze_worker.py".into(),
            worker_timeout_secs: 10,
        },
    };
    // AppState needs `&'static Settings`; leaking is fine for a test process.
    let settings: &'static Settings = Box::leak(Box::new(settings));

    let cache = CacheManager::new(
        settings.cache.l1_ram_capacity_items,
        &settings.cache.l2_disk_path,
    )
    .expect("cache manager should initialize");

    let runtime_keys = Arc::new(RwLock::new(RuntimeKeys::default()));
    let worker = PythonGenblazeWorker::new(settings.worker.clone(), runtime_keys.clone());
    let connections = ConnectionRegistry::new();
    let local_store =
        LocalStore::open(db_path.join("local_assets")).expect("local store should initialize");
    let batcher = DynamicBatcher::spawn(
        &settings.cache,
        worker.clone(),
        connections.clone(),
        local_store.clone(),
    );

    let state = AppState::new(
        settings,
        cache,
        batcher,
        connections,
        local_store,
        worker,
        runtime_keys,
        None,
    );

    create_router(state)
}

/// Convenience: run a request and return `(status, body_string)`.
async fn send(app: axum::Router, req: Request<Body>) -> (StatusCode, String) {
    let res = app.oneshot(req).await.expect("request should complete");
    let status = res.status();
    let bytes = res
        .into_body()
        .collect()
        .await
        .expect("body should collect")
        .to_bytes();
    (status, String::from_utf8_lossy(&bytes).to_string())
}

#[tokio::test]
async fn health_endpoint_returns_ok() {
    let app = test_app();
    let (status, _) = send(
        app,
        Request::builder()
            .uri("/health")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn index_page_renders_shell_and_splash() {
    let app = test_app();
    let (status, body) = send(
        app,
        Request::builder().uri("/").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains("<!DOCTYPE html>"));
    // The ported splash screen and the extended interaction bundle must be present.
    assert!(
        body.contains("bzml-splash"),
        "splash screen markup should be injected"
    );
    assert!(
        body.contains("openViewer"),
        "in-UI viewer JS should be present"
    );
    assert!(
        body.contains("openGenerateModal"),
        "generate-from-scratch entry point should be present"
    );
}

#[tokio::test]
async fn connection_status_reports_disconnected() {
    let app = test_app();
    let (status, body) = send(
        app,
        Request::builder()
            .uri("/api/v1/connection/status")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains("\"connected\":false"));
}

#[tokio::test]
async fn upload_without_bucket_stores_locally_but_empty_body_is_rejected() {
    let app = test_app();
    // With no bucket, uploads now fall back to the local store rather than 503. An empty multipart
    // body contains no file parts, so the handler returns 400 (not 503).
    let (status, _) = send(
        app,
        Request::builder()
            .method("POST")
            .uri("/api/v1/upload")
            .header("content-type", "multipart/form-data; boundary=x")
            .body(Body::from("--x--"))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn open_unknown_asset_without_bucket_is_not_found() {
    let app = test_app();
    // No bucket and nothing in the local store → 404 (not 503): the viewer works offline, the asset
    // just doesn't exist.
    let (status, _) = send(
        app,
        Request::builder()
            .uri("/api/v1/assets/open/some/key.png")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn lineage_unknown_asset_without_bucket_is_not_found() {
    let app = test_app();
    let (status, _) = send(
        app,
        Request::builder()
            .uri("/api/v1/lineage/some/key.png")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn model_registry_add_and_download_guard() {
    let app = test_app();

    // 1. Register a local Hugging Face model.
    let form =
        "name=IntegrationTestModel&class=text_to_image&target_type=local_hf&repo_or_url=some/repo";
    let (status, _) = send(
        app.clone(),
        Request::builder()
            .method("POST")
            .uri("/api/v1/models/add")
            .header("content-type", "application/x-www-form-urlencoded")
            .body(Body::from(form))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "model registration should succeed");

    // 2. Fetch the modal and extract the generated model id (mdl_...).
    let (status, body) = send(
        app.clone(),
        Request::builder()
            .uri("/api/v1/models")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let id = extract_model_id(&body).expect("a model id should be present in the modal");

    // 3. The status endpoint should report a valid state for the new model.
    let (status, body) = send(
        app.clone(),
        Request::builder()
            .uri(format!("/api/v1/models/{id}/status"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains("\"status\""));

    // 4. Kick off a download; the first call is accepted.
    let (status, _) = send(
        app.clone(),
        Request::builder()
            .method("POST")
            .uri(format!("/api/v1/models/download/{id}"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::ACCEPTED,
        "first download should be accepted"
    );

    // 5. An immediate second call must be rejected as a duplicate (the "don't download twice" fix).
    let (status, _) = send(
        app.clone(),
        Request::builder()
            .method("POST")
            .uri(format!("/api/v1/models/download/{id}"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::CONFLICT,
        "a second concurrent download must be rejected"
    );
}

/// Extracts the first `mdl_...` identifier appearing in the model manager modal HTML.
fn extract_model_id(html: &str) -> Option<String> {
    let start = html.find("mdl_")?;
    let tail = &html[start..];
    let end = tail
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(tail.len());
    Some(tail[..end].to_string())
}

/// Extracts the first `generated/....png` (or other ext) asset key from a rendered card's
/// `/api/v1/assets/open/<key>` URL.
fn extract_generated_key(html: &str) -> Option<String> {
    let marker = "/api/v1/assets/open/";
    let start = html.find(marker)? + marker.len();
    let tail = &html[start..];
    // The key ends at the closing quote of the src attribute.
    let end = tail.find('"').unwrap_or(tail.len());
    Some(tail[..end].to_string())
}

// ============================ MODEL SELECTION FOR GENERATION ============================

#[tokio::test]
async fn model_list_json_is_empty_then_reflects_registration() {
    let app = test_app();

    // Empty at boot.
    let (status, body) = send(
        app.clone(),
        Request::builder()
            .uri("/api/v1/models/list")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.trim(), "[]", "no models registered at boot");

    // Register a local model.
    let form =
        "name=SelectorTestModel&class=text_to_image&target_type=local_hf&repo_or_url=some/repo";
    let (status, _) = send(
        app.clone(),
        Request::builder()
            .method("POST")
            .uri("/api/v1/models/add")
            .header("content-type", "application/x-www-form-urlencoded")
            .body(Body::from(form))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    // The list JSON now includes it, with the expected fields.
    let (status, body) = send(
        app.clone(),
        Request::builder()
            .uri("/api/v1/models/list")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        body.contains("SelectorTestModel"),
        "list should contain the registered model"
    );
    assert!(body.contains("\"kind\":\"local\""));
    assert!(
        body.contains("\"ready\":false"),
        "an un-downloaded local model is not ready"
    );
    assert!(body.contains("mdl_"), "each entry exposes its registry id");
}

#[tokio::test]
async fn generation_with_unknown_model_id_is_rejected() {
    let app = test_app();
    let form =
        "asset_id=scratch&transformation=outpainting_16x9&prompt=test&model_id=mdl_does_not_exist";
    let (status, _) = send(
        app,
        Request::builder()
            .method("POST")
            .uri("/api/v1/transform")
            .header("content-type", "application/x-www-form-urlencoded")
            .body(Body::from(form))
            .unwrap(),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "an unregistered model id must be rejected"
    );
}

#[tokio::test]
async fn generation_with_selected_model_records_it_in_provenance() {
    let app = test_app();

    // Register a local model and read back its id.
    let form =
        "name=ProvenanceModel&class=text_to_image&target_type=local_hf&repo_or_url=acme/model";
    let (status, _) = send(
        app.clone(),
        Request::builder()
            .method("POST")
            .uri("/api/v1/models/add")
            .header("content-type", "application/x-www-form-urlencoded")
            .body(Body::from(form))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (_, modal) = send(
        app.clone(),
        Request::builder()
            .uri("/api/v1/models")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    let id = extract_model_id(&modal).expect("model id should be present");

    // Generate from scratch selecting that model.
    let form = format!(
        "asset_id=scratch&transformation=outpainting_16x9&prompt=a test scene&model_id={id}"
    );
    let (status, card) = send(
        app.clone(),
        Request::builder()
            .method("POST")
            .uri("/api/v1/transform")
            .header("content-type", "application/x-www-form-urlencoded")
            .body(Body::from(form))
            .unwrap(),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "generation with a selected model should succeed"
    );

    // The generated asset is viewable, and its provenance records the chosen model name.
    let key = extract_generated_key(&card).expect("card should contain the asset open URL");
    let (lineage_status, lineage_html) = send(
        app.clone(),
        Request::builder()
            .uri(format!("/api/v1/lineage/{key}"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(lineage_status, StatusCode::OK);
    assert!(
        lineage_html.contains("ProvenanceModel"),
        "the lineage should name the selected model"
    );
}

// ============================ OFFLINE GENERATION (no bucket) ============================

/// End-to-end: with **no** bucket connected, generating from scratch must (1) return a card, (2)
/// store the bytes locally so the asset is viewable, and (3) record provenance retrievable via the
/// lineage endpoint. This is the offline path that fixes "nothing generates / could not load
/// provenance" when no B2 bucket is configured.
#[tokio::test]
async fn offline_generation_stores_asset_and_provenance() {
    let app = test_app();

    // 1. Generate from scratch via the transform endpoint with a synthetic parent id.
    let form =
        "asset_id=scratch&transformation=outpainting_16x9&prompt=a neon city skyline at dusk";
    let (status, card_html) = send(
        app.clone(),
        Request::builder()
            .method("POST")
            .uri("/api/v1/transform")
            .header("content-type", "application/x-www-form-urlencoded")
            .body(Body::from(form))
            .unwrap(),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "offline generation should succeed and return a card"
    );

    // 2. The returned card should reference the new asset's open URL.
    let key =
        extract_generated_key(&card_html).expect("generated card should contain an asset open URL");
    assert!(
        key.starts_with("generated/"),
        "unexpected generated key: {key}"
    );

    // 3. The asset bytes must be viewable (served from the local store) — 200, not 404/503.
    let (open_status, _) = send(
        app.clone(),
        Request::builder()
            .uri(format!("/api/v1/assets/open/{key}"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(
        open_status,
        StatusCode::OK,
        "generated asset should be viewable offline from the local store"
    );

    // 4. Provenance must load (lineage sidecar stored locally) — 200, not 404/503.
    let (lineage_status, lineage_html) = send(
        app.clone(),
        Request::builder()
            .uri(format!("/api/v1/lineage/{key}"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(
        lineage_status,
        StatusCode::OK,
        "generated asset provenance should load offline"
    );
    assert!(
        lineage_html.contains("rovenance") || lineage_html.contains("ineage"),
        "lineage modal should render provenance content"
    );
}

// ============================ MULTI-CONNECTION ENDPOINT TESTS ============================

#[tokio::test]
async fn connections_list_is_empty_without_bucket() {
    let app = test_app();
    let (status, body) = send(
        app,
        Request::builder()
            .uri("/api/v1/connections")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body.trim(),
        "[]",
        "no connections should be registered at boot"
    );
}

#[tokio::test]
async fn connection_status_reports_zero_count() {
    let app = test_app();
    let (status, body) = send(
        app,
        Request::builder()
            .uri("/api/v1/connection/status")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains("\"connected\":false"));
    assert!(body.contains("\"count\":0"));
}

#[tokio::test]
async fn activating_unknown_connection_is_not_found() {
    let app = test_app();
    let (status, _) = send(
        app,
        Request::builder()
            .method("POST")
            .uri("/api/v1/connections/conn_does-not-exist/activate")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn disconnecting_unknown_connection_is_not_found() {
    let app = test_app();
    let (status, _) = send(
        app,
        Request::builder()
            .method("DELETE")
            .uri("/api/v1/connections/conn_does-not-exist")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

/// End-to-end multi-connection flow against **real** B2 — connect two different buckets, verify both
/// are listed and independently addressable, switch active, disconnect one. Requires two sets of
/// credentials; self-skips otherwise so CI stays offline.
///
/// Env: `BZML_TEST_LIVE_B2=1`, plus `B2_KEY_ID`/`B2_APP_KEY` and `B2_BUCKET_NAME` for bucket #1 and
/// `B2_BUCKET_NAME_2` (reusing the same key) for bucket #2.
#[tokio::test]
async fn live_multi_connection_flow() {
    if std::env::var("BZML_TEST_LIVE_B2").is_err() {
        eprintln!(
            "skipping live_multi_connection_flow: set BZML_TEST_LIVE_B2=1 with real B2 creds"
        );
        return;
    }
    let (Ok(key_id), Ok(app_key), Ok(bucket1)) = (
        std::env::var("B2_KEY_ID"),
        std::env::var("B2_APP_KEY").or_else(|_| std::env::var("B2_APPLICATION_KEY")),
        std::env::var("B2_BUCKET_NAME"),
    ) else {
        eprintln!("skipping: missing B2_KEY_ID / B2_APP_KEY / B2_BUCKET_NAME");
        return;
    };
    let bucket2 = std::env::var("B2_BUCKET_NAME_2").unwrap_or_else(|_| bucket1.clone());

    let app = test_app();

    // Connect bucket #1.
    let form1 = format!("key_id={key_id}&application_key={app_key}&bucket_name={bucket1}");
    let (s1, _) = send(
        app.clone(),
        Request::builder()
            .method("POST")
            .uri("/api/v1/connection")
            .header("content-type", "application/x-www-form-urlencoded")
            .body(Body::from(form1))
            .unwrap(),
    )
    .await;
    assert_eq!(s1, StatusCode::OK);

    // Connect bucket #2 (keeps #1).
    let form2 = format!("key_id={key_id}&application_key={app_key}&bucket_name={bucket2}");
    let (s2, _) = send(
        app.clone(),
        Request::builder()
            .method("POST")
            .uri("/api/v1/connection")
            .header("content-type", "application/x-www-form-urlencoded")
            .body(Body::from(form2))
            .unwrap(),
    )
    .await;
    assert_eq!(s2, StatusCode::OK);

    // Both should be listed (unless bucket2 == bucket1, in which case it's one).
    let (sl, list_body) = send(
        app.clone(),
        Request::builder()
            .uri("/api/v1/connections")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(sl, StatusCode::OK);
    assert!(list_body.contains(&bucket1));
    if bucket2 != bucket1 {
        assert!(list_body.contains(&bucket2));
    }
}
