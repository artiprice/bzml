//! # Storage Subsystem Error Definitions
//!
//! Strongly typed error definitions for Backblaze B2 S3 API operations.

#![forbid(unsafe_code)]

use std::fmt;

/// Errors occurring during Backblaze B2 S3 API interactions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StorageError {
    /// Object with specified key was not found in the B2 bucket.
    ObjectNotFound(String),
    /// Underlying S3 API request failure (network, authentication, or protocol error).
    S3ApiError(String),
    /// Failure during binary stream or lineage sidecar upload.
    UploadFailed(String),
    /// Failure generating presigned URL for private asset access.
    PresignedUrlError(String),
    /// Invalid configuration parameters provided to the client.
    InvalidConfig(String),
}

impl fmt::Display for StorageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ObjectNotFound(key) => {
                write!(f, "Storage Error: Object '{key}' not found in B2 bucket")
            }
            Self::S3ApiError(msg) => write!(f, "Storage Error: S3 API operation failed: {msg}"),
            Self::UploadFailed(msg) => write!(f, "Storage Error: Upload operation failed: {msg}"),
            Self::PresignedUrlError(msg) => {
                write!(f, "Storage Error: Presigned URL generation failed: {msg}")
            }
            Self::InvalidConfig(msg) => write!(f, "Storage Error: Invalid B2 configuration: {msg}"),
        }
    }
}

impl std::error::Error for StorageError {}
