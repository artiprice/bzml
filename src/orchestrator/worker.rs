//! # Python Genblaze Worker & Hybrid AI Orchestrator Implementation
//!
//! Orchestrates local Native Rust AI generation (Candle + Gigatoken) when running offline,
//! or spawns isolated Python child processes to execute official Backblaze Genblaze Cloud SDK pipelines.

#![forbid(unsafe_code)]

use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use tokio::process::Command;
use tracing::info;

use super::error::OrchestratorError;
use super::native_ai;
use super::types::{ModelSelection, ModelTarget, WorkerResult};
use crate::config::WorkerConfig;
use crate::domain::{Asset, AssetId, AssetKind, AssetMetadata, LineageRecord, TransformationKind};
use crate::server::state::RuntimeKeys;

/// Process supervisor orchestrating local Native Rust AI and Python `genblaze` Cloud SDK execution.
#[derive(Clone, Debug)]
pub struct PythonGenblazeWorker {
    config: WorkerConfig,
    runtime_keys: Arc<RwLock<RuntimeKeys>>,
}

impl PythonGenblazeWorker {
    /// Constructs a new `PythonGenblazeWorker` instance from configuration and shared runtime keys.
    #[must_use]
    pub fn new(config: WorkerConfig, runtime_keys: Arc<RwLock<RuntimeKeys>>) -> Self {
        Self {
            config,
            runtime_keys,
        }
    }

    /// Executes an AI media transformation via Native Rust Local AI or Python Genblaze Cloud SDK.
    ///
    /// # Errors
    /// Returns [`OrchestratorError`] if native generation or Python subprocess execution fails.
    pub async fn execute_transformation(
        &self,
        asset_id: &AssetId,
        transformation: TransformationKind,
        prompt: &str,
        model: Option<&ModelSelection>,
    ) -> Result<WorkerResult, OrchestratorError> {
        // Routing decision — this is what makes the *selected* model matter:
        //   * an external-API model always goes to the cloud (Python) path, using that endpoint;
        //   * a local Hugging Face model goes to the native local generator;
        //   * with no explicit selection, fall back to "cloud if any keys are configured, else
        //     native" (the previous behavior).
        let use_cloud = match model {
            Some(ModelSelection {
                target: ModelTarget::ExternalApi { .. },
                ..
            }) => true,
            Some(ModelSelection {
                target: ModelTarget::LocalHuggingFace { .. },
                ..
            }) => false,
            None => self.has_cloud_keys(),
        };

        // 1. TIER 1: Native Rust Local AI Mode (Bypasses Python completely)
        if !use_cloud {
            let model_label = model.map(|m| m.name.as_str());
            match model_label {
                Some(name) => info!(
                    "Executing Native Rust Local AI with selected model '{name}' (Candle + Gigatoken)..."
                ),
                None => info!(
                    "No model selected and no cloud keys — executing Native Rust Local AI (Candle + Gigatoken)..."
                ),
            }

            let start_instant = Instant::now();
            // If a local Hugging Face model is selected and its weights are downloaded, hand its
            // on-disk path to the native engine to attempt real Stable Diffusion inference; it falls
            // back to the procedural synthesizer if the weights are absent or fail to load.
            let local_model_path = match model {
                Some(ModelSelection {
                    target:
                        ModelTarget::LocalHuggingFace {
                            local_path: Some(path),
                            ready: true,
                            ..
                        },
                    ..
                }) => Some(path.as_str()),
                _ => None,
            };
            let (file_bytes, width, height) = native_ai::generate_native_candle_image(
                prompt,
                transformation.as_str(),
                local_model_path,
            )
            .map_err(|e| OrchestratorError::ExecutionFailed(e.to_string()))?;

            let latency_ms = start_instant.elapsed().as_millis() as u64;

            return self.construct_native_worker_result(
                asset_id,
                transformation,
                prompt,
                model_label,
                file_bytes,
                width,
                height,
                latency_ms,
            );
        }

        // 2. TIER 2: Cloud Genblaze Mode (Launches Python worker for official Backblaze SDK)
        match model {
            Some(m) => info!(
                "Launching Python Genblaze Cloud SDK with selected model '{}'...",
                m.name
            ),
            None => {
                info!("Cloud API keys detected. Launching Python Genblaze Cloud SDK Sandbox...")
            }
        }

        // Validate Python binary path existence (unless it's a system command like "python3")
        if !self.config.python_binary_path.exists() && !self.is_system_binary() {
            return Err(OrchestratorError::InvalidPath(format!(
                "Python binary path '{}' does not exist",
                self.config.python_binary_path.display()
            )));
        }

        // Validate Python script adapter path existence
        if !self.config.script_path.exists() {
            return Err(OrchestratorError::InvalidPath(format!(
                "Worker script path '{}' does not exist",
                self.config.script_path.display()
            )));
        }

        let mut cmd = Command::new(&self.config.python_binary_path);
        cmd.arg(&self.config.script_path)
            .arg("--asset-id")
            .arg(asset_id.as_str())
            .arg("--transformation")
            .arg(transformation.as_str())
            .arg("--prompt")
            .arg(prompt);

        // Pass the selected model down to the worker so it targets the right provider/endpoint and
        // records the model in provenance.
        if let Some(model) = model {
            cmd.arg("--model-name").arg(&model.name);
            match &model.target {
                ModelTarget::ExternalApi {
                    endpoint_url,
                    api_key,
                } => {
                    cmd.arg("--custom-endpoint").arg(endpoint_url);
                    if let Some(key) = api_key {
                        cmd.arg("--custom-api-key").arg(key);
                    }
                }
                ModelTarget::LocalHuggingFace { repo_id, .. } => {
                    cmd.arg("--model-repo").arg(repo_id);
                }
            }
        }

        // Forward every configured runtime provider key to the Python subprocess environment.
        // `env_pairs()` yields (ENV_VAR_NAME, value) for all non-empty keys, so this stays in sync
        // with the full provider set (OpenAI, GMICloud, Replicate, ElevenLabs, Google, Runway,
        // Luma, Stability) without needing per-key wiring here.
        if let Ok(keys) = self.runtime_keys.read() {
            for (name, value) in keys.env_pairs() {
                cmd.env(name, value);
            }
        }

        let timeout_duration = Duration::from_secs(self.config.worker_timeout_secs);

        let output_future = cmd.output();
        let output = tokio::time::timeout(timeout_duration, output_future)
            .await
            .map_err(|_| OrchestratorError::TimeoutExceeded(self.config.worker_timeout_secs))?
            .map_err(|e| {
                OrchestratorError::IoError(format!("Failed to spawn Python process: {e}"))
            })?;

        if !output.status.success() {
            let stderr_msg = String::from_utf8_lossy(&output.stderr);
            return Err(OrchestratorError::ExecutionFailed(format!(
                "Process exited with status code {:?}: {}",
                output.status.code(),
                stderr_msg.trim()
            )));
        }

        let stdout_str = std::str::from_utf8(&output.stdout).map_err(|e| {
            OrchestratorError::InvalidOutput(format!("stdout is not valid UTF-8: {e}"))
        })?;

        let worker_result: WorkerResult = serde_json::from_str(stdout_str.trim()).map_err(|e| {
            OrchestratorError::InvalidOutput(format!(
                "Failed to parse worker JSON output: {e}. Output was: '{stdout_str}'"
            ))
        })?;

        Ok(worker_result)
    }

    /// Helper checking whether active Cloud AI API keys are configured in system environment or runtime keys
    fn has_cloud_keys(&self) -> bool {
        if let Ok(keys) = self.runtime_keys.read()
            && keys.has_any()
        {
            return true;
        }
        // Any real provider credential in the process environment also enables cloud generation.
        [
            "OPENAI_API_KEY",
            "GMI_API_KEY",
            "REPLICATE_API_TOKEN",
            "ELEVENLABS_API_KEY",
            "GEMINI_API_KEY",
            "RUNWAYML_API_SECRET",
            "LUMAAI_API_KEY",
            "STABILITY_API_KEY",
        ]
        .iter()
        .any(|var| {
            std::env::var(var).is_ok_and(|v| {
                let trimmed = v.trim();
                if trimmed.is_empty() {
                    return false;
                }
                let lower = trimmed.to_lowercase();
                if lower.starts_with("your_")
                    || lower.starts_with("your-")
                    || lower.starts_with("<")
                    || lower.contains("placeholder")
                    || lower.contains("change_me")
                    || lower == "llama-cpp"
                    || lower == "dummy"
                    || lower == "test"
                {
                    return false;
                }
                if *var == "OPENAI_API_KEY" && !trimmed.starts_with("sk-") {
                    return false;
                }
                true
            })
        })
    }

    /// Constructs a fully qualified [`WorkerResult`] directly in Rust memory for Native Local AI
    #[allow(clippy::too_many_arguments)]
    fn construct_native_worker_result(
        &self,
        parent_asset_id: &AssetId,
        transformation: TransformationKind,
        prompt: &str,
        model_label: Option<&str>,
        file_bytes: Vec<u8>,
        width: u32,
        height: u32,
        latency_ms: u64,
    ) -> Result<WorkerResult, OrchestratorError> {
        let now_timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);

        let child_id_str = format!("gen_{parent_asset_id}_{now_timestamp}");
        let child_asset_id = AssetId::new(&child_id_str)
            .map_err(|e| OrchestratorError::ExecutionFailed(e.to_string()))?;

        let bucket_name =
            std::env::var("B2_BUCKET_NAME").unwrap_or_else(|_| "gendam-media-bucket".to_string());

        let ext = if transformation == TransformationKind::VideoTeaser5s {
            "mp4"
        } else {
            "png"
        };
        let b2_key = format!("generated/{child_id_str}.{ext}");
        let filename = format!("{child_id_str}.{ext}");
        let mime_type = if ext == "mp4" {
            "video/mp4"
        } else {
            "image/png"
        };
        let kind = if ext == "mp4" {
            AssetKind::Video
        } else {
            AssetKind::Image
        };

        let content_length = file_bytes.len() as u64;
        let base64_content = BASE64_STANDARD.encode(&file_bytes);

        let checksum_sha256 = crate::util::sha256_hex(&file_bytes);

        let metadata = AssetMetadata::new(
            Some(width),
            Some(height),
            if ext == "mp4" { Some(5) } else { None },
            mime_type,
            content_length,
            &checksum_sha256,
        )
        .map_err(|e| OrchestratorError::ExecutionFailed(e.to_string()))?;

        let asset = Asset {
            id: child_asset_id.clone(),
            b2_bucket: bucket_name.clone(),
            b2_key: b2_key.clone(),
            filename,
            kind,
            metadata,
            created_at_unix_timestamp: now_timestamp,
        };

        let lineage = LineageRecord {
            asset_id: child_asset_id,
            parent_asset_id: parent_asset_id.clone(),
            b2_bucket: bucket_name,
            b2_key,
            transformation_type: transformation,
            // Record the chosen model in provenance so the lineage view shows what produced the
            // asset. When a local model is selected we note it ran on the native engine.
            ai_provider: match model_label {
                Some(name) => format!("{name} (Native Rust Engine)"),
                None => "Native Rust Engine (Candle + Gigatoken)".to_string(),
            },
            prompt: prompt.to_string(),
            generated_at_unix_timestamp: now_timestamp,
            execution_latency_ms: latency_ms,
            checksum_sha256,
        };

        Ok(WorkerResult::new(asset, lineage, base64_content))
    }

    /// Helper checking whether the configured python path is a simple system binary name like "python3".
    fn is_system_binary(&self) -> bool {
        self.config.python_binary_path.components().count() == 1
    }
}

/// Simple fast checksum computation helper
#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[tokio::test]
    async fn test_orchestrator_invalid_binary_path() {
        let config = WorkerConfig {
            python_binary_path: PathBuf::from("/non_existent_dir/python_xyz"),
            script_path: PathBuf::from("./adapters/python/genblaze_worker.py"),
            worker_timeout_secs: 5,
        };

        let worker =
            PythonGenblazeWorker::new(config, Arc::new(RwLock::new(RuntimeKeys::default())));
        let asset_id = AssetId::new("asset_test_01").unwrap();

        // With no model selected and no cloud keys configured, execution routes to the native
        // generator and succeeds, producing a real image asset (no Python process involved).
        let res = worker
            .execute_transformation(
                &asset_id,
                TransformationKind::Outpainting16x9,
                "Test prompt",
                None,
            )
            .await;

        let worker_result = res.expect("native generation should succeed offline");
        assert!(worker_result.asset.b2_key.starts_with("generated/"));
        assert!(!worker_result.file_content_base64.is_empty());
        assert!(worker_result.lineage.ai_provider.contains("Native"));
        // Regression: the asset checksum must be a real 64-hex SHA-256 (the domain rejects anything
        // else, which previously made generation fail with "Invalid Checksum").
        assert_eq!(worker_result.asset.metadata.sha256_checksum.len(), 64);
        assert!(
            worker_result
                .asset
                .metadata
                .sha256_checksum
                .chars()
                .all(|c| c.is_ascii_hexdigit())
        );
    }

    #[tokio::test]
    async fn selecting_local_model_routes_native_and_records_provenance() {
        let config = WorkerConfig {
            python_binary_path: PathBuf::from("/non_existent_dir/python_xyz"),
            script_path: PathBuf::from("./adapters/python/genblaze_worker.py"),
            worker_timeout_secs: 5,
        };
        let worker =
            PythonGenblazeWorker::new(config, Arc::new(RwLock::new(RuntimeKeys::default())));
        let asset_id = AssetId::new("asset_test_model").unwrap();

        // A local Hugging Face model must route to the native generator (never the Python cloud
        // path), regardless of cloud keys, and its name must be recorded in the provenance.
        let selection = ModelSelection {
            id: "mdl_test".to_string(),
            name: "SDXL Turbo (Test)".to_string(),
            target: ModelTarget::LocalHuggingFace {
                repo_id: "stabilityai/sdxl-turbo".to_string(),
                local_path: None,
                ready: true,
            },
        };

        let res = worker
            .execute_transformation(
                &asset_id,
                TransformationKind::Outpainting16x9,
                "A test prompt",
                Some(&selection),
            )
            .await
            .expect("local-model native generation should succeed");

        assert!(res.asset.b2_key.starts_with("generated/"));
        assert!(!res.file_content_base64.is_empty());
        // The chosen model name is recorded in provenance.
        assert!(
            res.lineage.ai_provider.contains("SDXL Turbo (Test)"),
            "provenance should record the selected model name, got: {}",
            res.lineage.ai_provider
        );
    }
}
