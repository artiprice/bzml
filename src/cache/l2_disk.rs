//! # L2 Persistent Disk Cache Module
//!
//! NVMe disk-backed secondary cache powered by `fjall` LSM-tree storage engine.
//! Handles persistent asset storage as well as AI model and API registry metadata.

#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};

use fjall::{Database, Keyspace, KeyspaceCreateOptions, PersistMode};

use super::error::CacheError;
use crate::domain::Asset;
use crate::domain::model_registry::{ModelEntry, ModelStatus, ModelTargetKind};
use crate::domain::model_registry_default::default_model_presets;

/// Persistent L2 storage backed by `fjall` LSM-tree KV database.
#[derive(Clone)]
pub struct L2DiskCache {
    database: Database,
    keyspace: Keyspace,
    path: PathBuf,
}

impl L2DiskCache {
    /// Opens or creates an `L2DiskCache` database at the specified directory path.
    ///
    /// # Errors
    /// Returns [`CacheError::L2StorageError`] if database creation or keyspace initialization fails.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, CacheError> {
        let db_path = path.as_ref().to_path_buf();

        if let Some(parent) = db_path.parent()
            && !parent.exists()
        {
            std::fs::create_dir_all(parent).map_err(|e| {
                CacheError::InvalidPath(format!(
                    "Failed to create cache directory structure '{}': {e}",
                    parent.display()
                ))
            })?;
        }

        let database = Database::builder(&db_path).open().map_err(|e| {
            CacheError::L2StorageError(format!(
                "Failed to open fjall LSM database at '{}': {e}",
                db_path.display()
            ))
        })?;

        let keyspace = database
            .keyspace("assets", KeyspaceCreateOptions::default)
            .map_err(|e| {
                CacheError::L2StorageError(format!(
                    "Failed to open 'assets' keyspace in fjall database: {e}"
                ))
            })?;

        Ok(Self {
            database,
            keyspace,
            path: db_path,
        })
    }

    /// Fetches an asset from the L2 disk database by key.
    ///
    /// # Errors
    /// Returns [`CacheError`] if database reading or JSON deserialization fails.
    pub fn get(&self, key: &str) -> Result<Option<Asset>, CacheError> {
        let raw_bytes = self.keyspace.get(key.as_bytes()).map_err(|e| {
            CacheError::L2StorageError(format!("L2 read error for key '{key}': {e}"))
        })?;

        match raw_bytes {
            Some(slice) => {
                let asset = serde_json::from_slice::<Asset>(&slice).map_err(|e| {
                    CacheError::SerializationFailed(format!(
                        "Deserialization failed for key '{key}': {e}"
                    ))
                })?;
                Ok(Some(asset))
            }
            None => Ok(None),
        }
    }

    /// Inserts or updates an asset in the L2 disk database.
    ///
    /// # Errors
    /// Returns [`CacheError`] if JSON serialization or disk writing fails.
    pub fn insert(&self, key: &str, asset: &Asset) -> Result<(), CacheError> {
        let bytes = serde_json::to_vec(asset).map_err(|e| {
            CacheError::SerializationFailed(format!("Serialization failed for key '{key}': {e}"))
        })?;

        self.keyspace.insert(key.as_bytes(), bytes).map_err(|e| {
            CacheError::L2StorageError(format!("L2 write error for key '{key}': {e}"))
        })?;

        Ok(())
    }

    /// Removes an asset entry from the L2 disk database.
    ///
    /// # Errors
    /// Returns [`CacheError::L2StorageError`] if keyspace deletion fails.
    pub fn remove(&self, key: &str) -> Result<(), CacheError> {
        self.keyspace.remove(key.as_bytes()).map_err(|e| {
            CacheError::L2StorageError(format!("L2 deletion error for key '{key}': {e}"))
        })?;

        Ok(())
    }

    /// Scans and retrieves all persisted asset key-value pairs for L1 cache warmup.
    ///
    /// # Errors
    /// Returns [`CacheError`] if iteration or entry deserialization fails.
    pub fn load_all(&self) -> Result<Vec<(String, Asset)>, CacheError> {
        let mut entries = Vec::new();

        for guard in self.keyspace.iter() {
            let (key_bytes, value_bytes) = guard.into_inner().map_err(|e| {
                CacheError::L2StorageError(format!("L2 iterator error during scan: {e}"))
            })?;

            let key_str = std::str::from_utf8(&key_bytes).map_err(|e| {
                CacheError::SerializationFailed(format!("Key UTF-8 decoding failure: {e}"))
            })?;

            let asset = serde_json::from_slice::<Asset>(&value_bytes).map_err(|e| {
                CacheError::SerializationFailed(format!(
                    "Asset deserialization failure for key '{key_str}': {e}"
                ))
            })?;

            entries.push((key_str.to_string(), asset));
        }

        Ok(entries)
    }

    /// Flushes all pending write transactions to disk.
    ///
    /// # Errors
    /// Returns [`CacheError::L2StorageError`] if disk syncing fails.
    pub fn sync(&self) -> Result<(), CacheError> {
        self.database.persist(PersistMode::SyncAll).map_err(|e| {
            CacheError::L2StorageError(format!("Failed to flush database journals to disk: {e}"))
        })?;
        Ok(())
    }

    /// Returns the filesystem directory path of the L2 cache.
    #[inline]
    pub fn path(&self) -> &Path {
        &self.path
    }

    // =========================================================================
    // Model & API Registry Extensions
    // =========================================================================

    /// Opens or creates the `models` keyspace inside the existing Fjall database.
    ///
    /// # Errors
    /// Returns [`CacheError::L2StorageError`] if keyspace initialization fails.
    pub fn models_keyspace(&self) -> Result<Keyspace, CacheError> {
        self.database
            .keyspace("models", KeyspaceCreateOptions::default)
            .map_err(|e| {
                CacheError::L2StorageError(format!("Failed to open 'models' keyspace: {e}"))
            })
    }

    /// Auto-seeds domain model catalog into Fjall DB on first boot.
    ///
    /// # Errors
    /// Returns [`CacheError`] if database check or write operations fail.
    pub fn seed_default_models_if_empty(&self) -> Result<usize, CacheError> {
        let existing = self.list_models()?;
        if !existing.is_empty() {
            return Ok(0); // DB already initialized
        }

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);

        let presets = default_model_presets(now);
        let count = presets.len();

        for entry in presets {
            self.save_model(&entry)?;
        }

        Ok(count)
    }

    /// Saves or updates a model registration entry. Enforces unique name constraints.
    ///
    /// # Errors
    /// Returns [`CacheError`] if serializing, checking unique name constraints, or writing fails.
    pub fn save_model(&self, entry: &ModelEntry) -> Result<(), CacheError> {
        let ks = self.models_keyspace()?;

        // Verify unique name constraint across all existing model records
        let existing = self.list_models()?;
        for item in existing {
            if item.id != entry.id && item.name.eq_ignore_ascii_case(&entry.name) {
                return Err(CacheError::L2StorageError(format!(
                    "Model name '{}' is already taken by another model/API",
                    entry.name
                )));
            }
        }

        let bytes = serde_json::to_vec(entry).map_err(|e| {
            CacheError::SerializationFailed(format!("Failed to serialize model entry: {e}"))
        })?;

        ks.insert(entry.id.as_bytes(), bytes).map_err(|e| {
            CacheError::L2StorageError(format!("Failed to write model record: {e}"))
        })?;

        Ok(())
    }

    /// Retrieves a single model registration entry by ID.
    ///
    /// # Errors
    /// Returns [`CacheError`] if database reading or deserialization fails.
    pub fn get_model(&self, id: &str) -> Result<Option<ModelEntry>, CacheError> {
        let ks = self.models_keyspace()?;
        let raw = ks.get(id.as_bytes()).map_err(|e| {
            CacheError::L2StorageError(format!("Read failure for model '{id}': {e}"))
        })?;

        match raw {
            Some(bytes) => {
                let entry: ModelEntry = serde_json::from_slice(&bytes).map_err(|e| {
                    CacheError::SerializationFailed(format!("Deserialization error: {e}"))
                })?;
                Ok(Some(entry))
            }
            None => Ok(None),
        }
    }

    /// Scans and lists all registered model and API entries.
    ///
    /// # Errors
    /// Returns [`CacheError::L2StorageError`] if iteration fails.
    pub fn list_models(&self) -> Result<Vec<ModelEntry>, CacheError> {
        let ks = self.models_keyspace()?;
        let mut results = Vec::new();

        for guard in ks.iter() {
            let (_, value_bytes) = guard.into_inner().map_err(|e| {
                CacheError::L2StorageError(format!("Iterator error during model scan: {e}"))
            })?;

            if let Ok(entry) = serde_json::from_slice::<ModelEntry>(&value_bytes) {
                results.push(entry);
            }
        }

        Ok(results)
    }

    /// Deletes a model registration entry from the Fjall database.
    ///
    /// # Errors
    /// Returns [`CacheError::L2StorageError`] if deletion fails.
    pub fn delete_model(&self, id: &str) -> Result<(), CacheError> {
        let ks = self.models_keyspace()?;
        ks.remove(id.as_bytes()).map_err(|e| {
            CacheError::L2StorageError(format!("Failed to delete model '{id}': {e}"))
        })?;
        Ok(())
    }

    /// **Path State Checker**: Scans disk paths for all local Hugging Face models and updates their `status`.
    ///
    /// If model files were manually removed from disk or lost during host migration,
    /// this automatically updates the Fjall DB state to `MissingOrUnreachable`.
    ///
    /// # Errors
    /// Returns [`CacheError`] if updating model entries in the database fails.
    pub fn verify_and_sync_model_paths(&self) -> Result<usize, CacheError> {
        let models = self.list_models()?;
        let mut updated_count = 0;

        for mut entry in models {
            let mut changed = false;

            if let ModelTargetKind::LocalHuggingFace { ref local_path, .. } = entry.kind {
                match local_path {
                    Some(path) if path.exists() => {
                        if matches!(
                            entry.status,
                            ModelStatus::MissingOrUnreachable(_) | ModelStatus::NotDownloaded
                        ) {
                            entry.status = ModelStatus::Ready;
                            changed = true;
                        }
                    }
                    Some(path) => {
                        let msg = format!("Path '{}' does not exist on disk", path.display());
                        if entry.status != ModelStatus::MissingOrUnreachable(msg.clone()) {
                            entry.status = ModelStatus::MissingOrUnreachable(msg);
                            changed = true;
                        }
                    }
                    None => {
                        if entry.status == ModelStatus::Ready {
                            entry.status = ModelStatus::NotDownloaded;
                            changed = true;
                        }
                    }
                }
            }

            if changed {
                self.save_model(&entry)?;
                updated_count += 1;
            }
        }

        Ok(updated_count)
    }
}

impl std::fmt::Debug for L2DiskCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("L2DiskCache")
            .field("path", &self.path)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{AssetId, AssetKind, AssetMetadata, ModelClass};
    use tempfile::tempdir;

    const TEST_SHA256: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

    fn create_test_asset(id: &str) -> Asset {
        Asset {
            id: AssetId::new(id).unwrap(),
            b2_bucket: "test-bucket".to_string(),
            b2_key: format!("raw/{id}.png"),
            filename: format!("{id}.png"),
            kind: AssetKind::Image,
            metadata: AssetMetadata::new(
                Some(1920),
                Some(1080),
                None,
                "image/png",
                4096,
                TEST_SHA256,
            )
            .unwrap(),
            created_at_unix_timestamp: 1700000000,
        }
    }

    #[test]
    fn test_l2_disk_cache_basic_kv_operations() {
        let dir = tempdir().unwrap();
        let cache = L2DiskCache::open(dir.path().join("fjall_l2")).unwrap();
        assert_eq!(cache.path(), dir.path().join("fjall_l2"));

        let asset1 = create_test_asset("ast_1");
        cache.insert("key_1", &asset1).unwrap();

        let retrieved = cache.get("key_1").unwrap();
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().id.as_str(), "ast_1");

        let all = cache.load_all().unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].0, "key_1");

        cache.sync().unwrap();

        cache.remove("key_1").unwrap();
        assert!(cache.get("key_1").unwrap().is_none());
    }

    #[test]
    fn test_l2_disk_cache_model_crud_and_unique_constraint() {
        let dir = tempdir().unwrap();
        let cache = L2DiskCache::open(dir.path().join("fjall_models")).unwrap();

        let entry1 = ModelEntry {
            id: "mdl_01".to_string(),
            name: "Unique Model Alpha".to_string(),
            class: ModelClass::TextToImage,
            kind: ModelTargetKind::LocalHuggingFace {
                repo_id: "acme/alpha".to_string(),
                local_path: None,
            },
            status: ModelStatus::NotDownloaded,
            registered_at_unix: 1700000000,
        };

        cache.save_model(&entry1).unwrap();

        let fetched = cache.get_model("mdl_01").unwrap();
        assert!(fetched.is_some());
        assert_eq!(fetched.unwrap().name, "Unique Model Alpha");

        // Attempting to register another model with the same name (case-insensitive) must fail
        let duplicate_entry = ModelEntry {
            id: "mdl_02".to_string(),
            name: "unique model alpha".to_string(),
            class: ModelClass::TextToImage,
            kind: ModelTargetKind::ExternalApi {
                endpoint_url: "https://api.example.com".to_string(),
                api_key: None,
            },
            status: ModelStatus::Ready,
            registered_at_unix: 1700000000,
        };

        let err = cache.save_model(&duplicate_entry);
        assert!(matches!(err, Err(CacheError::L2StorageError(_))));

        let models = cache.list_models().unwrap();
        assert_eq!(models.len(), 1);

        cache.delete_model("mdl_01").unwrap();
        assert!(cache.get_model("mdl_01").unwrap().is_none());
    }

    #[test]
    fn test_seed_defaults_and_sync_paths() {
        let dir = tempdir().unwrap();
        let cache = L2DiskCache::open(dir.path().join("fjall_seed")).unwrap();

        let seeded = cache.seed_default_models_if_empty().unwrap();
        assert!(seeded > 0);

        // Seeding a second time should return 0
        let reseed = cache.seed_default_models_if_empty().unwrap();
        assert_eq!(reseed, 0);

        let count = cache.verify_and_sync_model_paths().unwrap();
        assert_eq!(count, 0); // No state changes for non-existent local paths
    }
}
