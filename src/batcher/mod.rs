//! # Dynamic Inference Request Aggregator (Dynamic Batcher)
//!
//! Provides continuous request aggregation for AI model inference tasks.
//! Collects incoming asset transformation requests into sliding time windows (e.g. 50ms)
//! or batch capacity limits (e.g. 16 tasks) to maximize GPU Tensor Core utilization.
//!
//! ## High Assurance Safety Guarantees:
//! - **Zero Panic**: Strict error handling using [`BatcherError`]. No unwraps or panics.
//! - **Backpressure Protection**: Bounded MPSC queues prevent memory exhaustion during traffic spikes.
//! - **Non-Blocking Actor**: Runs in dedicated Tokio async tasks without blocking Axum HTTP threads.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod actor;
#[allow(clippy::module_inception)]
pub mod batcher;
pub mod error;
pub mod task;

pub use actor::run_actor_loop;
pub use batcher::DynamicBatcher;
pub use error::BatcherError;
pub use task::{InferenceTask, TaskResponse};
