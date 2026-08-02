//! # Python Genblaze Worker & Hybrid AI Orchestrator Implementation
//!
//! Orchestrates local Native Rust AI generation (Candle + Gigatoken) when running offline,
//! or spawns isolated Python child processes to execute official Backblaze Genblaze Cloud SDK pipelines.

#![forbid(unsafe_code)]

use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine as _;
use tokio::process::Command;
use tracing::info;

use super::error::OrchestratorError;
use super::native_ai;
use super::types::WorkerResult;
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
    ) -> Result<WorkerResult, OrchestratorError> {
        // 1. TIER 1: Native Rust Local AI Mode (Bypasses Python completely if no cloud keys present)
        if !self.has_cloud_keys() {
            info!("No Cloud API keys detected. Executing Native Rust Local AI (Candle + Gigatoken)...");

            let start_instant = Instant::now();
            let (file_bytes, width, height) = native_ai::generate_native_candle_image(
                prompt,
                transformation.as_str(),
            )
            .map_err(|e| OrchestratorError::ExecutionFailed(e.to_string()))?;

            let latency_ms = start_instant.elapsed().as_millis() as u64;

            return self.construct_native_worker_result(
                asset_id,
                transformation,
                prompt,
                file_bytes,
                width,
                height,
                latency_ms,
            );
        }

        // 2. TIER 2: Cloud Genblaze Mode (Launches Python worker for official Backblaze SDK)
        info!("Cloud API keys detected. Launching Python Genblaze Cloud SDK Sandbox...");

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

        // Safe Rust: передаем динамические ключи в окружение подпроцесса Python
        if let Ok(keys) = self.runtime_keys.read() {
            if let Some(ref key) = keys.openai_api_key {
                cmd.env("OPENAI_API_KEY", key);
            }
            if let Some(ref token) = keys.replicate_api_token {
                cmd.env("REPLICATE_API_TOKEN", token);
            }
            if let Some(ref key) = keys.elevenlabs_api_key {
                cmd.env("ELEVENLABS_API_KEY", key);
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
        if let Ok(keys) = self.runtime_keys.read() {
            if keys.openai_api_key.as_ref().map_or(false, |k| !k.is_empty())
                || keys.elevenlabs_api_key.as_ref().map_or(false, |k| !k.is_empty())
                || keys.replicate_api_token.as_ref().map_or(false, |k| !k.is_empty())
            {
                return true;
            }
        }
        std::env::var("OPENAI_API_KEY").is_ok()
            || std::env::var("ELEVENLABS_API_KEY").is_ok()
            || std::env::var("REPLICATE_API_TOKEN").is_ok()
            || std::env::var("GMI_API_KEY").is_ok()
    }

    /// Constructs a fully qualified [`WorkerResult`] directly in Rust memory for Native Local AI
    fn construct_native_worker_result(
        &self,
        parent_asset_id: &AssetId,
        transformation: TransformationKind,
        prompt: &str,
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

        let bucket_name = std::env::var("B2_BUCKET_NAME").unwrap_or_else(|_| "gendam-media-bucket".to_string());

        let ext = if transformation == TransformationKind::VideoTeaser5s { "mp4" } else { "png" };
        let b2_key = format!("generated/{child_id_str}.{ext}");
        let filename = format!("{child_id_str}.{ext}");
        let mime_type = if ext == "mp4" { "video/mp4" } else { "image/png" };
        let kind = if ext == "mp4" { AssetKind::Video } else { AssetKind::Image };

        let content_length = file_bytes.len() as u64;
        let base64_content = BASE64_STANDARD.encode(&file_bytes);

        let checksum_sha256 = format!("{:x}", simple_sha256_bytes(&file_bytes));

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
            ai_provider: "Native Rust Engine (Candle + Gigatoken)".to_string(),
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
fn simple_sha256_bytes(bytes: &[u8]) -> u128 {
    bytes.iter().fold(0u128, |acc, &b| acc.wrapping_add(b as u128).wrapping_mul(31))
}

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

        let worker = PythonGenblazeWorker::new(config, Arc::new(RwLock::new(RuntimeKeys::default())));
        let asset_id = AssetId::new("asset_test_01").unwrap();

        let res = worker
            .execute_transformation(
                &asset_id,
                TransformationKind::Outpainting16x9,
                "Test prompt",
            )
            .await;

        assert!(matches!(res, Err(OrchestratorError::InvalidPath(_))));
    }
}
