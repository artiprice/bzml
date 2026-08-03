//! # Backblaze B2 S3-Compatible Cloud Storage Integration
//!
//! Provides async S3 API integration for asset object metadata retrieval, lineage audit record uploads,
//! key listing, and presigned access URL generation for Backblaze B2 Storage.
//!
//! ## High Assurance Guarantees:
//! - **Zero Panic**: Eliminates all runtime panics across storage operations.
//! - **Secret Masking**: Application credentials and keys remain isolated in `B2Config`.
//! - **Async I/O**: Completely non-blocking S3 SDK execution running inside Tokio runtime.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod client;
pub mod error;
pub mod local_store;
pub mod registry;

use std::sync::Arc;

use arc_swap::ArcSwap;

pub use client::B2StorageClient;
pub use error::StorageError;
pub use local_store::LocalStore;
pub use registry::{ConnectionEntry, ConnectionId, ConnectionInfo, ConnectionRegistry};

/// Shared, hot-swappable handle to the current Backblaze B2 storage client.
///
/// `None` inside means "no bucket connected yet". The same `Arc` is shared between the HTTP
/// application state and the dynamic batcher, so a UI-driven reconnect is observed by both the
/// request handlers and the background generation actor without a restart.
pub type SharedStorage = Arc<ArcSwap<Option<B2StorageClient>>>;

/// Constructs a fresh [`SharedStorage`] handle from an optional initial client.
#[must_use]
pub fn new_shared_storage(initial: Option<B2StorageClient>) -> SharedStorage {
    Arc::new(ArcSwap::from_pointee(initial))
}
