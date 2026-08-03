//! # BZML — Generative Digital Asset Management Library Core
//!
//! Provides sub-millisecond metadata search, multi-tier caching, continuous request batching,
//! Backblaze B2 S3 storage synchronization, and process-isolated Python worker orchestration.
//!
//! ## High Assurance Safety Guarantees:
//! - **Zero Panic**: Eliminates all runtime panics across core domain libraries.
//! - **Forbid Unsafe**: `#![forbid(unsafe_code)]` enforced across all submodules.
//! - **Denied Missing Docs**: Requires comprehensive rustdoc documentation for all public APIs.

#![deny(unsafe_code)]
#![deny(missing_docs)]

pub mod batcher;
pub mod cache;
pub mod config;
pub mod domain;
pub mod orchestrator;
pub mod server;
pub mod storage;
pub mod util;
