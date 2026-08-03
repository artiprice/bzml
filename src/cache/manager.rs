//! # Tiered Cache Manager Module
//!
//! Unified `CacheManager` coordinating L1 RAM and L2 Disk caches with automatic promotion
//! and non-blocking startup warming.

#![forbid(unsafe_code)]

use std::path::Path;

use super::error::CacheError;
use super::l1_ram::L1RamCache;
use super::l2_disk::L2DiskCache;
use crate::domain::{Asset, AssetId};

/// Tiered cache coordinator unifying L1 RAM and L2 Disk storage tiers.
#[derive(Clone, Debug)]
pub struct CacheManager {
    l1: L1RamCache,
    l2: L2DiskCache,
}

impl CacheManager {
    /// Creates a new `CacheManager` with initialized L1 RAM and L2 Disk tiers.
    ///
    /// # Errors
    /// Returns [`CacheError`] if L1 or L2 initialization fails.
    pub fn new(l1_capacity: usize, l2_path: impl AsRef<Path>) -> Result<Self, CacheError> {
        let l1 = L1RamCache::new(l1_capacity)?;
        let l2 = L2DiskCache::open(l2_path)?;

        Ok(Self { l1, l2 })
    }

    /// Performs sub-millisecond asset retrieval by key.
    ///
    /// Hierarchical Lookup:
    /// 1. Query L1 RAM Cache (Hit: returns asset in < 800µs).
    /// 2. Query L2 Disk Cache (Hit: promotes asset to L1 RAM and returns).
    /// 3. Returns `None` on cache miss across all tiers.
    ///
    /// # Errors
    /// Returns [`CacheError`] if L2 retrieval or deserialization fails.
    pub fn get(&self, key: &str) -> Result<Option<Asset>, CacheError> {
        // Fast path: L1 RAM cache hit
        if let Some(asset) = self.l1.get(key) {
            return Ok(Some(asset));
        }

        // Slow path: L2 Disk fallback
        if let Some(asset) = self.l2.get(key)? {
            // Promote hit entry to L1 RAM
            self.l1.insert(key, asset.clone());
            return Ok(Some(asset));
        }

        Ok(None)
    }

    /// Performs asset retrieval by strongly typed `AssetId`.
    ///
    /// # Errors
    /// Returns [`CacheError`] if L2 disk lookup fails.
    #[inline]
    pub fn get_by_id(&self, id: &AssetId) -> Result<Option<Asset>, CacheError> {
        self.get(id.as_str())
    }

    /// Inserts or updates an asset in both L1 RAM and L2 Disk tiers.
    ///
    /// # Errors
    /// Returns [`CacheError`] if writing to L2 persistent storage fails.
    pub fn insert(&self, key: impl Into<String>, asset: Asset) -> Result<(), CacheError> {
        let key_str = key.into();
        self.l2.insert(&key_str, &asset)?;
        self.l1.insert(key_str, asset);
        Ok(())
    }

    /// Removes an asset from both L1 RAM and L2 Disk tiers.
    ///
    /// # Errors
    /// Returns [`CacheError`] if deletion from L2 storage fails.
    pub fn remove(&self, key: &str) -> Result<(), CacheError> {
        self.l1.remove(key);
        self.l2.remove(key)?;
        Ok(())
    }

    /// Executes cache warming by populating L1 RAM directly from persisted L2 Disk entries.
    ///
    /// Returns the total count of warmed asset records loaded into L1 memory.
    ///
    /// # Errors
    /// Returns [`CacheError`] if L2 database scanning fails.
    pub fn warmup(&self) -> Result<usize, CacheError> {
        let items = self.l2.load_all()?;
        let count = items.len();

        for (key, asset) in items {
            self.l1.insert(key, asset);
        }

        Ok(count)
    }

    /// Accessor for the underlying L1 RAM cache tier.
    #[inline]
    pub fn l1(&self) -> &L1RamCache {
        &self.l1
    }

    /// Accessor for the underlying L2 Disk cache tier.
    #[inline]
    pub fn l2(&self) -> &L2DiskCache {
        &self.l2
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Asset, AssetId, AssetKind, AssetMetadata};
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
    fn test_cache_manager_lookup_and_promotion() {
        let dir = tempdir().unwrap();
        let manager = CacheManager::new(10, dir.path()).unwrap();
        let asset = create_test_asset("asset_01");

        // Insert into cache
        manager.insert("raw/asset_01.png", asset.clone()).unwrap();

        // Verify L1 hit
        let l1_hit = manager.l1().get("raw/asset_01.png");
        assert!(l1_hit.is_some());
        assert_eq!(l1_hit.unwrap().id.as_str(), "asset_01");

        // Evict from L1 to test L2 promotion
        manager.l1().remove("raw/asset_01.png");
        assert!(manager.l1().get("raw/asset_01.png").is_none());

        // Fetch via manager should load from L2 and promote back to L1
        let promoted = manager.get("raw/asset_01.png").unwrap();
        assert!(promoted.is_some());
        assert_eq!(promoted.unwrap().id.as_str(), "asset_01");

        // Now L1 must contain the asset again
        assert!(manager.l1().get("raw/asset_01.png").is_some());
    }

    #[test]
    fn test_cache_manager_warmup() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("fjall_db");

        // Write entries via initial manager
        {
            let manager1 = CacheManager::new(10, &db_path).unwrap();
            manager1
                .insert("asset_1", create_test_asset("asset_1"))
                .unwrap();
            manager1
                .insert("asset_2", create_test_asset("asset_2"))
                .unwrap();
        }

        // Reopen database with fresh manager and execute warmup
        let manager2 = CacheManager::new(10, &db_path).unwrap();
        assert!(manager2.l1().get("asset_1").is_none());

        let warmed_count = manager2.warmup().unwrap();
        assert_eq!(warmed_count, 2);

        // Verify L1 is now populated after warmup
        assert!(manager2.l1().get("asset_1").is_some());
        assert!(manager2.l1().get("asset_2").is_some());
    }

    #[test]
    fn test_cache_manager_missing_key_and_remove() {
        let dir = tempdir().unwrap();
        let manager = CacheManager::new(10, dir.path()).unwrap();

        assert!(manager.get("nonexistent_key").unwrap().is_none());

        let asset = create_test_asset("asset_rem");
        manager.insert("rem_key", asset).unwrap();

        assert!(manager.get("rem_key").unwrap().is_some());

        manager.remove("rem_key").unwrap();
        assert!(manager.get("rem_key").unwrap().is_none());
        assert!(manager.l1().get("rem_key").is_none());
    }
}
