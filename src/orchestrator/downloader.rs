//! # Hugging Face Model Downloader Subsystem
//!
//! Streams model weight files directly into local volume cache.

#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use tokio::fs::{self, File};
use tokio::io::AsyncWriteExt;
use tracing::{error, info, warn};

use crate::cache::CacheManager;
use crate::domain::model_registry::{ModelStatus, ModelTargetKind};

/// Orchestrates background downloads from Hugging Face Hub into local mounted disk storage.
#[derive(Clone)]
pub struct ModelDownloader {
    cache_manager: CacheManager,
    download_dir: PathBuf,
}

impl ModelDownloader {
    /// Creates a new `ModelDownloader` targeting a mounted disk directory (e.g. `./data/models`).
    pub fn new(cache_manager: CacheManager, download_dir: impl AsRef<Path>) -> Self {
        Self {
            cache_manager,
            download_dir: download_dir.as_ref().to_path_buf(),
        }
    }

    /// Triggers an asynchronous background task to download model files for a registered entry.
    pub fn spawn_download_task(&self, model_id: String) {
        let downloader = self.clone();

        tokio::spawn(async move {
            if let Err(e) = downloader.execute_download(&model_id).await {
                error!("Download task failed for model '{model_id}': {e}");
            }
        });
    }

    async fn execute_download(&self, model_id: &str) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let l2 = self.cache_manager.l2();
        let Some(mut entry) = l2.get_model(model_id)? else {
            return Err(format!("Model '{model_id}' not found in registry").into());
        };

        let repo_id = match &entry.kind {
            ModelTargetKind::LocalHuggingFace { repo_id, .. } => repo_id.clone(),
            ModelTargetKind::ExternalApi { .. } => {
                return Err("Cannot download an external API target".into());
            }
        };

        // Create target directory inside persistent volume
        let safe_folder = repo_id.replace('/', "--");
        let target_dir = self.download_dir.join(&safe_folder);
        fs::create_dir_all(&target_dir).await?;

        // Update status in Fjall database -> Downloading
        entry.status = ModelStatus::Downloading { progress_pct: 0.0 };
        l2.save_model(&entry)?;

        info!("Starting download for HF repo '{repo_id}' into '{}'...", target_dir.display());

        let client = reqwest::Client::new();
        
        // 1. Fetch Repo Metadata from Hugging Face API to find the correct weight file
        let api_url = format!("https://huggingface.co/api/models/{repo_id}");
        let mut weight_filename = String::from("model.safetensors"); // Default fallback
        
        match client.get(&api_url).send().await {
            Ok(resp) if resp.status().is_success() => {
                // Parse manually via serde_json to avoid needing the reqwest/json feature
                if let Ok(bytes) = resp.bytes().await {
                    if let Ok(json) = serde_json::from_slice::<serde_json::Value>(&bytes) {
                        if let Some(siblings) = json.get("siblings").and_then(|s| s.as_array()) {
                            let mut found = None;
                            
                            // Look for the most common optimal weight formats
                            for ext in &[".gguf", ".safetensors", ".bin", ".pt"] {
                                for sib in siblings {
                                    if let Some(fname) = sib.get("rfilename").and_then(|f| f.as_str()) {
                                        if fname.ends_with(ext) && !fname.contains("openvino") {
                                            found = Some(fname.to_string());
                                            break;
                                        }
                                    }
                                }
                                if found.is_some() { break; }
                            }
                            
                            if let Some(f) = found {
                                weight_filename = f;
                                info!("Detected weight file via HF API: {}", weight_filename);
                            }
                        }
                    }
                }
            }
            _ => {
                warn!("Failed to fetch HF API metadata for '{}', using fallback '{}'", repo_id, weight_filename);
            }
        }

        // 2. Download the detected weight file
        let model_file_url = format!("https://huggingface.co/{repo_id}/resolve/main/{weight_filename}");
        
        // Use the actual filename without any leading path directories (e.g. unet/model.safetensors -> model.safetensors)
        let safe_local_filename = weight_filename.split('/').last().unwrap_or("model.safetensors");
        let local_file_path = target_dir.join(safe_local_filename);

        let response = client.get(&model_file_url).send().await?;

        if !response.status().is_success() {
            let err_msg = format!("HTTP Error {}: Repo or weight file not found at {}", response.status(), model_file_url);
            entry.status = ModelStatus::Error(err_msg.clone());
            l2.save_model(&entry)?;
            return Err(err_msg.into());
        }

        let total_size = response.content_length().unwrap_or(1);
        let mut downloaded: u64 = 0;

        let mut file = File::create(&local_file_path).await?;
        let mut stream = response.bytes_stream();

        use futures_util::StreamExt;
        while let Some(chunk_result) = stream.next().await {
            let chunk = chunk_result?;
            file.write_all(&chunk).await?;
            downloaded += chunk.len() as u64;

            let pct = (downloaded as f32 / total_size as f32) * 100.0;
            entry.status = ModelStatus::Downloading { progress_pct: pct };
            let _ = l2.save_model(&entry);
        }

        file.flush().await?;

        // Finalize model entry in Fjall database -> Ready
        entry.kind = ModelTargetKind::LocalHuggingFace {
            repo_id,
            local_path: Some(local_file_path),
        };
        entry.status = ModelStatus::Ready;
        l2.save_model(&entry)?;

        info!("Model '{model_id}' download completed successfully.");
        Ok(())
    }
}
