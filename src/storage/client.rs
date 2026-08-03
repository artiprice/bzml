//! # Backblaze B2 Storage Client Implementation
//!
//! Provides S3-compatible operations over Backblaze B2 buckets using `aws_sdk_s3`.

#![forbid(unsafe_code)]

use std::sync::Arc;
use std::time::Duration;

use aws_config::BehaviorVersion;
use aws_credential_types::Credentials;
use aws_sdk_s3::Client as S3Client;
use aws_sdk_s3::config::{Builder as S3ConfigBuilder, Region};
use aws_sdk_s3::presigning::PresigningConfig;
use aws_sdk_s3::primitives::ByteStream;

use super::error::StorageError;
use crate::config::B2Config;
use crate::domain::{AssetMetadata, LineageRecord};

/// Thread-safe client for interacting with Backblaze B2 Cloud Storage.
#[derive(Clone)]
pub struct B2StorageClient {
    client: Arc<S3Client>,
    bucket_name: String,
}

impl B2StorageClient {
    /// Constructs a new `B2StorageClient` from the provided [`B2Config`].
    ///
    /// # Errors
    /// Returns [`StorageError::InvalidConfig`] if parameters are missing or invalid.
    pub fn new(config: &B2Config) -> Result<Self, StorageError> {
        if is_placeholder(&config.key_id) || is_placeholder(&config.application_key) {
            return Err(StorageError::InvalidConfig(
                "Key ID and Application Key cannot be empty or placeholder values".to_string(),
            ));
        }

        let credentials = Credentials::new(
            config.key_id.clone(),
            config.application_key.clone(),
            None,
            None,
            "b2_static_credentials",
        );

        let endpoint_url = if config.endpoint_url.starts_with("http://")
            || config.endpoint_url.starts_with("https://")
        {
            config.endpoint_url.clone()
        } else {
            format!("https://{}", config.endpoint_url)
        };

        let s3_config = S3ConfigBuilder::new()
            .behavior_version(BehaviorVersion::latest())
            .region(Region::new(config.region.clone()))
            .credentials_provider(credentials)
            .endpoint_url(endpoint_url)
            .force_path_style(true)
            .build();

        let client = S3Client::from_conf(s3_config);

        Ok(Self {
            client: Arc::new(client),
            bucket_name: config.bucket_name.clone(),
        })
    }

    /// Fetches asset object metadata from Backblaze B2 via HTTP HEAD without downloading the payload.
    ///
    /// # Errors
    /// Returns [`StorageError::ObjectNotFound`] if the object does not exist, or [`StorageError::S3ApiError`]
    /// if the network request fails.
    pub async fn head_asset(&self, key: &str) -> Result<AssetMetadata, StorageError> {
        let response = self
            .client
            .head_object()
            .bucket(&self.bucket_name)
            .key(key)
            .send()
            .await
            .map_err(|e| {
                let err_str = e.to_string();
                if err_str.contains("NotFound") || err_str.contains("404") {
                    StorageError::ObjectNotFound(key.to_string())
                } else {
                    StorageError::S3ApiError(format!(
                        "HEAD request failed for key '{key}': {err_str}"
                    ))
                }
            })?;

        let content_length = response.content_length().unwrap_or(0) as u64;
        let mime_type = response
            .content_type()
            .unwrap_or("application/octet-stream")
            .to_string();

        let etag_raw = response
            .e_tag()
            .unwrap_or("00000000000000000000000000000000");
        let clean_etag = etag_raw.trim_matches('"').trim();

        let checksum = if clean_etag.len() == 64 {
            clean_etag.to_lowercase()
        } else {
            format!("{clean_etag:0>64}")
        };

        AssetMetadata::new(None, None, None, mime_type, content_length, checksum)
            .map_err(|e| StorageError::S3ApiError(format!("Metadata construction error: {e}")))
    }

    /// Uploads an immutable generative AI lineage audit record as a sidecar `.lineage.json` object.
    ///
    /// # Errors
    /// Returns [`StorageError::UploadFailed`] if JSON serialization or object upload fails.
    pub async fn upload_lineage(&self, record: &LineageRecord) -> Result<(), StorageError> {
        let lineage_key = LineageRecord::construct_lineage_key(&record.b2_key);
        let json_payload = record.to_json_string().map_err(|e| {
            StorageError::UploadFailed(format!("Lineage JSON serialization failed: {e}"))
        })?;

        let byte_stream = ByteStream::from(json_payload.into_bytes());

        self.client
            .put_object()
            .bucket(&self.bucket_name)
            .key(&lineage_key)
            .content_type("application/json")
            .object_lock_mode(aws_sdk_s3::types::ObjectLockMode::Governance)
            .body(byte_stream)
            .send()
            .await
            .map_err(|e| {
                StorageError::UploadFailed(format!(
                    "Failed to upload lineage sidecar '{lineage_key}': {e}"
                ))
            })?;

        Ok(())
    }

    /// Fetches and parses the lineage sidecar (`<key>.lineage.json`) for an asset key, if present.
    ///
    /// Returns `Ok(None)` when no sidecar exists (e.g. an asset that wasn't AI-generated), so the
    /// caller can distinguish "no provenance" from a genuine error.
    ///
    /// # Errors
    /// Returns [`StorageError::S3ApiError`] on a network/API failure, or if the sidecar exists but
    /// cannot be parsed as a [`LineageRecord`].
    pub async fn fetch_lineage(
        &self,
        asset_b2_key: &str,
    ) -> Result<Option<LineageRecord>, StorageError> {
        let lineage_key = LineageRecord::construct_lineage_key(asset_b2_key);
        match self.download_object(&lineage_key).await {
            Ok((bytes, _)) => {
                let json = String::from_utf8_lossy(&bytes);
                let record = LineageRecord::from_json_str(&json).map_err(|e| {
                    StorageError::S3ApiError(format!(
                        "Lineage sidecar '{lineage_key}' is not valid JSON: {e}"
                    ))
                })?;
                Ok(Some(record))
            }
            Err(StorageError::ObjectNotFound(_)) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Uploads raw object bytes to the B2 bucket at the given key with the given content type.
    ///
    /// This is the actual "put the generated file in B2" step — the worker process itself
    /// never talks to B2 directly, it only hands bytes back to this client to upload.
    ///
    /// # Errors
    /// Returns [`StorageError::UploadFailed`] if the upload request fails.
    pub async fn upload_object(
        &self,
        key: &str,
        bytes: Vec<u8>,
        content_type: &str,
    ) -> Result<(), StorageError> {
        let byte_stream = ByteStream::from(bytes);

        self.client
            .put_object()
            .bucket(&self.bucket_name)
            .key(key)
            .content_type(content_type)
            .body(byte_stream)
            .send()
            .await
            .map_err(|e| StorageError::UploadFailed(format!("Failed to upload '{key}': {e}")))?;

        Ok(())
    }

    /// Downloads an object's full bytes and content type from the B2 bucket.
    ///
    /// Used by the in-UI viewer to stream any asset kind (image, video, audio, PDF, text, ...)
    /// through the server so it renders inline in the app rather than requiring the browser to
    /// follow an external presigned URL.
    ///
    /// # Errors
    /// Returns [`StorageError::ObjectNotFound`] if the key is absent, or [`StorageError::S3ApiError`]
    /// if the download or body aggregation fails.
    pub async fn download_object(&self, key: &str) -> Result<(Vec<u8>, String), StorageError> {
        let response = self
            .client
            .get_object()
            .bucket(&self.bucket_name)
            .key(key)
            .send()
            .await
            .map_err(|e| map_get_object_error(key, e))?;

        let content_type = response
            .content_type()
            .unwrap_or("application/octet-stream")
            .to_string();

        let aggregated = response.body.collect().await.map_err(|e| {
            StorageError::S3ApiError(format!("Failed to read object body for '{key}': {e}"))
        })?;

        Ok((aggregated.into_bytes().to_vec(), content_type))
    }

    /// Permanently deletes an object from the B2 bucket by key.
    ///
    /// S3-compatible `DeleteObject` is idempotent: deleting an already-absent key still
    /// succeeds, so this only errors on genuine network/API failures.
    ///
    /// # Errors
    /// Returns [`StorageError::S3ApiError`] if the delete request fails.
    pub async fn delete_object(&self, key: &str) -> Result<(), StorageError> {
        self.client
            .delete_object()
            .bucket(&self.bucket_name)
            .key(key)
            .send()
            .await
            .map_err(|e| {
                StorageError::S3ApiError(format!("DeleteObject failed for key '{key}': {e}"))
            })?;

        Ok(())
    }

    /// Lists object keys in the B2 bucket, omitting sidecar `.lineage.json` files.
    ///
    /// `ListObjectsV2` caps each page at 1000 keys; this follows the continuation token until
    /// the full bucket (or `prefix`) has been scanned, so buckets larger than one page aren't
    /// silently truncated.
    ///
    /// # Errors
    /// Returns [`StorageError::S3ApiError`] if bucket scanning fails.
    pub async fn list_keys(
        &self,
        prefix: Option<&str>,
        max_keys: Option<i32>,
    ) -> Result<Vec<String>, StorageError> {
        let mut keys = Vec::new();
        let mut continuation_token: Option<String> = None;

        loop {
            let mut builder = self.client.list_objects_v2().bucket(&self.bucket_name);

            if let Some(p) = prefix {
                builder = builder.prefix(p);
            }
            if let Some(m) = max_keys {
                builder = builder.max_keys(m);
            }
            if let Some(token) = &continuation_token {
                builder = builder.continuation_token(token);
            }

            let response = builder
                .send()
                .await
                .map_err(|e| StorageError::S3ApiError(format!("ListObjectsV2 failed: {e}")))?;

            for obj in response.contents() {
                if let Some(key) = obj.key()
                    && !key.ends_with(".lineage.json")
                {
                    keys.push(key.to_string());
                }
            }

            if response.is_truncated().unwrap_or(false) {
                continuation_token = response.next_continuation_token().map(str::to_string);
                if continuation_token.is_none() {
                    break;
                }
            } else {
                break;
            }
        }

        Ok(keys)
    }

    /// Generates a time-limited presigned GET URL for downloading an asset directly from Backblaze B2.
    ///
    /// # Errors
    /// Returns [`StorageError::PresignedUrlError`] if URI signing fails or expires configuration is invalid.
    pub async fn generate_presigned_url(
        &self,
        key: &str,
        expires_in_secs: u64,
    ) -> Result<String, StorageError> {
        let presigning_config = PresigningConfig::expires_in(Duration::from_secs(expires_in_secs))
            .map_err(|e| {
                StorageError::PresignedUrlError(format!("Presigning config error: {e}"))
            })?;

        let presigned_req = self
            .client
            .get_object()
            .bucket(&self.bucket_name)
            .key(key)
            .presigned(presigning_config)
            .await
            .map_err(|e| {
                StorageError::PresignedUrlError(format!(
                    "Failed to generate presigned URL for '{key}': {e}"
                ))
            })?;

        Ok(presigned_req.uri().to_string())
    }

    /// Returns the configured B2 bucket name.
    #[inline]
    pub fn bucket_name(&self) -> &str {
        &self.bucket_name
    }
}

impl std::fmt::Debug for B2StorageClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("B2StorageClient")
            .field("bucket_name", &self.bucket_name)
            .finish()
    }
}

/// Maps a `GetObject` SDK error to a [`StorageError`], reliably detecting "not found".
///
/// String-matching the top-level error message is fragile — the AWS SDK nests the real error kind,
/// and S3-compatible backends like Backblaze B2 vary in how they report a missing object (sometimes
/// `NoSuchKey`, sometimes a bare `404`/`NotFound`). This inspects the typed service error first
/// (`is_no_such_key`), then the raw error code, then falls back to substring checks — so a
/// genuinely-absent object is classified as [`StorageError::ObjectNotFound`] (→ 404) rather than a
/// generic API error (→ 502). Generic over the raw response type so it needs no extra dependency.
fn map_get_object_error<R: std::fmt::Debug + Send + Sync + 'static>(
    key: &str,
    err: aws_sdk_s3::error::SdkError<aws_sdk_s3::operation::get_object::GetObjectError, R>,
) -> StorageError {
    use aws_sdk_s3::error::ProvideErrorMetadata;

    // Prefer the raw error code (works even for unmodeled 404s from S3-compatible backends).
    let code = err.code().map(str::to_string);
    let service_err = err.into_service_error();
    if service_err.is_no_such_key() {
        return StorageError::ObjectNotFound(key.to_string());
    }
    if let Some(code) = code
        && (code == "NoSuchKey" || code == "NotFound" || code == "404")
    {
        return StorageError::ObjectNotFound(key.to_string());
    }

    let err_str = service_err.to_string();
    if err_str.contains("NoSuchKey") || err_str.contains("NotFound") || err_str.contains("404") {
        StorageError::ObjectNotFound(key.to_string())
    } else {
        StorageError::S3ApiError(format!("GetObject failed for key '{key}': {err_str}"))
    }
}

/// Returns true if a string is empty or contains standard placeholder values (e.g. `your_b2_key_id_here`).
fn is_placeholder(s: &str) -> bool {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return true;
    }
    let lower = trimmed.to_lowercase();
    lower.starts_with("your_")
        || lower.starts_with("your-")
        || lower.starts_with("<")
        || lower.contains("placeholder")
        || lower.contains("change_me")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_b2_client_invalid_credentials_validation() {
        let config = B2Config {
            key_id: "".to_string(),
            application_key: "".to_string(),
            bucket_name: "test-bucket".to_string(),
            endpoint_url: "s3.eu-central-003.backblazeb2.com".to_string(),
            region: "eu-central-003".to_string(),
        };

        let res = B2StorageClient::new(&config);
        assert!(matches!(res, Err(StorageError::InvalidConfig(_))));
    }

    #[test]
    fn test_b2_client_placeholder_credentials_validation() {
        let config = B2Config {
            key_id: "your_b2_key_id_here".to_string(),
            application_key: "your_b2_application_key_here".to_string(),
            bucket_name: "test-bucket".to_string(),
            endpoint_url: "s3.eu-central-003.backblazeb2.com".to_string(),
            region: "eu-central-003".to_string(),
        };

        let res = B2StorageClient::new(&config);
        assert!(matches!(res, Err(StorageError::InvalidConfig(_))));
    }
}
