//! # Dynamic Batcher Error Definitions
//!
//! Strongly typed error types for request aggregation, queue backpressure, and task execution.

#![forbid(unsafe_code)]

use std::fmt;

/// Errors occurring within the dynamic request aggregator pipeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BatcherError {
    /// Bounded MPSC channel queue is full (Backpressure rejection).
    QueueFull,
    /// Bounded MPSC channel or oneshot receiver has been closed prematurely.
    ChannelClosed,
    /// Batch execution timed out waiting for the AI worker process.
    ExecutionTimeout(u64),
    /// Subprocess AI worker or SDK execution failure.
    WorkerError(String),
    /// Serialization error during batch payload formatting.
    SerializationError(String),
}

impl fmt::Display for BatcherError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::QueueFull => write!(
                f,
                "Batcher Error: Input task queue is full (Backpressure limit reached)"
            ),
            Self::ChannelClosed => write!(
                f,
                "Batcher Error: Underlying async communication channel was closed"
            ),
            Self::ExecutionTimeout(secs) => write!(
                f,
                "Batcher Error: Worker execution timed out after {secs} seconds"
            ),
            Self::WorkerError(msg) => write!(f, "Batcher Error: AI worker failed: {msg}"),
            Self::SerializationError(msg) => {
                write!(f, "Batcher Error: Payload serialization failed: {msg}")
            }
        }
    }
}

impl std::error::Error for BatcherError {}
