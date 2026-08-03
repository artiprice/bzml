//! # Dynamic Batcher Client Handle

#![forbid(unsafe_code)]

use tokio::sync::{mpsc, oneshot};

use super::actor::run_actor_loop;
use super::error::BatcherError;
use super::task::InferenceTask;
use crate::config::CacheConfig;
use crate::domain::{Asset, AssetId, TransformationKind};
use crate::orchestrator::{ModelSelection, PythonGenblazeWorker};
use crate::storage::{ConnectionRegistry, LocalStore};

/// Thread-safe client handle for submitting tasks to the dynamic batcher actor.
#[derive(Clone, Debug)]
pub struct DynamicBatcher {
    tx: mpsc::Sender<InferenceTask>,
}

impl DynamicBatcher {
    /// Spawns the background actor task and returns a new `DynamicBatcher` client handle.
    ///
    /// `storage` is the shared, hot-swappable B2 handle: generated assets are uploaded to whatever
    /// bucket is currently connected, so a UI reconnect is picked up without restarting the actor.
    #[must_use]
    pub fn spawn(
        cache_config: &CacheConfig,
        worker: PythonGenblazeWorker,
        connections: ConnectionRegistry,
        local_store: LocalStore,
    ) -> Self {
        let queue_capacity = cache_config.max_batch_size * 4;
        let (tx, rx) = mpsc::channel(queue_capacity);

        let max_batch_size = cache_config.max_batch_size;
        let batch_window_ms = cache_config.batch_window_ms;

        tokio::spawn(async move {
            run_actor_loop(
                rx,
                max_batch_size,
                batch_window_ms,
                worker,
                connections,
                local_store,
            )
            .await;
        });

        Self { tx }
    }

    /// Submits an inference task to the batcher and awaits the aggregated result.
    pub async fn submit(
        &self,
        asset_id: AssetId,
        transformation: TransformationKind,
        prompt: impl Into<String>,
        model: Option<ModelSelection>,
    ) -> Result<Asset, BatcherError> {
        let (response_tx, response_rx) = oneshot::channel();
        let task = InferenceTask::new(asset_id, transformation, prompt, model, response_tx);

        self.tx
            .try_send(task)
            .map_err(|_| BatcherError::QueueFull)?;

        let result = response_rx.await.map_err(|_| BatcherError::ChannelClosed)?;
        result.map_err(BatcherError::WorkerError)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::{Arc, RwLock};

    use crate::config::{B2Config, WorkerConfig};
    use crate::domain::AssetKind;
    use crate::server::state::RuntimeKeys;
    use crate::storage::B2StorageClient;
    use crate::storage::{ConnectionEntry, ConnectionRegistry};

    fn test_configs() -> (CacheConfig, WorkerConfig) {
        let cache_config = CacheConfig {
            l1_ram_capacity_items: 100,
            l2_disk_path: PathBuf::from("./data/test_db"),
            batch_window_ms: 10,
            max_batch_size: 4,
        };

        let worker_config = WorkerConfig {
            python_binary_path: PathBuf::from("python3"),
            script_path: PathBuf::from("./adapters/python/genblaze_worker.py"),
            worker_timeout_secs: 10,
        };

        (cache_config, worker_config)
    }

    fn maybe_real_storage_client() -> Option<B2StorageClient> {
        if std::env::var("BZML_TEST_LIVE_B2").is_err() {
            return None;
        }

        let config = B2Config {
            key_id: std::env::var("B2_KEY_ID").ok()?,
            // Accept either the canonical genblaze var name or the legacy one.
            application_key: std::env::var("B2_APP_KEY")
                .or_else(|_| std::env::var("B2_APPLICATION_KEY"))
                .ok()?,
            bucket_name: std::env::var("B2_BUCKET_NAME").ok()?,
            endpoint_url: std::env::var("B2_ENDPOINT_URL").ok()?,
            region: std::env::var("B2_REGION").ok()?,
        };

        B2StorageClient::new(&config).ok()
    }

    /// Generation must work end-to-end **without any B2 bucket connected**: the native procedural
    /// synthesizer produces a real image, the batcher returns the asset, and no upload is required.
    #[tokio::test]
    async fn test_batcher_generates_offline_without_bucket() {
        let (cache_cfg, worker_cfg) = test_configs();
        let worker =
            PythonGenblazeWorker::new(worker_cfg, Arc::new(RwLock::new(RuntimeKeys::default())));
        // No bucket connected: an empty registry.
        let connections = ConnectionRegistry::new();
        let local_store = LocalStore::open(std::env::temp_dir().join(format!(
                "bzml-batchtest-{}",
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos())
                    .unwrap_or(0)
            )))
        .unwrap();
        let batcher = DynamicBatcher::spawn(&cache_cfg, worker, connections, local_store);

        let asset_id = AssetId::new("test_asset_offline").unwrap();
        let result = batcher
            .submit(
                asset_id.clone(),
                TransformationKind::Outpainting16x9,
                "Expand 16:9",
                None,
            )
            .await;

        assert!(
            result.is_ok(),
            "offline generation must succeed: {result:?}"
        );
        let asset = result.unwrap();
        assert!(asset.id.as_str().starts_with(&format!("gen_{asset_id}_")));
        assert_eq!(asset.kind, AssetKind::Image);
        assert_eq!(asset.metadata.sha256_checksum.len(), 64);
        assert!(asset.metadata.content_length_bytes > 0);
    }

    #[tokio::test]
    async fn test_batcher_submission_and_response_live_b2() {
        let Some(storage) = maybe_real_storage_client() else {
            eprintln!(
                "skipping live B2 batcher test: set BZML_TEST_LIVE_B2=1 with real B2_* credentials"
            );
            return;
        };

        let (cache_cfg, worker_cfg) = test_configs();
        let worker =
            PythonGenblazeWorker::new(worker_cfg, Arc::new(RwLock::new(RuntimeKeys::default())));
        let connections = ConnectionRegistry::new();
        connections.insert(ConnectionEntry {
            id: ConnectionRegistry::id_for_bucket(storage.bucket_name()),
            bucket_name: storage.bucket_name().to_string(),
            endpoint_url: "s3.eu-central-003.backblazeb2.com".to_string(),
            region: "eu-central-003".to_string(),
            client: storage,
        });
        let local_store = LocalStore::open(std::env::temp_dir().join(format!(
                "bzml-batchtest-{}",
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos())
                    .unwrap_or(0)
            )))
        .unwrap();
        let batcher = DynamicBatcher::spawn(&cache_cfg, worker, connections, local_store);

        let asset_id = AssetId::new("test_asset_001").unwrap();
        let result = batcher
            .submit(
                asset_id.clone(),
                TransformationKind::Outpainting16x9,
                "Expand 16:9",
                None,
            )
            .await;

        assert!(
            result.is_ok(),
            "expected successful worker execution: {result:?}"
        );
        let asset = result.unwrap();

        assert!(asset.id.as_str().starts_with(&format!("gen_{asset_id}_")));
        assert_eq!(asset.kind, AssetKind::Image);
        assert_eq!(asset.metadata.sha256_checksum.len(), 64);
    }
}
