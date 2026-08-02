//! # Orchestrator Subsystem Error Definitions
//!
//! Strongly typed error definitions for process execution, timeouts, and worker payload parsing.

#![forbid(unsafe_code)]

use std::fmt;

/// Errors occurring during external Python AI worker orchestration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OrchestratorError {
    /// Python binary or worker script path does not exist or is invalid.
    InvalidPath(String),
    /// Worker process execution timed out.
    TimeoutExceeded(u64),
    /// Subprocess failed with a non-zero exit code or stderr message.
    ExecutionFailed(String),
    /// Output payload from stdout could not be deserialized into `WorkerResult`.
    InvalidOutput(String),
    /// I/O error spawning or communicating with the child process.
    IoError(String),
}

impl fmt::Display for OrchestratorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPath(msg) => write!(f, "Orchestrator Error: Invalid path: {msg}"),
            Self::TimeoutExceeded(secs) => write!(
                f,
                "Orchestrator Error: Worker execution timed out after {secs} seconds"
            ),
            Self::ExecutionFailed(msg) => {
                write!(f, "Orchestrator Error: Worker process failed: {msg}")
            }
            Self::InvalidOutput(msg) => {
                write!(f, "Orchestrator Error: Invalid worker stdout JSON: {msg}")
            }
            Self::IoError(msg) => write!(f, "Orchestrator Error: Subprocess I/O failure: {msg}"),
        }
    }
}

impl std::error::Error for OrchestratorError {}
