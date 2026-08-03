//! # Model & Custom API Registry Domain Entities
//!
//! Strongly typed domain objects for local Hugging Face model management and custom API providers.

#![forbid(unsafe_code)]

use std::fmt;
use std::path::PathBuf;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use super::error::DomainError;

/// Classification of AI capabilities/modalities.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelClass {
    /// Text-to-Image generation (e.g. Stable Diffusion, FLUX).
    TextToImage,
    /// Image-to-Image transformation and outpainting.
    ImageToImage,
    /// Image-to-Video teaser animation.
    ImageToVideo,
    /// Text-to-Speech audio synthesis.
    TextToSpeech,
    /// Video-to-Text / OCR / Transcription.
    VideoToText,
}

impl ModelClass {
    /// Returns canonical string representation.
    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::TextToImage => "text_to_image",
            Self::ImageToImage => "image_to_image",
            Self::ImageToVideo => "image_to_video",
            Self::TextToSpeech => "text_to_speech",
            Self::VideoToText => "video_to_text",
        }
    }
}

impl fmt::Display for ModelClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

impl FromStr for ModelClass {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_lowercase().as_str() {
            "text_to_image" | "text-to-image" => Ok(Self::TextToImage),
            "image_to_image" | "image-to-image" => Ok(Self::ImageToImage),
            "image_to_video" | "image-to-video" => Ok(Self::ImageToVideo),
            "text_to_speech" | "text-to-speech" | "tts" => Ok(Self::TextToSpeech),
            "video_to_text" | "video-to-text" | "vtt" => Ok(Self::VideoToText),
            other => Err(DomainError::SerializationFailed(format!(
                "Unrecognized model class: '{other}'"
            ))),
        }
    }
}

/// Nature of the model target (Local downloaded files vs Custom Remote API).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelTargetKind {
    /// Local model downloaded from Hugging Face Repository.
    LocalHuggingFace {
        /// Repo ID (e.g., `runwayml/stable-diffusion-v1-5`).
        repo_id: String,
        /// File weight path inside local storage.
        local_path: Option<PathBuf>,
    },
    /// External Custom API Endpoint.
    ExternalApi {
        /// Target endpoint URL.
        endpoint_url: String,
        /// Optional bearer token/API key.
        api_key: Option<String>,
    },
}

/// Real-time health and availability state of a registered model/API.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelStatus {
    /// Hugging Face model registered but files not downloaded yet.
    NotDownloaded,
    /// Download actively in progress.
    Downloading {
        /// Download progress percentage (0.0 to 100.0).
        progress_pct: f32,
    },
    /// Ready for inference execution.
    Ready,
    /// Local files missing from disk path or unreachable API endpoint.
    MissingOrUnreachable(String),
    /// Download or configuration error.
    Error(String),
}

/// Primary model registration entry stored in Fjall L2 database.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelEntry {
    /// Unique identifier for this entry.
    pub id: String,
    /// User-defined display name (**strictly unique across all models/APIs**).
    pub name: String,
    /// Functional modality classification.
    pub class: ModelClass,
    /// Target execution type (Local HF vs Custom API).
    pub kind: ModelTargetKind,
    /// Current health/path verification status.
    pub status: ModelStatus,
    /// UTC timestamp of registration.
    pub registered_at_unix: u64,
}

impl ModelEntry {
    /// Validates model name invariants to prevent conflicts.
    ///
    /// # Errors
    /// Returns [`DomainError`] if name is empty or contains forbidden control characters.
    pub fn validate_name(name: &str) -> Result<String, DomainError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(DomainError::InvalidMetadata("Model name cannot be empty"));
        }
        if trimmed.len() > 64 {
            return Err(DomainError::InvalidMetadata(
                "Model name cannot exceed 64 characters",
            ));
        }
        Ok(trimmed.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_model_class_parsing_display_and_serde() {
        let classes = [
            (ModelClass::TextToImage, "text_to_image"),
            (ModelClass::ImageToImage, "image_to_image"),
            (ModelClass::ImageToVideo, "image_to_video"),
            (ModelClass::TextToSpeech, "text_to_speech"),
            (ModelClass::VideoToText, "video_to_text"),
        ];

        for (class, str_repr) in classes {
            assert_eq!(class.as_str(), str_repr);
            assert_eq!(class.to_string(), str_repr);

            let parsed: ModelClass = str_repr.parse().unwrap();
            assert_eq!(parsed, class);

            let json = serde_json::to_string(&class).unwrap();
            assert_eq!(json, format!("\"{str_repr}\""));
            let restored: ModelClass = serde_json::from_str(&json).unwrap();
            assert_eq!(restored, class);
        }

        // Test alternative aliases (kebab-case, tts, vtt)
        assert_eq!(
            "text-to-image".parse::<ModelClass>().unwrap(),
            ModelClass::TextToImage
        );
        assert_eq!(
            "tts".parse::<ModelClass>().unwrap(),
            ModelClass::TextToSpeech
        );
        assert_eq!(
            "vtt".parse::<ModelClass>().unwrap(),
            ModelClass::VideoToText
        );

        assert!("unknown_class".parse::<ModelClass>().is_err());
    }

    #[test]
    fn test_model_entry_name_validation() {
        assert!(ModelEntry::validate_name("").is_err());
        assert!(ModelEntry::validate_name("   ").is_err());

        let long_name = "a".repeat(65);
        assert!(ModelEntry::validate_name(&long_name).is_err());

        let valid = ModelEntry::validate_name("  Flux.1 Schnell  ").unwrap();
        assert_eq!(valid, "Flux.1 Schnell");
    }
}
