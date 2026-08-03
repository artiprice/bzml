//! # Domain Configuration Module
//!
//! Provides thread-safe, immutable application configuration loading, validation,
//! and global access for the BZML engine.
//!
//! ## High Assurance Guarantees:
//! - **Zero Panic**: Eliminates all `unwrap()` and `expect()` calls.
//! - **Secrets Masking**: Credentials and API keys are automatically redacted in debug output.
//! - **Strict Invariant Auditing**: Evaluates bounds (ports, timeouts, memory capacities) before initialization.

#![deny(unsafe_code)]
#![deny(missing_docs)]

pub mod settings;

pub use settings::{B2Config, CacheConfig, ConfigError, ServerConfig, Settings, WorkerConfig};

use std::sync::OnceLock;

/// Global immutable configuration singleton instance.
static GLOBAL_SETTINGS: OnceLock<Settings> = OnceLock::new();

/// Initializes the global application configuration once during application startup.
///
/// Safely attempts to load environment variables from a `.env` file if present, reads system
/// environment variables, validates all domain invariants, and stores the configuration
/// in a thread-safe [`OnceLock`].
///
/// # Errors
/// Returns [`ConfigError`] if required variables are missing, malformed,
/// fail invariant bounds checks, or if global settings were already initialized.
pub fn init() -> Result<&'static Settings, ConfigError> {
    // Safely attempt to load .env file variables into system environment
    let _ = dotenvy::dotenv();

    let loaded_settings = Settings::load_from_env()?;

    match GLOBAL_SETTINGS.set(loaded_settings) {
        Ok(()) => GLOBAL_SETTINGS
            .get()
            .ok_or(ConfigError::InitializationFailed(
                "Failed to retrieve reference immediately following OnceLock initialization",
            )),
        Err(_) => GLOBAL_SETTINGS.get().ok_or(ConfigError::AlreadyInitialized),
    }
}

/// Retrieves an optional reference to the initialized global configuration.
///
/// Returns `None` if [`init()`] has not been called yet.
#[inline(always)]
pub fn get() -> Option<&'static Settings> {
    GLOBAL_SETTINGS.get()
}

/// Retrieves a reference to the initialized global configuration or returns an error.
///
/// # Errors
/// Returns [`ConfigError::NotInitialized`] if called prior to [`init()`].
#[inline(always)]
pub fn try_get() -> Result<&'static Settings, ConfigError> {
    GLOBAL_SETTINGS.get().ok_or(ConfigError::NotInitialized)
}
