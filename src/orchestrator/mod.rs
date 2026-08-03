//! # Python Genblaze Worker Orchestrator Subsystem
//!
//! Provides process-isolated, async orchestration for external Python AI workers using `genblaze` SDK.
//! Guarantees non-blocking execution inside Tokio runtimes, enforcing timeout budgets and process isolation.
//!
//! ## High Assurance Safety Guarantees:
//! - **Process Isolation**: Prevents CPython GIL or memory leaks from affecting the Rust web core.
//! - **Strict Timeout Enforcement**: `tokio::time::timeout` ensures no dangling zombie processes.
//! - **Zero Panic**: Full error propagation via [`OrchestratorError`].

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod downloader;
pub mod error;
pub mod native_ai;
pub mod types;
pub mod worker;

pub use downloader::ModelDownloader;
pub use error::OrchestratorError;
pub use types::{ModelSelection, ModelTarget, WorkerResult};
pub use worker::PythonGenblazeWorker;
