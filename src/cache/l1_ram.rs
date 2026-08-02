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
