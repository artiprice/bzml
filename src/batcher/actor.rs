//! # Dynamic Batcher Actor Loop

#![forbid(unsafe_code)]

use std::time::Duration;

use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine as _;
use tokio::sync::mpsc;
use tokio::task::JoinSet;
use tracing::{error, warn};

use super::task::InferenceTask;
use crate::domain::Asset;
use crate::orchestrator::{PythonGenblazeWorker, WorkerResult};
use crate::storage::SharedStorage;
use crate::storage::B2StorageClient;

/// Main background loop for the dynamic batcher actor.
pub async fn run_actor_loop(
    mut rx: mpsc::Receiver<InferenceTask>,
    max_batch_size: usize,
    batch_window_ms: u64,
    worker: PythonGenblazeWorker,
    storage: SharedStorage,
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
            // Snapshot the currently-connected client for this dispatch (may be `None`).
            let current_client = {
                let guard = storage.load();
                (**guard).clone()
            };
            dispatch_batch(current_batch, &worker, current_client).await;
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
) {
    let mut join_set = JoinSet::new();

    for task in batch {
        let worker = worker.clone();
        let storage = storage.clone();
        join_set.spawn(async move {
            let outcome = worker
                .execute_transformation(&task.asset_id, task.transformation, &task.prompt)
                .await;

            let result = match outcome {
                Ok(worker_result) => persist_and_finalize(storage.as_ref(), worker_result).await,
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

/// Uploads the generated asset (and its lineage sidecar) to B2 when a bucket is connected.
///
/// If no bucket is connected (`storage` is `None`), generation still succeeds and the asset is
/// returned so the UI can display it — it simply isn't persisted remotely until a bucket is
/// connected and a sync/re-run occurs. This keeps offline/local generation fully functional.
async fn persist_and_finalize(
    storage: Option<&B2StorageClient>,
    worker_result: WorkerResult,
) -> Result<Asset, String> {
    let Some(storage) = storage else {
        warn!(
            "No B2 bucket connected — generated asset '{}' kept in the library but not uploaded",
            worker_result.asset.b2_key
        );
        return Ok(worker_result.asset);
    };

    let file_bytes = BASE64_STANDARD
        .decode(&worker_result.file_content_base64)
        .map_err(|e| format!("Failed to decode generated file content: {e}"))?;

    storage
        .upload_object(
            &worker_result.asset.b2_key,
            file_bytes,
            &worker_result.asset.metadata.mime_type,
        )
        .await
        .map_err(|e| format!("Failed to upload generated asset to B2: {e}"))?;

    if let Err(e) = storage.upload_lineage(&worker_result.lineage).await {
        warn!(
            "Lineage sidecar upload failed for '{}' (asset itself uploaded successfully): {e}",
            worker_result.asset.b2_key
        );
    }

    Ok(worker_result.asset)
}
