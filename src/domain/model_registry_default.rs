//! # Default Model & API Registry Catalog
//!
//! Provides the complete curated catalog of default open-source AI models and persistent
//! Hugging Face repository links across all functional modality classes.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

use super::model_registry::{ModelClass, ModelEntry, ModelStatus, ModelTargetKind};

/// Returns the complete list of 22 default AI model presets for initial system seeding.
#[must_use]
pub fn default_model_presets(created_at_unix: u64) -> Vec<ModelEntry> {
    vec![
        // =========================================================================
        // 1. TEXT TO IMAGE (Generative Diffusion Models & Accelerated Utilities)
        // =========================================================================

        // Primary 1-Step CPU Local T2I Engine (~700MB)
        ModelEntry {
            id: "preset_sdxs_512".to_string(),
            name: "SDXS-512 DreamShaper (1-Step CPU)".to_string(),
            class: ModelClass::TextToImage,
            kind: ModelTargetKind::LocalHuggingFace {
                repo_id: "IDKiro/sdxs-512-dreamshaper".to_string(),
                local_path: None,
            },
            status: ModelStatus::NotDownloaded,
            registered_at_unix: created_at_unix,
        },
        // Micro-VAE Latent Decoder (~10MB)
        ModelEntry {
            id: "preset_taesd".to_string(),
            name: "TAESD Micro-VAE (Tiny AutoEncoder)".to_string(),
            class: ModelClass::TextToImage,
            kind: ModelTargetKind::LocalHuggingFace {
                repo_id: "madebyollin/taesd".to_string(),
                local_path: None,
            },
            status: ModelStatus::NotDownloaded,
            registered_at_unix: created_at_unix,
        },
        // Realistic / Portrait Distilled Model (~1.06GB)
        ModelEntry {
            id: "preset_tiny_sd".to_string(),
            name: "Segmind Tiny-SD (Realistic/Portrait)".to_string(),
            class: ModelClass::TextToImage,
            kind: ModelTargetKind::LocalHuggingFace {
                repo_id: "segmind/tiny-sd".to_string(),
                local_path: None,
            },
            status: ModelStatus::NotDownloaded,
            registered_at_unix: created_at_unix,
        },
        // Compact Block-Pruned T2I (~500MB)
        ModelEntry {
            id: "preset_bk_sdm".to_string(),
            name: "BK-SDM-Tiny (Block-Pruned 500MB)".to_string(),
            class: ModelClass::TextToImage,
            kind: ModelTargetKind::LocalHuggingFace {
                repo_id: "nota-ai/bk-sdm-tiny".to_string(),
                local_path: None,
            },
            status: ModelStatus::NotDownloaded,
            registered_at_unix: created_at_unix,
        },
        // Mobile-Optimized Latent Diffusion (~600MB)
        ModelEntry {
            id: "preset_mobile_diffusion".to_string(),
            name: "MobileDiffusion (Edge Mobile LDM)".to_string(),
            class: ModelClass::TextToImage,
            kind: ModelTargetKind::LocalHuggingFace {
                repo_id: "ikozlov/MobileDiffusion".to_string(),
                local_path: None,
            },
            status: ModelStatus::NotDownloaded,
            registered_at_unix: created_at_unix,
        },
        // 8-bit Quantized OpenVINO Model (~750MB)
        ModelEntry {
            id: "preset_sdxs_openvino".to_string(),
            name: "SDXS-512 OpenVINO INT8 (x86 AVX-512)".to_string(),
            class: ModelClass::TextToImage,
            kind: ModelTargetKind::LocalHuggingFace {
                repo_id: "rupeshs/sdxs-512-0.9-openvino".to_string(),
                local_path: None,
            },
            status: ModelStatus::NotDownloaded,
            registered_at_unix: created_at_unix,
        },
        // GGUF Quantized Format (~683MB)
        ModelEntry {
            id: "preset_sdxs_gguf".to_string(),
            name: "SDXS-512 TinySD Distilled GGUF".to_string(),
            class: ModelClass::TextToImage,
            kind: ModelTargetKind::LocalHuggingFace {
                repo_id: "concedo/sdxs-512-tinySDdistilled-GGUF".to_string(),
                local_path: None,
            },
            status: ModelStatus::NotDownloaded,
            registered_at_unix: created_at_unix,
        },
        // Cinematic High-Res 2-Step LoRA SDXL (~394MB)
        ModelEntry {
            id: "preset_sdxl_lightning".to_string(),
            name: "SDXL-Lightning 2-Step (Cinematic LoRA)".to_string(),
            class: ModelClass::TextToImage,
            kind: ModelTargetKind::LocalHuggingFace {
                repo_id: "ByteDance/SDXL-Lightning".to_string(),
                local_path: None,
            },
            status: ModelStatus::NotDownloaded,
            registered_at_unix: created_at_unix,
        },
        // Segmind Distilled SDXL (~2.5GB)
        ModelEntry {
            id: "preset_ssd_1b".to_string(),
            name: "Segmind SSD-1B (Distilled SDXL)".to_string(),
            class: ModelClass::TextToImage,
            kind: ModelTargetKind::LocalHuggingFace {
                repo_id: "Segmind/SSD-1B".to_string(),
                local_path: None,
            },
            status: ModelStatus::NotDownloaded,
            registered_at_unix: created_at_unix,
        },
        // CLIP Large Text Encoder (~1.7GB)
        ModelEntry {
            id: "preset_clip_vit_l14".to_string(),
            name: "CLIP ViT-L/14 Text Encoder".to_string(),
            class: ModelClass::TextToImage,
            kind: ModelTargetKind::LocalHuggingFace {
                repo_id: "openai/clip-vit-large-patch14".to_string(),
                local_path: None,
            },
            status: ModelStatus::NotDownloaded,
            registered_at_unix: created_at_unix,
        },
        // =========================================================================
        // 2. IMAGE TO IMAGE (Outpainting & Aspect Ratio Extension)
        // =========================================================================

        // SD v2.1 Base Outpainting (~2.2GB)
        ModelEntry {
            id: "preset_sd21_base".to_string(),
            name: "SD v2.1 Base (Image-to-Image Outpainting)".to_string(),
            class: ModelClass::ImageToImage,
            kind: ModelTargetKind::LocalHuggingFace {
                repo_id: "stabilityai/stable-diffusion-2-1-base".to_string(),
                local_path: None,
            },
            status: ModelStatus::NotDownloaded,
            registered_at_unix: created_at_unix,
        },
        // =========================================================================
        // 3. TEXT TO SPEECH (Voiceover & Voice Creation / Qwen3-TTS Family)
        // =========================================================================

        // Kokoro 82M Ultra-Fast SOTA TTS (~300MB)
        ModelEntry {
            id: "preset_kokoro_82m".to_string(),
            name: "Kokoro 82M TTS (Studio Voice)".to_string(),
            class: ModelClass::TextToSpeech,
            kind: ModelTargetKind::LocalHuggingFace {
                repo_id: "hexgrad/Kokoro-82M".to_string(),
                local_path: None,
            },
            status: ModelStatus::NotDownloaded,
            registered_at_unix: created_at_unix,
        },
        // Microsoft SpeechT5 (~300MB)
        ModelEntry {
            id: "preset_speecht5".to_string(),
            name: "SpeechT5 TTS (Microsoft Multi-Voice)".to_string(),
            class: ModelClass::TextToSpeech,
            kind: ModelTargetKind::LocalHuggingFace {
                repo_id: "microsoft/speecht5_tts".to_string(),
                local_path: None,
            },
            status: ModelStatus::NotDownloaded,
            registered_at_unix: created_at_unix,
        },
        // Qwen3-TTS: 0.6B Fast Edge Voice Synthesis (~1.2GB)
        ModelEntry {
            id: "preset_qwen3_tts_06b_custom".to_string(),
            name: "Qwen3-TTS 0.6B CustomVoice (Fast Edge TTS)".to_string(),
            class: ModelClass::TextToSpeech,
            kind: ModelTargetKind::LocalHuggingFace {
                repo_id: "Qwen/Qwen3-TTS-12Hz-0.6B-CustomVoice".to_string(),
                local_path: None,
            },
            status: ModelStatus::NotDownloaded,
            registered_at_unix: created_at_unix,
        },
        // Qwen3-TTS: 0.6B Fast Zero-Shot Voice Cloning (~1.2GB)
        ModelEntry {
            id: "preset_qwen3_tts_06b_base".to_string(),
            name: "Qwen3-TTS 0.6B Base (3s Voice Clone)".to_string(),
            class: ModelClass::TextToSpeech,
            kind: ModelTargetKind::LocalHuggingFace {
                repo_id: "Qwen/Qwen3-TTS-12Hz-0.6B-Base".to_string(),
                local_path: None,
            },
            status: ModelStatus::NotDownloaded,
            registered_at_unix: created_at_unix,
        },
        // Qwen3-TTS: 1.7B Voice Creation from Natural Language (~3.4GB)
        ModelEntry {
            id: "preset_qwen3_tts_17b_design".to_string(),
            name: "Qwen3-TTS 1.7B VoiceDesign (Prompt Voice Creation)".to_string(),
            class: ModelClass::TextToSpeech,
            kind: ModelTargetKind::LocalHuggingFace {
                repo_id: "Qwen/Qwen3-TTS-12Hz-1.7B-VoiceDesign".to_string(),
                local_path: None,
            },
            status: ModelStatus::NotDownloaded,
            registered_at_unix: created_at_unix,
        },
        // Qwen3-TTS: 1.7B Studio Multilingual TTS (~3.4GB)
        ModelEntry {
            id: "preset_qwen3_tts_17b_custom".to_string(),
            name: "Qwen3-TTS 1.7B CustomVoice (Studio Multilingual)".to_string(),
            class: ModelClass::TextToSpeech,
            kind: ModelTargetKind::LocalHuggingFace {
                repo_id: "Qwen/Qwen3-TTS-12Hz-1.7B-CustomVoice".to_string(),
                local_path: None,
            },
            status: ModelStatus::NotDownloaded,
            registered_at_unix: created_at_unix,
        },
        // Qwen3-TTS: 1.7B Pro Voice Cloning (~3.4GB)
        ModelEntry {
            id: "preset_qwen3_tts_17b_base".to_string(),
            name: "Qwen3-TTS 1.7B Base (Pro Voice Clone)".to_string(),
            class: ModelClass::TextToSpeech,
            kind: ModelTargetKind::LocalHuggingFace {
                repo_id: "Qwen/Qwen3-TTS-12Hz-1.7B-Base".to_string(),
                local_path: None,
            },
            status: ModelStatus::NotDownloaded,
            registered_at_unix: created_at_unix,
        },
        // Qwen3-TTS: 12Hz Multi-Codebook Tokenizer (~50MB)
        ModelEntry {
            id: "preset_qwen3_tokenizer".to_string(),
            name: "Qwen3-TTS Tokenizer 12Hz".to_string(),
            class: ModelClass::TextToSpeech,
            kind: ModelTargetKind::LocalHuggingFace {
                repo_id: "Qwen/Qwen3-TTS-Tokenizer-12Hz".to_string(),
                local_path: None,
            },
            status: ModelStatus::NotDownloaded,
            registered_at_unix: created_at_unix,
        },
        // =========================================================================
        // 4. VIDEO TO TEXT (Vision Captioning, OCR & Audio Transcription)
        // =========================================================================

        // Microsoft Florence-2 Multi-Task Vision & OCR (~800MB)
        ModelEntry {
            id: "preset_florence2".to_string(),
            name: "Florence-2 Vision & OCR (Microsoft)".to_string(),
            class: ModelClass::VideoToText,
            kind: ModelTargetKind::LocalHuggingFace {
                repo_id: "microsoft/Florence-2-base".to_string(),
                local_path: None,
            },
            status: ModelStatus::NotDownloaded,
            registered_at_unix: created_at_unix,
        },
        // OpenAI Whisper Speech Transcribe (~480MB)
        ModelEntry {
            id: "preset_whisper_small".to_string(),
            name: "Whisper Speech Transcribe (OpenAI)".to_string(),
            class: ModelClass::VideoToText,
            kind: ModelTargetKind::LocalHuggingFace {
                repo_id: "openai/whisper-small".to_string(),
                local_path: None,
            },
            status: ModelStatus::NotDownloaded,
            registered_at_unix: created_at_unix,
        },
        // =========================================================================
        // 5. IMAGE TO VIDEO (Motion Animation & Teaser Clips)
        // =========================================================================

        // AnimateDiff Motion Adapter v1.5 (~1.2GB)
        ModelEntry {
            id: "preset_animatediff".to_string(),
            name: "AnimateDiff Motion v1.5 (Video Teaser)".to_string(),
            class: ModelClass::ImageToVideo,
            kind: ModelTargetKind::LocalHuggingFace {
                repo_id: "guoyww/animatediff-motion-adapter-v1-5-2".to_string(),
                local_path: None,
            },
            status: ModelStatus::NotDownloaded,
            registered_at_unix: created_at_unix,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn test_default_model_presets_uniqueness_and_validity() {
        let presets = default_model_presets(1700000000);
        assert!(!presets.is_empty(), "default presets should not be empty");

        let mut ids = HashSet::new();
        let mut names = HashSet::new();

        for model in &presets {
            assert!(!model.id.is_empty(), "model ID must not be empty");
            assert!(
                ids.insert(&model.id),
                "duplicate model ID found: {}",
                model.id
            );

            let lower_name = model.name.to_lowercase();
            assert!(
                names.insert(lower_name.clone()),
                "duplicate model name found: {}",
                model.name
            );

            assert!(
                ModelEntry::validate_name(&model.name).is_ok(),
                "model name invariant failed: {}",
                model.name
            );
        }
    }
}
