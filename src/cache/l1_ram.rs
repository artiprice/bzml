//! # L1 In-Memory RAM Cache Module
//!
//! Sub-millisecond concurrent L1 memory cache powered by `quick_cache::sync::Cache`
//! featuring S3-FIFO / Clock-PRO eviction policy.

#![forbid(unsafe_code)]

use std::sync::Arc;

use quick_cache::sync::Cache;

use super::error::CacheError;
use crate::domain::{Asset, AssetId};

/// Thread-safe in-memory L1 cache providing sub-millisecond reads for `Asset` objects.
#[derive(Clone)]
pub struct L1RamCache {
    inner: Arc<Cache<String, Asset>>,
    capacity: usize,
}

impl L1RamCache {
    /// Creates a new `L1RamCache` with specified item capacity.
    ///
    /// # Errors
    /// Returns [`CacheError::L1CacheError`] if capacity is zero.
    pub fn new(capacity: usize) -> Result<Self, CacheError> {
        if capacity == 0 {
            return Err(CacheError::L1CacheError(
                "L1 cache capacity must be strictly greater than zero".to_string(),
            ));
        }

        let cache = Cache::new(capacity);
        Ok(Self {
            inner: Arc::new(cache),
            capacity,
        })
    }

    /// Retrieves an asset from L1 cache by its string key or Asset ID.
    #[inline]
    pub fn get(&self, key: &str) -> Option<Asset> {
        self.inner.get(key)
    }

    /// Retrieves an asset from L1 cache by its `AssetId`.
    #[inline]
    pub fn get_by_id(&self, id: &AssetId) -> Option<Asset> {
        self.inner.get(id.as_str())
    }

    /// Inserts or updates an asset in the L1 RAM cache.
    #[inline]
    pub fn insert(&self, key: impl Into<String>, asset: Asset) {
        self.inner.insert(key.into(), asset);
    }

    /// Removes an asset from the L1 cache.
    #[inline]
    pub fn remove(&self, key: &str) {
        self.inner.remove(key);
    }

    /// Returns the maximum configured item capacity of the L1 cache.
    #[inline]
    pub fn capacity(&self) -> usize {
        self.capacity
    }
}

impl std::fmt::Debug for L1RamCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("L1RamCache")
            .field("capacity", &self.capacity)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{AssetKind, AssetMetadata};

    const TEST_SHA256: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

    fn create_sample_asset(id: &str) -> Asset {
        Asset {
            id: AssetId::new(id).unwrap(),
            b2_bucket: "test-bucket".to_string(),
            b2_key: format!("raw/{id}.png"),
            filename: format!("{id}.png"),
            kind: AssetKind::Image,
            metadata: AssetMetadata::new(
                Some(1024),
                Some(768),
                None,
                "image/png",
                2048,
                TEST_SHA256,
            )
            .unwrap(),
            created_at_unix_timestamp: 1700000000,
        }
    }

    #[test]
    fn test_zero_capacity_returns_error() {
        let res = L1RamCache::new(0);
        assert!(matches!(res, Err(CacheError::L1CacheError(_))));
    }

    #[test]
    fn test_insert_get_and_remove() {
        let cache = L1RamCache::new(5).unwrap();
        assert_eq!(cache.capacity(), 5);

        let asset = create_sample_asset("asset_l1");
        cache.insert(asset.id.as_str(), asset.clone());

        let retrieved = cache.get("asset_l1");
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().id.as_str(), "asset_l1");

        let by_id = cache.get_by_id(&asset.id);
        assert!(by_id.is_some());

        cache.remove("asset_l1");
        assert!(cache.get("asset_l1").is_none());
    }

    #[test]
    fn test_debug_formatting() {
        let cache = L1RamCache::new(42).unwrap();
        let debug_str = format!("{cache:?}");
        assert!(debug_str.contains("L1RamCache"));
        assert!(debug_str.contains("42"));
    }
}
