//! # Axum HTTP Request Handlers Module
//!
//! Submodules for processing web requests: the SPA shell, HTMX search, AI transformations,
//! deletion, in-UI asset view/download, bucket sync, runtime settings, live bucket connection,
//! multipart uploads, provenance/lineage viewing, and the model registry.

#![forbid(unsafe_code)]

pub mod connection;
pub mod delete;
pub mod health;
pub mod index;
pub mod lineage;
pub mod models;
pub mod open;
pub mod search;
pub mod settings;
pub mod sync;
pub mod transform;
pub mod upload;

pub use connection::{
    activate_connection_handler, connect_bucket_handler, connection_status_handler,
    disconnect_connection_handler, list_connections_handler,
};
pub use delete::delete_asset_handler;
pub use health::health_handler;
pub use index::index_handler;
pub use lineage::lineage_handler;
pub use models::{
    add_model_handler, delete_model_handler, get_model_manager_handler, list_models_json_handler,
    model_status_handler, trigger_download_handler,
};
pub use open::open_asset_handler;
pub use search::search_handler;
pub use settings::{get_settings_handler, update_settings_handler};
pub use sync::sync_bucket_handler;
pub use transform::transform_handler;
pub use upload::upload_asset_handler;
