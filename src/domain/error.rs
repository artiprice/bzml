//! # Domain Errors Module
//!
//! Defines strongly typed domain error variants for business logic validation.

#![forbid(unsafe_code)]

use std::fmt;

/// Domain error variants occurring during entity validation and lineage serialization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DomainError {
    /// Asset ID is empty or contains forbidden characters.
    InvalidAssetId(&'static str),
    /// SHA-256 checksum string is invalid (must be 64 hexadecimal characters).
    InvalidChecksum(&'static str),
    /// Media dimensions or attributes are invalid or out of bounds.
    InvalidMetadata(&'static str),
    /// URL construction failed due to invalid endpoint formatting.
    InvalidEndpoint(&'static str),
    /// Serialization or deserialization failure for domain representations.
    SerializationFailed(String),
    /// Transformation kind string does not match any known canonical variant.
    InvalidTransformationKind(String),
}

impl fmt::Display for DomainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidAssetId(msg) => write!(f, "Domain Error (Invalid Asset ID): {msg}"),
            Self::InvalidChecksum(msg) => write!(f, "Domain Error (Invalid Checksum): {msg}"),
            Self::InvalidMetadata(msg) => write!(f, "Domain Error (Invalid Metadata): {msg}"),
            Self::InvalidEndpoint(msg) => write!(f, "Domain Error (Invalid Endpoint): {msg}"),
            Self::SerializationFailed(err) => write!(f, "Domain Error (Serialization): {err}"),
            Self::InvalidTransformationKind(raw) => write!(
                f,
                "Domain Error (Invalid Transformation Kind): '{raw}' is not a recognized transformation"
            ),
        }
    }
}

impl std::error::Error for DomainError {}
