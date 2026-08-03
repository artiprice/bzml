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

    async fn execute_download(
        &self,
        model_id: &str,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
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

        info!(
            "Starting download for HF repo '{repo_id}' into '{}'...",
            target_dir.display()
        );

        let client = reqwest::Client::new();

        // 1. Fetch Repo Metadata from Hugging Face API to find the correct weight file(s).
        let api_url = format!("https://huggingface.co/api/models/{repo_id}");
        let mut weight_filename = String::from("model.safetensors"); // Default fallback
        // Full list of files in the repo (used to resolve SD components against what actually exists).
        let mut repo_files: Vec<String> = Vec::new();

        match client.get(&api_url).send().await {
            Ok(resp) if resp.status().is_success() => {
                // Parse manually via serde_json to avoid needing the reqwest/json feature
                if let Ok(bytes) = resp.bytes().await
                    && let Ok(json) = serde_json::from_slice::<serde_json::Value>(&bytes)
                    && let Some(siblings) = json.get("siblings").and_then(|s| s.as_array())
                {
                    for sib in siblings {
                        if let Some(fname) = sib.get("rfilename").and_then(|f| f.as_str()) {
                            repo_files.push(fname.to_string());
                        }
                    }

                    let mut found = None;
                    // Look for the most common optimal weight formats
                    for ext in &[".gguf", ".safetensors", ".bin", ".pt"] {
                        for fname in &repo_files {
                            if fname.ends_with(ext) && !fname.contains("openvino") {
                                found = Some(fname.clone());
                                break;
                            }
                        }
                        if found.is_some() {
                            break;
                        }
                    }

                    if let Some(f) = found {
                        weight_filename = f;
                        info!("Detected weight file via HF API: {}", weight_filename);
                    }
                }
            }
            _ => {
                warn!(
                    "Failed to fetch HF API metadata for '{}', using fallback '{}'",
                    repo_id, weight_filename
                );
            }
        }

        // 2. Download the detected weight file
        // For text-to-image models we fetch the full Stable Diffusion diffusers file set (four
        // files across subfolders) so the native Candle engine can run real inference. For other
        // classes we fall back to fetching the single primary weight file discovered above.
        let is_sd_image = matches!(
            entry.class,
            crate::domain::model_registry::ModelClass::TextToImage
        );

        // A text-to-image model only gets the full SD diffusers treatment if the repo actually
        // contains the SD component layout (a unet/ and a text_encoder/). Many "text to image"
        // entries (e.g. a standalone VAE like TAESD, or a single-file checkpoint) don't — for those
        // we fall through to the generic single-file download below so registration still succeeds.
        let has_sd_layout = is_sd_image && repo_has_sd_layout(&repo_files);

        if has_sd_layout {
            // Resolve each SD component against the files that ACTUALLY exist in the repo, then
            // download them into the canonical diffusers layout that the native engine expects.
            // `local_rel` is the fixed destination path; `remote` is chosen from the repo listing.
            let components: [(&str, &str, &[&str]); 3] = [
                (
                    "text_encoder",
                    "text_encoder/model.safetensors",
                    &[
                        "text_encoder/model.safetensors",
                        "text_encoder/model.fp16.safetensors",
                    ],
                ),
                (
                    "unet",
                    "unet/diffusion_pytorch_model.safetensors",
                    &[
                        "unet/diffusion_pytorch_model.safetensors",
                        "unet/diffusion_pytorch_model.fp16.safetensors",
                    ],
                ),
                (
                    "vae",
                    "vae/diffusion_pytorch_model.safetensors",
                    &[
                        "vae/diffusion_pytorch_model.safetensors",
                        "vae/diffusion_pytorch_model.fp16.safetensors",
                    ],
                ),
            ];

            let total_units = components.len() + 1; // + tokenizer

            for (done, (name, local_rel, candidates)) in components.into_iter().enumerate() {
                // Prefer a file that the repo actually lists; if the listing is empty (API failed),
                // fall back to the first canonical candidate and let the download 404 surface.
                let remote = pick_repo_file(&repo_files, candidates)
                    .unwrap_or_else(|| candidates[0].to_string());
                let url = format!("https://huggingface.co/{repo_id}/resolve/main/{remote}");
                download_file_to(&client, &url, &target_dir.join(local_rel), |pct_file| {
                    let overall = ((done as f32 + pct_file / 100.0) / total_units as f32) * 100.0;
                    entry.status = ModelStatus::Downloading {
                        progress_pct: overall,
                    };
                    let _ = l2.save_model(&entry);
                })
                .await
                .map_err(|e| {
                    let msg = format!("Failed to download {name} weights ({remote}): {e}");
                    entry.status = ModelStatus::Error(msg.clone());
                    let _ = l2.save_model(&entry);
                    msg
                })?;
            }

            // Tokenizer: prefer one in the repo, else the canonical CLIP tokenizer.
            let tok_path = target_dir.join("tokenizer.json");
            let tok_candidates = ["tokenizer.json", "tokenizer/tokenizer.json"];
            let tok_downloaded = if let Some(remote) = pick_repo_file(&repo_files, &tok_candidates)
            {
                let url = format!("https://huggingface.co/{repo_id}/resolve/main/{remote}");
                download_file_to(&client, &url, &tok_path, |_| {})
                    .await
                    .is_ok()
            } else {
                false
            };
            if !tok_downloaded {
                let clip_tok = "https://huggingface.co/openai/clip-vit-base-patch32/resolve/main/tokenizer.json";
                download_file_to(&client, clip_tok, &tok_path, |_| {})
                    .await
                    .map_err(|e| {
                        let msg = format!("Failed to download tokenizer.json: {e}");
                        entry.status = ModelStatus::Error(msg.clone());
                        let _ = l2.save_model(&entry);
                        msg
                    })?;
            }

            // local_path is the MODEL DIRECTORY (the SD engine resolves the files under it).
            entry.kind = ModelTargetKind::LocalHuggingFace {
                repo_id,
                local_path: Some(target_dir.clone()),
            };
            entry.status = ModelStatus::Ready;
            l2.save_model(&entry)?;
            info!(
                "SD model '{model_id}' download organized into diffusers layout at '{}'.",
                target_dir.display()
            );
            return Ok(());
        }

        let model_file_url =
            format!("https://huggingface.co/{repo_id}/resolve/main/{weight_filename}");

        // Use the actual filename without any leading path directories (e.g. unet/model.safetensors -> model.safetensors)
        let safe_local_filename = weight_filename
            .split('/')
            .next_back()
            .unwrap_or("model.safetensors");
        let local_file_path = target_dir.join(safe_local_filename);

        let response = client.get(&model_file_url).send().await?;

        if !response.status().is_success() {
            let err_msg = format!(
                "HTTP Error {}: Repo or weight file not found at {}",
                response.status(),
                model_file_url
            );
            entry.status = ModelStatus::Error(err_msg.clone());
            l2.save_model(&entry)?;
            return Err(err_msg.into());
        }

        let total_size = response.content_length().unwrap_or(1);
        let mut downloaded: u64 = 0;

        let mut file = File::create(&local_file_path).await?;
        let mut stream = response.bytes_stream();

        // Throttle status persistence: writing to the LSM store on every chunk would mean thousands
        // of writes for a multi-GB model. Persist at most ~every 1% of progress or every 500ms,
        // whichever comes first, so the polling UI still updates smoothly and in real time.
        use futures_util::StreamExt;
        let mut last_persisted_pct: f32 = -1.0;
        let mut last_persist_at = std::time::Instant::now();
        while let Some(chunk_result) = stream.next().await {
            let chunk = chunk_result?;
            file.write_all(&chunk).await?;
            downloaded += chunk.len() as u64;

            let pct = (downloaded as f32 / total_size as f32) * 100.0;
            let advanced_enough = pct - last_persisted_pct >= 1.0;
            let time_elapsed = last_persist_at.elapsed().as_millis() >= 500;
            if advanced_enough || time_elapsed {
                entry.status = ModelStatus::Downloading { progress_pct: pct };
                let _ = l2.save_model(&entry);
                last_persisted_pct = pct;
                last_persist_at = std::time::Instant::now();
            }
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

/// Returns `true` if a repo file listing contains the Stable Diffusion diffusers component layout
/// (both a `unet/` and a `text_encoder/` directory). Used to decide whether a text-to-image model
/// can be fetched as a full SD pipeline or must fall back to a generic single-file download.
fn repo_has_sd_layout(repo_files: &[String]) -> bool {
    repo_files.iter().any(|f| f.starts_with("unet/"))
        && repo_files.iter().any(|f| f.starts_with("text_encoder/"))
}

/// Chooses the best **safetensors** file from a repo listing for a desired SD component.
///
/// Tries each preferred candidate path in order (exact match against the repo's file list). If none
/// match exactly, falls back to any listed `.safetensors` file in the same top-level subfolder as
/// the first candidate — this handles repos that name their weights slightly differently while still
/// living in `unet/`, `vae/`, etc. Only safetensors are considered because the Candle loader
/// (`build_unet`/`build_vae`/`build_clip_transformer`) reads safetensors; a `.bin` would not parse.
/// Returns `None` if the listing is empty or nothing suitable is found.
fn pick_repo_file(repo_files: &[String], candidates: &[&str]) -> Option<String> {
    if repo_files.is_empty() {
        return None;
    }
    // 1. Exact candidate match.
    for cand in candidates {
        if repo_files.iter().any(|f| f == cand) {
            return Some((*cand).to_string());
        }
    }
    // 2. Same-subfolder safetensors file (e.g. any `unet/*.safetensors`).
    let subfolder = candidates[0].split('/').next().unwrap_or("");
    let prefix = format!("{subfolder}/");
    let is_json = candidates[0].ends_with(".json");
    let mut best: Option<&String> = None;
    for f in repo_files {
        if subfolder.is_empty() || f.starts_with(&prefix) {
            // For weight components require safetensors; for the tokenizer require .json.
            let acceptable = if is_json {
                f.ends_with(".json")
            } else {
                f.ends_with(".safetensors") && !f.contains("openvino")
            };
            if acceptable {
                // Prefer non-fp16 full-precision weights when both are present.
                match best {
                    Some(cur) if cur.contains("fp16") && !f.contains("fp16") => best = Some(f),
                    None => best = Some(f),
                    _ => {}
                }
            }
        }
    }
    best.cloned()
}

/// Downloads a single file from `url` into `dest` (creating parent dirs), reporting percentage
/// progress via `on_progress`. Errors on non-success HTTP status.
async fn download_file_to<F: FnMut(f32) + Send>(
    client: &reqwest::Client,
    url: &str,
    dest: &Path,
    mut on_progress: F,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    use futures_util::StreamExt;

    if let Some(parent) = dest.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }

    let response = client.get(url).send().await?;
    if !response.status().is_success() {
        return Err(format!("HTTP {} for {url}", response.status()).into());
    }

    let total = response.content_length().unwrap_or(1).max(1);
    let mut downloaded: u64 = 0;
    let mut file = File::create(dest).await?;
    let mut stream = response.bytes_stream();
    let mut last = std::time::Instant::now();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        file.write_all(&chunk).await?;
        downloaded += chunk.len() as u64;
        if last.elapsed().as_millis() >= 500 {
            on_progress((downloaded as f32 / total as f32) * 100.0);
            last = std::time::Instant::now();
        }
    }
    file.flush().await?;
    on_progress(100.0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::pick_repo_file;

    fn files(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn picks_exact_candidate_when_present() {
        let repo = files(&[
            "unet/diffusion_pytorch_model.safetensors",
            "vae/diffusion_pytorch_model.safetensors",
            "model_index.json",
        ]);
        let got = pick_repo_file(
            &repo,
            &[
                "unet/diffusion_pytorch_model.safetensors",
                "unet/diffusion_pytorch_model.fp16.safetensors",
            ],
        );
        assert_eq!(
            got.as_deref(),
            Some("unet/diffusion_pytorch_model.safetensors")
        );
    }

    #[test]
    fn falls_back_to_fp16_when_only_variant_present() {
        let repo = files(&["unet/diffusion_pytorch_model.fp16.safetensors"]);
        let got = pick_repo_file(&repo, &["unet/diffusion_pytorch_model.safetensors"]);
        assert_eq!(
            got.as_deref(),
            Some("unet/diffusion_pytorch_model.fp16.safetensors")
        );
    }

    #[test]
    fn prefers_full_precision_over_fp16_in_same_subfolder() {
        // Both present but neither matches the exact candidate name -> same-subfolder fallback,
        // which must prefer the non-fp16 file.
        let repo = files(&["unet/model.fp16.safetensors", "unet/model.safetensors"]);
        let got = pick_repo_file(&repo, &["unet/diffusion_pytorch_model.safetensors"]);
        assert_eq!(got.as_deref(), Some("unet/model.safetensors"));
    }

    #[test]
    fn matches_subfolder_weight_with_different_name() {
        let repo = files(&["vae/sd-vae-ft-mse.safetensors", "README.md"]);
        let got = pick_repo_file(&repo, &["vae/diffusion_pytorch_model.safetensors"]);
        assert_eq!(got.as_deref(), Some("vae/sd-vae-ft-mse.safetensors"));
    }

    #[test]
    fn ignores_openvino_bin_and_non_weight_files() {
        // Only safetensors are acceptable for weight components: openvino, .bin, and .json are all
        // rejected (Candle can't load them).
        let repo = files(&[
            "unet/openvino_model.safetensors",
            "unet/diffusion_pytorch_model.bin",
            "unet/config.json",
        ]);
        let got = pick_repo_file(&repo, &["unet/diffusion_pytorch_model.safetensors"]);
        assert_eq!(
            got, None,
            "openvino, .bin and .json must not be selected as weights"
        );
    }

    #[test]
    fn tokenizer_json_mode_matches_subdir_and_ignores_weights() {
        // Tokenizer resolution is .json-mode: it must find a json and never a safetensors.
        let repo = files(&["tokenizer/tokenizer.json", "text_encoder/model.safetensors"]);
        let got = pick_repo_file(&repo, &["tokenizer.json", "tokenizer/tokenizer.json"]);
        assert_eq!(got.as_deref(), Some("tokenizer/tokenizer.json"));

        let only_weights = files(&["model.safetensors"]);
        assert_eq!(pick_repo_file(&only_weights, &["tokenizer.json"]), None);
    }

    #[test]
    fn empty_listing_returns_none() {
        assert_eq!(
            pick_repo_file(&[], &["unet/diffusion_pytorch_model.safetensors"]),
            None
        );
    }

    #[test]
    fn detects_full_sd_layout() {
        use super::repo_has_sd_layout;
        let sd = files(&[
            "text_encoder/model.safetensors",
            "unet/diffusion_pytorch_model.safetensors",
            "vae/diffusion_pytorch_model.safetensors",
        ]);
        assert!(repo_has_sd_layout(&sd));
    }

    #[test]
    fn taesd_and_single_file_are_not_sd_layout() {
        use super::repo_has_sd_layout;
        // TAESD: a standalone VAE, no unet/ or text_encoder/.
        let taesd = files(&[
            "taesd_encoder.safetensors",
            "taesd_decoder.safetensors",
            "diffusion_pytorch_model.safetensors",
        ]);
        assert!(
            !repo_has_sd_layout(&taesd),
            "TAESD must not be treated as full SD"
        );

        // Single-file checkpoint at repo root.
        let single = files(&["dreamshaper_8.safetensors", "README.md"]);
        assert!(!repo_has_sd_layout(&single));

        // Empty listing (API failed) -> safe fallback to single-file.
        assert!(!repo_has_sd_layout(&[]));

        // Partial layout (unet but no text_encoder) must not be attempted as full SD.
        let partial = files(&["unet/diffusion_pytorch_model.safetensors"]);
        assert!(!repo_has_sd_layout(&partial));
    }
}
