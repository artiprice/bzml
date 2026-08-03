//! # Settings & Environment Invariant Parser
//!
//! Contains configuration structures, `std::env` parsers, custom debug redactors,
//! and strict validation handlers for the BZML system.

#![forbid(unsafe_code)]

use std::fmt;
use std::path::PathBuf;
use std::str::FromStr;

/// Custom configuration errors preventing panic conditions across domain boundaries.
#[derive(Debug, PartialEq, Eq, Clone)]
pub enum ConfigError {
    /// Required environment variable is missing from the environment.
    MissingEnvVar(&'static str),
    /// Environment variable contains invalid non-UTF-8 or malformed characters.
    InvalidValue {
        /// Name of the environment variable.
        var: &'static str,
        /// Description of the parsing failure.
        reason: String,
    },
    /// Parsed value violates domain constraint bounds.
    OutOfBounds {
        /// Name of the environment variable.
        var: &'static str,
        /// Detail explaining the boundary violation.
        details: &'static str,
    },
    /// Configured filesystem path does not exist or is inaccessible.
    PathDoesNotExist {
        /// Name of the environment variable.
        var: &'static str,
        /// Non-existent path.
        path: PathBuf,
    },
    /// The global settings instance has already been initialized.
    AlreadyInitialized,
    /// The global settings instance has not been initialized yet.
    NotInitialized,
    /// Internal failure during singleton static assignment.
    InitializationFailed(&'static str),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingEnvVar(var) => {
                write!(
                    f,
                    "Configuration error: Missing required environment variable '{var}'"
                )
            }
            Self::InvalidValue { var, reason } => {
                write!(
                    f,
                    "Configuration error: Invalid value for '{var}': {reason}"
                )
            }
            Self::OutOfBounds { var, details } => {
                write!(
                    f,
                    "Configuration error: Value for '{var}' is out of bounds: {details}"
                )
            }
            Self::PathDoesNotExist { var, path } => {
                write!(
                    f,
                    "Configuration error: Path for '{var}' does not exist: {}",
                    path.display()
                )
            }
            Self::AlreadyInitialized => {
                write!(
                    f,
                    "Configuration error: Global settings have already been initialized"
                )
            }
            Self::NotInitialized => {
                write!(
                    f,
                    "Configuration error: Global settings are not initialized"
                )
            }
            Self::InitializationFailed(msg) => {
                write!(f, "Configuration error: Initialization failed: {msg}")
            }
        }
    }
}

impl std::error::Error for ConfigError {}

/// Root structure containing all application settings.
#[derive(Clone)]
pub struct Settings {
    /// Backblaze B2 Object Storage configurations.
    pub b2: B2Config,
    /// Axum HTTP Server network configurations.
    pub server: ServerConfig,
    /// L1 (RAM) and L2 (Disk) multi-tier cache configurations.
    pub cache: CacheConfig,
    /// Orchestration settings for Python Genblaze AI Workers.
    pub worker: WorkerConfig,
}

impl fmt::Debug for Settings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Settings")
            .field("b2", &self.b2)
            .field("server", &self.server)
            .field("cache", &self.cache)
            .field("worker", &self.worker)
            .finish()
    }
}

/// Connection parameters for Backblaze B2 S3-compatible Storage.
#[derive(Clone)]
pub struct B2Config {
    /// B2 Key ID / Account ID.
    pub key_id: String,
    /// B2 Application Key (Secret material — redacted in Debug).
    pub application_key: String,
    /// Name of the target B2 Bucket.
    pub bucket_name: String,
    /// Custom S3 endpoint URL (e.g., `s3.eu-central-003.backblazeb2.com`).
    pub endpoint_url: String,
    /// B2 Target Region (e.g., `eu-central-003`).
    pub region: String,
}

// Secrecy Protection: Explicit Debug implementation redacts application_key
impl fmt::Debug for B2Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("B2Config")
            .field("key_id", &self.key_id)
            .field("application_key", &"[REDACTED_SECRET]")
            .field("bucket_name", &self.bucket_name)
            .field("endpoint_url", &self.endpoint_url)
            .field("region", &self.region)
            .finish()
    }
}

/// HTTP Server network and limits configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerConfig {
    /// Network interface binding host address (e.g., `0.0.0.0`).
    pub host: String,
    /// Network socket port (Range: 1 to 65535).
    pub port: u16,
    /// Request timeout budget in milliseconds.
    pub request_timeout_ms: u64,
    /// Maximum HTTP payload body size limit in bytes.
    pub max_body_limit_bytes: usize,
}

/// Multi-tier caching and dynamic batching configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheConfig {
    /// L1 RAM capacity bound in item count (`quick_cache`).
    pub l1_ram_capacity_items: usize,
    /// Disk directory location for the L2 key-value persistence engine (`fjall`).
    pub l2_disk_path: PathBuf,
    /// Dynamic request aggregation window duration in milliseconds.
    pub batch_window_ms: u64,
    /// Maximum number of batched inference requests per execution pass.
    pub max_batch_size: usize,
}

/// Execution settings for external Python SDK worker processes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkerConfig {
    /// File path to the Python runtime executable.
    pub python_binary_path: PathBuf,
    /// File path to the worker entry script (`genblaze_worker.py`).
    pub script_path: PathBuf,
    /// Maximum worker invocation timeout in seconds.
    pub worker_timeout_secs: u64,
}

impl Settings {
    /// Loads and validates application configuration from environment variables.
    ///
    /// # Errors
    /// Returns [`ConfigError`] if required variables are missing or fail bounds validation.
    pub fn load_from_env() -> Result<Self, ConfigError> {
        let b2 = B2Config::parse_from_env()?;
        let server = ServerConfig::parse_from_env()?;
        let cache = CacheConfig::parse_from_env()?;
        let worker = WorkerConfig::parse_from_env()?;

        let settings = Self {
            b2,
            server,
            cache,
            worker,
        };

        settings.validate()?;
        Ok(settings)
    }

    /// Global cross-domain verification check.
    fn validate(&self) -> Result<(), ConfigError> {
        Ok(())
    }
}

impl B2Config {
    /// Parses the Backblaze B2 configuration from the environment.
    ///
    /// Credentials are **optional at boot**: if `B2_KEY_ID` / `B2_APP_KEY` (or the legacy
    /// `B2_APPLICATION_KEY`) / `B2_BUCKET_NAME` are absent, the fields are left empty and the server
    /// starts without a remote connection — a bucket can be connected later from the UI. When a
    /// bucket name *is* supplied it is still validated against the S3/B2 naming rules.
    fn parse_from_env() -> Result<Self, ConfigError> {
        let key_id = parse_env_string_or_default("B2_KEY_ID", "");
        // Accept the canonical genblaze var name first, then the legacy one.
        let application_key = {
            let app_key = parse_env_string_or_default("B2_APP_KEY", "");
            if app_key.is_empty() {
                parse_env_string_or_default("B2_APPLICATION_KEY", "")
            } else {
                app_key
            }
        };
        // Bucket may come from B2_BUCKET_NAME or B2_BUCKET (genblaze's name).
        let bucket_name = {
            let name = parse_env_string_or_default("B2_BUCKET_NAME", "");
            if name.is_empty() {
                parse_env_string_or_default("B2_BUCKET", "")
            } else {
                name
            }
        };
        let endpoint_url =
            parse_env_string_or_default("B2_ENDPOINT_URL", "s3.eu-central-003.backblazeb2.com");
        let region = parse_env_string_or_default("B2_REGION", "eu-central-003");

        // Validate bucket name only when one is provided (empty = "not connected at boot").
        if !bucket_name.is_empty() {
            let bucket_len = bucket_name.len();
            if !(3..=63).contains(&bucket_len) {
                return Err(ConfigError::OutOfBounds {
                    var: "B2_BUCKET_NAME",
                    details: "Bucket name length must be between 3 and 63 characters",
                });
            }
            if !bucket_name
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '.')
            {
                return Err(ConfigError::InvalidValue {
                    var: "B2_BUCKET_NAME",
                    reason:
                        "Bucket name contains invalid characters (lowercase alphanumeric, '.', '-' allowed)"
                            .to_string(),
                });
            }
        }

        Ok(Self {
            key_id,
            application_key,
            bucket_name,
            endpoint_url,
            region,
        })
    }
}

impl ServerConfig {
    fn parse_from_env() -> Result<Self, ConfigError> {
        let host = parse_env_string_or_default("SERVER_HOST", "0.0.0.0");
        // A port must be explicitly configured and in the valid 1..=65535 range. Port 0 (OS-assigned
        // ephemeral) is rejected here because a user-facing server needs a stable, known port.
        let port: u16 = parse_env_type_or_default("SERVER_PORT", 3000)?;
        let request_timeout_ms: u64 = parse_env_type_or_default("SERVER_TIMEOUT_MS", 10000)?;
        let max_body_limit_bytes: usize =
            parse_env_type_or_default("SERVER_MAX_BODY_LIMIT_BYTES", 10 * 1024 * 1024)?; // 10 MB

        if port == 0 {
            return Err(ConfigError::OutOfBounds {
                var: "SERVER_PORT",
                details: "Port must be between 1 and 65535 (0 is not allowed)",
            });
        }

        if request_timeout_ms < 100 {
            return Err(ConfigError::OutOfBounds {
                var: "SERVER_TIMEOUT_MS",
                details: "Request timeout must be at least 100 milliseconds",
            });
        }

        // Limit payload bounds to prevent memory exhaustion (1 KB min, 1 GB max)
        if !(1024..=1024 * 1024 * 1024).contains(&max_body_limit_bytes) {
            return Err(ConfigError::OutOfBounds {
                var: "SERVER_MAX_BODY_LIMIT_BYTES",
                details: "Maximum body limit must be between 1 KB and 1 GB",
            });
        }

        Ok(Self {
            host,
            port,
            request_timeout_ms,
            max_body_limit_bytes,
        })
    }
}

impl CacheConfig {
    fn parse_from_env() -> Result<Self, ConfigError> {
        let l1_ram_capacity_items: usize =
            parse_env_type_or_default("CACHE_L1_RAM_CAPACITY", 10_000)?;
        let l2_disk_path_str = parse_env_string_or_default("CACHE_L2_DISK_PATH", "./data/fjall_db");
        let l2_disk_path = PathBuf::from(l2_disk_path_str);

        let batch_window_ms: u64 = parse_env_type_or_default("CACHE_BATCH_WINDOW_MS", 50)?;
        let max_batch_size: usize = parse_env_type_or_default("CACHE_MAX_BATCH_SIZE", 16)?;

        if l1_ram_capacity_items == 0 {
            return Err(ConfigError::OutOfBounds {
                var: "CACHE_L1_RAM_CAPACITY",
                details: "L1 capacity must be greater than 0 items",
            });
        }

        if !(1..=5000).contains(&batch_window_ms) {
            return Err(ConfigError::OutOfBounds {
                var: "CACHE_BATCH_WINDOW_MS",
                details: "Batch window duration must be between 1ms and 5000ms",
            });
        }

        if !(1..=1024).contains(&max_batch_size) {
            return Err(ConfigError::OutOfBounds {
                var: "CACHE_MAX_BATCH_SIZE",
                details: "Max batch size must be between 1 and 1024",
            });
        }

        Ok(Self {
            l1_ram_capacity_items,
            l2_disk_path,
            batch_window_ms,
            max_batch_size,
        })
    }
}

impl WorkerConfig {
    fn parse_from_env() -> Result<Self, ConfigError> {
        let python_binary_path_str = parse_env_string_or_default("WORKER_PYTHON_BINARY", "python3");
        let script_path_str =
            parse_env_string_or_default("WORKER_SCRIPT_PATH", "./scripts/genblaze_worker.py");

        let python_binary_path = PathBuf::from(python_binary_path_str);
        let script_path = PathBuf::from(script_path_str);
        let worker_timeout_secs: u64 = parse_env_type_or_default("WORKER_TIMEOUT_SECS", 30)?;

        if worker_timeout_secs == 0 {
            return Err(ConfigError::OutOfBounds {
                var: "WORKER_TIMEOUT_SECS",
                details: "Worker execution timeout must be greater than 0 seconds",
            });
        }

        Ok(Self {
            python_binary_path,
            script_path,
            worker_timeout_secs,
        })
    }
}

// === Panic-Free Environment Parsing Helpers ===

fn parse_env_string(var_name: &'static str) -> Result<String, ConfigError> {
    match std::env::var(var_name) {
        Ok(val) if !val.trim().is_empty() => Ok(val),
        Ok(_) => Err(ConfigError::InvalidValue {
            var: var_name,
            reason: "Variable consists solely of whitespace".to_string(),
        }),
        Err(std::env::VarError::NotPresent) => Err(ConfigError::MissingEnvVar(var_name)),
        Err(std::env::VarError::NotUnicode(_)) => Err(ConfigError::InvalidValue {
            var: var_name,
            reason: "Environment variable value is not valid UTF-8".to_string(),
        }),
    }
}

fn parse_env_string_or_default(var_name: &'static str, default: &'static str) -> String {
    match std::env::var(var_name) {
        Ok(val) if !val.trim().is_empty() => val,
        _ => default.to_string(),
    }
}

fn parse_env_type_or_default<T>(var_name: &'static str, default: T) -> Result<T, ConfigError>
where
    T: FromStr,
    T::Err: fmt::Display,
{
    match std::env::var(var_name) {
        Ok(val) => {
            let trimmed = val.trim();
            if trimmed.is_empty() {
                Ok(default)
            } else {
                trimmed.parse::<T>().map_err(|e| ConfigError::InvalidValue {
                    var: var_name,
                    reason: e.to_string(),
                })
            }
        }
        Err(std::env::VarError::NotPresent) => Ok(default),
        Err(std::env::VarError::NotUnicode(_)) => Err(ConfigError::InvalidValue {
            var: var_name,
            reason: "Environment variable value is not valid UTF-8".to_string(),
        }),
    }
}

// === UNIT TESTS ===

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_secret_masking_in_debug_format() {
        let b2_config = B2Config {
            key_id: "test_key_id".to_string(),
            application_key: "HIGH_SECURITY_SECRET_TOKEN_9999".to_string(),
            bucket_name: "gendam-media-bucket".to_string(),
            endpoint_url: "s3.eu-central-003.backblazeb2.com".to_string(),
            region: "eu-central-003".to_string(),
        };

        let debug_output = format!("{b2_config:?}");
        assert!(debug_output.contains("[REDACTED_SECRET]"));
        assert!(!debug_output.contains("HIGH_SECURITY_SECRET_TOKEN_9999"));
    }

    #[test]
    fn test_bucket_name_bounds_and_format_validation() {
        std::env::set_var("B2_KEY_ID", "valid_key_id");
        std::env::set_var("B2_APPLICATION_KEY", "valid_secret");

        // Test name too short
        std::env::set_var("B2_BUCKET_NAME", "ab");
        let res_short = B2Config::parse_from_env();
        assert!(matches!(
            res_short,
            Err(ConfigError::OutOfBounds {
                var: "B2_BUCKET_NAME",
                ..
            })
        ));

        // Test invalid uppercase characters
        std::env::set_var("B2_BUCKET_NAME", "Invalid_Upper_Bucket");
        let res_char = B2Config::parse_from_env();
        assert!(matches!(
            res_char,
            Err(ConfigError::InvalidValue {
                var: "B2_BUCKET_NAME",
                ..
            })
        ));

        // Test valid bucket name
        std::env::set_var("B2_BUCKET_NAME", "valid-bucket-name-123");
        let res_ok = B2Config::parse_from_env();
        assert!(res_ok.is_ok());
    }

    #[test]
    fn test_server_port_bounds_validation() {
        std::env::set_var("SERVER_PORT", "0");
        let res = ServerConfig::parse_from_env();
        assert!(matches!(
            res,
            Err(ConfigError::OutOfBounds {
                var: "SERVER_PORT",
                ..
            })
        ));

        std::env::set_var("SERVER_PORT", "8080");
        let res_ok = ServerConfig::parse_from_env();
        assert_eq!(res_ok.unwrap().port, 8080);
    }

    #[test]
    fn test_cache_config_bounds_validation() {
        std::env::set_var("CACHE_BATCH_WINDOW_MS", "0");
        let res_zero = CacheConfig::parse_from_env();
        assert!(matches!(
            res_zero,
            Err(ConfigError::OutOfBounds {
                var: "CACHE_BATCH_WINDOW_MS",
                ..
            })
        ));

        std::env::set_var("CACHE_BATCH_WINDOW_MS", "50");
        let res_ok = CacheConfig::parse_from_env();
        assert_eq!(res_ok.unwrap().batch_window_ms, 50);
    }
}
