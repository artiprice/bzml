//! # Dynamic Batcher Actor Loop

#![forbid(unsafe_code)]

use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use tokio::sync::mpsc;
use tokio::task::JoinSet;
use tracing::{error, info, warn};

use super::task::InferenceTask;
use crate::domain::Asset;
use crate::orchestrator::{PythonGenblazeWorker, WorkerResult};
use crate::storage::B2StorageClient;
use crate::storage::{ConnectionRegistry, LocalStore};

/// Main background loop for the dynamic batcher actor.
pub async fn run_actor_loop(
    mut rx: mpsc::Receiver<InferenceTask>,
    max_batch_size: usize,
    batch_window_ms: u64,
    worker: PythonGenblazeWorker,
    connections: ConnectionRegistry,
    local_store: LocalStore,
) {
    let mut batch: Vec<InferenceTask> = Vec::with_capacity(max_batch_size);
    let window_duration = Duration::from_millis(batch_window_ms);

    loop {
        let sleep_timer = tokio::time::sleep(window_duration);
        tokio::pin!(sleep_timer);

        let should_flush = tokio::select! {
            maybe_task = rx.recv() => {
                match maybe_task {
                    Some(task) => {
                        batch.push(task);
                        batch.len() >= max_batch_size
                    }
                    None => true,
                }
            }
            _ = &mut sleep_timer => {
                !batch.is_empty()
            }
        };

        if should_flush && !batch.is_empty() {
            let current_batch = std::mem::replace(&mut batch, Vec::with_capacity(max_batch_size));
            // Snapshot the currently-active connection's client for this dispatch (may be `None`).
            // Generated assets are uploaded to whichever bucket is active at flush time.
            let current_client = connections.active_client();
            dispatch_batch(current_batch, &worker, current_client, &local_store).await;
        }

        if rx.is_closed() && batch.is_empty() {
            break;
        }
    }
}

async fn dispatch_batch(
    batch: Vec<InferenceTask>,
    worker: &PythonGenblazeWorker,
    storage: Option<B2StorageClient>,
    local_store: &LocalStore,
) {
    let mut join_set = JoinSet::new();

    for task in batch {
        let worker = worker.clone();
        let storage = storage.clone();
        let local_store = local_store.clone();
        join_set.spawn(async move {
            let outcome = worker
                .execute_transformation(
                    &task.asset_id,
                    task.transformation,
                    &task.prompt,
                    task.model.as_ref(),
                )
                .await;

            let result = match outcome {
                Ok(worker_result) => {
                    persist_and_finalize(storage.as_ref(), &local_store, worker_result).await
                }
                Err(e) => Err(e.to_string()),
            };

            let _ = task.response_tx.send(result);
        });
    }

    while let Some(join_result) = join_set.join_next().await {
        if let Err(join_error) = join_result {
            error!("Batch dispatch task panicked: {join_error}");
        }
    }
}

/// Persists the generated asset bytes + lineage so the UI can view them.
///
/// When a B2 bucket is connected, the asset and its lineage sidecar are uploaded to B2. When no
/// bucket is connected, they are written to the on-disk [`LocalStore`] instead — so generation,
/// in-UI viewing, and provenance all work fully offline. Either way the decoded bytes are stored
/// somewhere the `open`/`lineage` handlers can serve them from.
async fn persist_and_finalize(
    storage: Option<&B2StorageClient>,
    local_store: &LocalStore,
    worker_result: WorkerResult,
) -> Result<Asset, String> {
    let file_bytes = BASE64_STANDARD
        .decode(&worker_result.file_content_base64)
        .map_err(|e| format!("Failed to decode generated file content: {e}"))?;

    let key = worker_result.asset.b2_key.clone();
    let mime = worker_result.asset.metadata.mime_type.clone();

    match storage {
        Some(storage) => {
            storage
                .upload_object(&key, file_bytes.clone(), &mime)
                .await
                .map_err(|e| format!("Failed to upload generated asset to B2: {e}"))?;

            if let Err(e) = storage.upload_lineage(&worker_result.lineage).await {
                warn!(
                    "Lineage sidecar upload failed for '{key}' (asset uploaded successfully): {e}"
                );
            }

            // Also mirror the lineage (and bytes) into the local store as a fallback, so provenance
            // and the in-UI viewer keep working even if the B2 sidecar upload didn't stick or the
            // bucket is briefly unreachable on read.
            if let Ok(json) = serde_json::to_string(&worker_result.lineage) {
                let _ = local_store.put_lineage(&key, &json);
            }
            let _ = local_store.put_blob(&key, &file_bytes, &mime);
        }
        None => {
            // Offline: store bytes + lineage on disk so viewing and provenance still work.
            if let Err(e) = local_store.put_blob(&key, &file_bytes, &mime) {
                return Err(format!("Failed to store generated asset locally: {e}"));
            }
            match serde_json::to_string(&worker_result.lineage) {
                Ok(json) => {
                    if let Err(e) = local_store.put_lineage(&key, &json) {
                        warn!("Failed to store lineage locally for '{key}': {e}");
                    }
                }
                Err(e) => warn!("Failed to serialize lineage for '{key}': {e}"),
            }
            info!("No B2 bucket connected — stored generated asset '{key}' in the local store");
        }
    }

    Ok(worker_result.asset)
}
