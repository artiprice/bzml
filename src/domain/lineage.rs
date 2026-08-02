//! # Provenance & Lineage Module
//!
//! Encapsulates lineage tracking records (`LineageRecord`) and AI model transformation definitions
//! for immutable provenance audit trails stored directly in Backblaze B2.

#![forbid(unsafe_code)]

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::asset::AssetId;
use super::error::DomainError;

/// Enumeration of generative AI processing and transformation types.
///
/// `Serialize`/`Deserialize`/`FromStr` are implemented by hand rather than derived: serde's
/// `rename_all = "snake_case"` only inserts underscores at letter-case transitions, so a derive
/// would silently turn `Outpainting16x9` into `"outpainting16x9"` instead of `"outpainting_16x9"`
/// — diverging from [`TransformationKind::as_str`], which every other call site (HTML forms, the
/// transform handler, the Python worker adapter) already treats as canonical. Routing every
/// string conversion through `as_str`/`from_str` keeps a single source of truth.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransformationKind {
    /// Aspect ratio extension to 16:9 widescreen format via generative outpainting.
    Outpainting16x9,
    /// Aspect ratio extension to 9:16 portrait format via generative outpainting.
    Outpainting9x16,
    /// Generative animation conversion producing a 5-second video teaser clip.
    VideoTeaser5s,
    /// Automated text-to-speech AI voiceover synthesis.
    AudioVoiceover,
    /// Automated background matting and object isolation.
    BackgroundRemoval,
    /// Custom prompt-driven AI style remixing or variation.
    CustomRemix,
}

impl TransformationKind {
    /// Returns the canonical string identifier for the transformation type.
    #[inline(always)]
    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Outpainting16x9 => "outpainting_16x9",
            Self::Outpainting9x16 => "outpainting_9x16",
            Self::VideoTeaser5s => "video_teaser_5s",
            Self::AudioVoiceover => "audio_voiceover",
            Self::BackgroundRemoval => "background_removal",
            Self::CustomRemix => "custom_remix",
        }
    }
}

impl fmt::Display for TransformationKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

impl FromStr for TransformationKind {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim() {
            "outpainting_16x9" => Ok(Self::Outpainting16x9),
            "outpainting_9x16" => Ok(Self::Outpainting9x16),
            "video_teaser_5s" => Ok(Self::VideoTeaser5s),
            "audio_voiceover" => Ok(Self::AudioVoiceover),
            "background_removal" => Ok(Self::BackgroundRemoval),
            "custom_remix" => Ok(Self::CustomRemix),
            other => Err(DomainError::InvalidTransformationKind(other.to_string())),
        }
    }
}

impl Serialize for TransformationKind {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for TransformationKind {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        raw.parse::<Self>().map_err(serde::de::Error::custom)
    }
}

/// Immutable provenance audit log capturing the origin and generative derivation of an asset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineageRecord {
    /// Unique identifier of the generated child asset.
    pub asset_id: AssetId,
    /// Unique identifier of the original parent asset.
    pub parent_asset_id: AssetId,
    /// Target Backblaze B2 bucket storing the output asset and lineage log.
    pub b2_bucket: String,
    /// Object key path within the B2 bucket.
    pub b2_key: String,
    /// Specific AI transformation executed.
    pub transformation_type: TransformationKind,
    /// AI service model provider name (e.g., "FLUX.1-schnell", "Runway Gen-3", "ElevenLabs").
    pub ai_provider: String,
    /// Textual prompt or parameters supplied to the generative model.
    pub prompt: String,
    /// Unix timestamp when generation completed.
    pub generated_at_unix_timestamp: u64,
    /// AI model invocation latency measured in milliseconds.
    pub execution_latency_ms: u64,
    /// Cryptographic SHA-256 digest of the generated asset binary.
    pub checksum_sha256: String,
}

impl LineageRecord {
    /// Serializes the lineage audit record to a formatted JSON string for sidecar storage (*.lineage.json).
    ///
    /// # Errors
    /// Returns [`DomainError::SerializationFailed`] if JSON encoding fails.
    pub fn to_json_string(&self) -> Result<String, DomainError> {
        serde_json::to_string_pretty(self)
            .map_err(|e| DomainError::SerializationFailed(e.to_string()))
    }

    /// Deserializes a lineage audit record from a sidecar JSON string.
    ///
    /// # Errors
    /// Returns [`DomainError::SerializationFailed`] if JSON decoding fails or structure is malformed.
    pub fn from_json_str(json: &str) -> Result<Self, DomainError> {
        serde_json::from_str(json).map_err(|e| DomainError::SerializationFailed(e.to_string()))
    }

    /// Derives the standard sidecar metadata object key for a given asset object key.
    ///
    /// # Example
    /// `"generated/image.png"` becomes `"generated/image.png.lineage.json"`
    #[inline]
    #[must_use]
    pub fn construct_lineage_key(asset_b2_key: &str) -> String {
        format!("{asset_b2_key}.lineage.json")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID_SHA256: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

    #[test]
    fn test_lineage_json_serialization_roundtrip() {
        let record = LineageRecord {
            asset_id: AssetId::new("child_01").unwrap(),
            parent_asset_id: AssetId::new("parent_01").unwrap(),
            b2_bucket: "test-bucket".to_string(),
            b2_key: "generated/image_16x9.png".to_string(),
            transformation_type: TransformationKind::Outpainting16x9,
            ai_provider: "FLUX.1-schnell".to_string(),
            prompt: "expand background with futuristic cityscape".to_string(),
            generated_at_unix_timestamp: 1700000000,
            execution_latency_ms: 1250,
            checksum_sha256: VALID_SHA256.to_string(),
        };

        let json = record.to_json_string().unwrap();
        assert!(json.contains("outpainting_16x9"));
        assert!(json.contains("FLUX.1-schnell"));

        let restored = LineageRecord::from_json_str(&json).unwrap();
        assert_eq!(record, restored);
    }

    #[test]
    fn test_construct_lineage_key() {
        let key = LineageRecord::construct_lineage_key("media/asset123.jpg");
        assert_eq!(key, "media/asset123.jpg.lineage.json");
    }

    #[test]
    fn test_transformation_kind_str_roundtrip_matches_serde() {
        let all_kinds = [
            TransformationKind::Outpainting16x9,
            TransformationKind::Outpainting9x16,
            TransformationKind::VideoTeaser5s,
            TransformationKind::AudioVoiceover,
            TransformationKind::BackgroundRemoval,
            TransformationKind::CustomRemix,
        ];

        for kind in all_kinds {
            // `as_str()` / `FromStr` must round-trip exactly.
            let parsed: TransformationKind = kind.as_str().parse().unwrap();
            assert_eq!(parsed, kind);

            // Serde must agree with `as_str()` byte-for-byte (this is the exact class of bug
            // where a derived `rename_all = "snake_case"` silently diverges from a hand-written
            // `as_str()` for identifiers containing digits, e.g. `Outpainting16x9`).
            let json = serde_json::to_string(&kind).unwrap();
            assert_eq!(json, format!("\"{}\"", kind.as_str()));

            let restored: TransformationKind = serde_json::from_str(&json).unwrap();
            assert_eq!(restored, kind);
        }

        assert!("not_a_real_kind".parse::<TransformationKind>().is_err());
    }
}
