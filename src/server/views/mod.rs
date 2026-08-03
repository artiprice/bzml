//! # BZML Frontend View Subsystem
//!
//! Provides compilable HTML template rendering, embedded CSS design tokens,
//! interactive Canvas engines, and HTMX component partials for the BZML presentation layer.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod components;
pub mod index;
pub mod interactions;
pub mod lineage;
pub mod models;
pub mod script;
pub mod styles;

pub use components::{
    render_asset_card_component as render_asset_card_partial, render_asset_card_component,
    render_asset_grid_component as render_asset_grid_partial, render_asset_grid_component,
    render_header_component, render_selection_bar_component, render_sidebar_component,
    render_skeleton_grid_component, render_toolbar_component,
};
pub use index::render_index_page;
pub use interactions::get_extended_scripts;
pub use lineage::{render_lineage_graph_modal, render_lineage_record_card};
pub use models::render_model_manager_modal;
pub use script::get_global_scripts;
pub use styles::get_global_styles;
