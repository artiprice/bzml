//! # Domain Entities & Data Models
//!
//! Encapsulates core business entities, strong type wrappers, and immutability invariants
//! for digital assets and AI generative lineage provenance.
//!
//! ## High Assurance Guarantees
//! - **Zero Panic**: Eliminates all runtime panics across domain constructors and methods.
//! - **Strong Typing**: `AssetId` and classification enums eliminate primitive obsession bugs.
//! - **Deterministic Lineage**: Immutable provenance tracking with serializable cryptographic records.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod asset;
pub mod error;
pub mod lineage;
pub mod model_registry;
pub mod model_registry_default;

pub use asset::{Asset, AssetId, AssetKind, AssetMetadata};
pub use error::DomainError;
pub use lineage::{LineageRecord, TransformationKind};
pub use model_registry::{ModelClass, ModelEntry, ModelStatus, ModelTargetKind};
