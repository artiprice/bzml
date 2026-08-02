//! # Multi-Tier Caching Subsystem (L1 RAM / L2 Disk)
//!
//! Provides a high-performance, tiered caching architecture for sub-millisecond
//! asset metadata retrieval in BZML.
//!
//! ## High Assurance Safety Guarantees:
//! - **Zero Panic**: Eliminates all runtime panics across cache operations.
//! - **Sub-Millisecond Read Latency**: L1 RAM cache operations execute in < 800µs.
//! - **L2 Persistence & Fast Warmup**: LSM-tree based disk persistence (`fjall`)
//!   supporting non-blocking asynchronous cache warming during application boot.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod error;
pub mod l1_ram;
pub mod l2_disk;
pub mod manager;

pub use error::CacheError;
pub use l1_ram::L1RamCache;
pub use l2_disk::L2DiskCache;
pub use manager::CacheManager;
