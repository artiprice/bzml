//! # Cache Error Module
//!
//! Strongly typed error definitions for L1 RAM and L2 Disk cache operations.

#![forbid(unsafe_code)]

use std::fmt;

/// Errors occurring during L1/L2 cache access, persistence, or warmup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CacheError {
    /// Failure during L1 RAM cache lookup or insertion.
    L1CacheError(String),
    /// Failure during L2 Disk database I/O or storage operation.
    L2StorageError(String),
    /// Domain serialization or deserialization failure within cache storage.
    SerializationFailed(String),
    /// Cache warmup background operation failed.
    WarmupFailed(String),
    /// Configured disk cache directory is invalid or inaccessible.
    InvalidPath(String),
}

impl fmt::Display for CacheError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::L1CacheError(msg) => write!(f, "Cache Error (L1 RAM): {msg}"),
            Self::L2StorageError(msg) => write!(f, "Cache Error (L2 Disk): {msg}"),
            Self::SerializationFailed(msg) => write!(f, "Cache Error (Serialization): {msg}"),
            Self::WarmupFailed(msg) => write!(f, "Cache Error (Warmup): {msg}"),
            Self::InvalidPath(msg) => write!(f, "Cache Error (Invalid Path): {msg}"),
        }
    }
}

impl std::error::Error for CacheError {}
