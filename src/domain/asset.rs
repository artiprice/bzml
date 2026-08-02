//! # Asset Entity Module
//!
//! Defines the core `Asset` domain entity, metadata wrappers, and `AssetKind` classifications.

#![forbid(unsafe_code)]

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use super::error::DomainError;

/// Strongly typed unique identifier for digital assets.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[repr(transparent)]
pub struct AssetId(String);

impl AssetId {
    /// Creates a new validated `AssetId`.
    ///
    /// # Errors
    /// Returns [`DomainError::InvalidAssetId`] if the string is empty or contains only whitespace.
    pub fn new(id: impl Into<String>) -> Result<Self, DomainError> {
        let s = id.into();
        let trimmed = s.trim();
        if trimmed.is_empty() {
            return Err(DomainError::InvalidAssetId(
                "Asset ID cannot be empty or consist solely of whitespace",
            ));
        }
        Ok(Self(trimmed.to_string()))
    }

    /// Returns a slice reference to the underlying string ID.
    #[inline(always)]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl AsRef<str> for AssetId {
    #[inline(always)]
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for AssetId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl FromStr for AssetId {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::new(s)
    }
}

/// High-level media content classification derived from MIME types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssetKind {
    /// Image formats (JPEG, PNG, WEBP, AVIF, SVG, etc.).
    Image,
    /// Video formats (MP4, WEBM, MOV, AVI, etc.).
    Video,
    /// Audio formats (MP3, WAV, FLAC, AAC, OGG, etc.).
    Audio,
    /// Document formats (PDF, DOCX, TXT, etc.).
    Document,
    /// Fallback classification for unrecognized media types.
    Unknown,
}

impl AssetKind {
    /// Classifies an `AssetKind` based on an HTTP standard MIME type string.
    #[must_use]
    pub fn from_mime_type(mime: &str) -> Self {
        let clean = mime.trim();
        if clean.starts_with("image/") {
            Self::Image
        } else if clean.starts_with("video/") {
            Self::Video
        } else if clean.starts_with("audio/") {
            Self::Audio
        } else if clean == "application/pdf" || clean.starts_with("text/") {
            Self::Document
        } else {
            Self::Unknown
        }
    }

    /// Returns the canonical string identifier for the media kind.
    #[inline(always)]
    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Image => "image",
            Self::Video => "video",
            Self::Audio => "audio",
            Self::Document => "document",
            Self::Unknown => "unknown",
        }
    }
}

impl fmt::Display for AssetKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Technical metadata associated with a media asset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssetMetadata {
    /// Pixel width (applicable to images and video).
    pub width: Option<u32>,
    /// Pixel height (applicable to images and video).
    pub height: Option<u32>,
    /// Playback duration in seconds (applicable to video and audio).
    pub duration_secs: Option<u32>,
    /// Standard MIME content type string.
    pub mime_type: String,
    /// File footprint in bytes.
    pub content_length_bytes: u64,
    /// Cryptographic SHA-256 hash string (64 hexadecimal characters).
    pub sha256_checksum: String,
}

impl AssetMetadata {
    /// Constructs a validated `AssetMetadata` instance.
    ///
    /// # Errors
    /// Returns [`DomainError::InvalidChecksum`] if `sha256_checksum` is not 64 hex characters.
    pub fn new(
        width: Option<u32>,
        height: Option<u32>,
        duration_secs: Option<u32>,
        mime_type: impl Into<String>,
        content_length_bytes: u64,
        sha256_checksum: impl Into<String>,
    ) -> Result<Self, DomainError> {
        let checksum = sha256_checksum.into();
        let trimmed_checksum = checksum.trim();

        if trimmed_checksum.len() != 64 || !trimmed_checksum.chars().all(|c| c.is_ascii_hexdigit())
        {
            return Err(DomainError::InvalidChecksum(
                "SHA-256 checksum must be exactly 64 hexadecimal characters",
            ));
        }

        Ok(Self {
            width,
            height,
            duration_secs,
            mime_type: mime_type.into(),
            content_length_bytes,
            sha256_checksum: trimmed_checksum.to_lowercase(),
        })
    }
}

/// Primary domain entity representing a digital asset stored in Backblaze B2.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asset {
    /// Unique asset identifier.
    pub id: AssetId,
    /// Target Backblaze B2 bucket identifier.
    pub b2_bucket: String,
    /// Object path key within the B2 bucket.
    pub b2_key: String,
    /// Original file filename with extension.
    pub filename: String,
    /// High-level content classification.
    pub kind: AssetKind,
    /// Technical asset metadata.
    pub metadata: AssetMetadata,
    /// Entity creation time as a UTC Unix timestamp in seconds.
    pub created_at_unix_timestamp: u64,
}

impl Asset {
    /// Constructs a fully qualified public S3/B2 access URL for this asset.
    ///
    /// # Errors
    /// Returns [`DomainError::InvalidEndpoint`] if the provided endpoint URL is empty.
    pub fn construct_b2_url(&self, endpoint_url: &str) -> Result<String, DomainError> {
        let clean_endpoint = endpoint_url.trim().trim_matches('/');
        if clean_endpoint.is_empty() {
            return Err(DomainError::InvalidEndpoint("Endpoint URL cannot be empty"));
        }

        let clean_bucket = self.b2_bucket.trim().trim_matches('/');
        let clean_key = self.b2_key.trim().trim_start_matches('/');

        Ok(format!(
            "https://{clean_endpoint}/{clean_bucket}/{clean_key}"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID_SHA256: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

    #[test]
    fn test_asset_id_creation_validation() {
        assert!(AssetId::new("").is_err());
        assert!(AssetId::new("   ").is_err());

        let valid = AssetId::new("asset_12345").unwrap();
        assert_eq!(valid.as_str(), "asset_12345");
        assert_eq!(valid.to_string(), "asset_12345");
    }

    #[test]
    fn test_asset_kind_mimetype_parsing() {
        assert_eq!(AssetKind::from_mime_type("image/png"), AssetKind::Image);
        assert_eq!(AssetKind::from_mime_type("video/mp4"), AssetKind::Video);
        assert_eq!(AssetKind::from_mime_type("audio/mpeg"), AssetKind::Audio);
        assert_eq!(
            AssetKind::from_mime_type("application/pdf"),
            AssetKind::Document
        );
        assert_eq!(
            AssetKind::from_mime_type("application/octet-stream"),
            AssetKind::Unknown
        );
    }

    #[test]
    fn test_asset_metadata_checksum_validation() {
        let invalid_checksum = "short_hash";
        let res = AssetMetadata::new(
            Some(1920),
            Some(1080),
            None,
            "image/png",
            2048,
            invalid_checksum,
        );
        assert!(res.is_err());

        let valid_res = AssetMetadata::new(
            Some(1920),
            Some(1080),
            None,
            "image/png",
            2048,
            VALID_SHA256,
        );
        assert!(valid_res.is_ok());
    }

    #[test]
    fn test_construct_b2_url() {
        let asset = Asset {
            id: AssetId::new("asset_01").unwrap(),
            b2_bucket: "my-bucket".to_string(),
            b2_key: "raw/image.png".to_string(),
            filename: "image.png".to_string(),
            kind: AssetKind::Image,
            metadata: AssetMetadata::new(
                Some(800),
                Some(600),
                None,
                "image/png",
                1024,
                VALID_SHA256,
            )
            .unwrap(),
            created_at_unix_timestamp: 1700000000,
        };

        let url = asset
            .construct_b2_url("s3.eu-central-003.backblazeb2.com")
            .unwrap();
        assert_eq!(
            url,
            "https://s3.eu-central-003.backblazeb2.com/my-bucket/raw/image.png"
        );
    }
}
