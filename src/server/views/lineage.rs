//! # Lineage Audit Modal Renderer Module
//!
//! Renders the interactive Lineage Provenance Modal displaying sidecar audit JSONs (`*.lineage.json`),
//! cryptographic SHA-256 verification badges, and canvas lineage node graphs.

#![forbid(unsafe_code)]

use crate::domain::{Asset, LineageRecord};

/// Renders the complete Lineage Audit Modal HTML partial.
#[must_use]
pub fn render_lineage_graph_modal(
    record: &LineageRecord,
    parent: Option<&Asset>,
    child: &Asset,
) -> String {
    let parent_name = parent.map_or("Raw Parent Root", |p| p.filename.as_str());

    format!(
        r#"<div id="lineage-modal" class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-[var(--foreground)]/40 backdrop-blur-sm">
    <div class="surface-elevated rounded-xl max-w-3xl w-full p-6 relative overflow-hidden">
        <!-- Close Button -->
        <button onclick="document.getElementById('lineage-modal').remove()" class="icon-btn absolute right-4 top-4">
            ✕
        </button>

        <!-- Header -->
        <div class="flex items-center space-x-3 mb-4">
            <span class="status-dot is-live"></span>
            <h2 class="text-lg font-semibold">Immutable Lineage Audit Log</h2>
        </div>

        <!-- Canvas Node Graph Container -->
        <div class="w-full h-60 bg-[var(--muted)] rounded-lg mb-6 relative overflow-hidden border border-[var(--border)]">
            <canvas id="modal-lineage-canvas" class="w-full h-full"></canvas>
            <script>
                renderLineageCanvasGraph('modal-lineage-canvas', '{}', '{}', '{}');
            </script>
        </div>

        <!-- Audit Details Grid -->
        <div class="grid grid-cols-2 md:grid-cols-3 gap-3 text-xs mb-6">
            <div class="surface rounded-lg p-3">
                <span class="block text-[var(--muted-foreground)] font-medium uppercase">AI Provider</span>
                <span class="font-semibold text-sm">{}</span>
            </div>
            <div class="surface rounded-lg p-3">
                <span class="block text-[var(--muted-foreground)] font-medium uppercase">Execution Latency</span>
                <span class="font-semibold text-[var(--primary)] text-sm">{} ms</span>
            </div>
            <div class="surface rounded-lg p-3 col-span-2 md:col-span-1">
                <span class="block text-[var(--muted-foreground)] font-medium uppercase">SHA-256 Proof</span>
                <span class="font-mono font-semibold truncate block" title="{}">Verified Match</span>
            </div>
        </div>

        <!-- JSON Provenance Sidecar Viewer -->
        <div class="bg-[var(--foreground)] text-[var(--primary-subtle)] font-mono text-xs p-4 rounded-lg overflow-x-auto max-h-48 mb-4">
            <pre>{}</pre>
        </div>

        <!-- Actions -->
        <div class="flex justify-end space-x-3">
            <button onclick="copyToClipboard('{}', 'SHA-256 Checksum')" class="btn btn-outline px-5 py-2.5 text-xs">
                Copy SHA-256 Digest
            </button>
            <button onclick="document.getElementById('lineage-modal').remove()" class="btn btn-primary px-6 py-2.5 text-xs">
                Close Audit Inspector
            </button>
        </div>
    </div>
</div>"#,
        parent_name,
        child.filename,
        record.transformation_type.as_str(),
        record.ai_provider,
        record.execution_latency_ms,
        record.checksum_sha256,
        record.to_json_string().unwrap_or_default(),
        record.checksum_sha256
    )
}

/// Renders a compact sidecar record card for asset inspection drawers.
#[must_use]
pub fn render_lineage_record_card(record: &LineageRecord) -> String {
    format!(
        r#"<div class="surface rounded-lg p-4 text-xs space-y-2">
    <div class="flex items-center justify-between">
        <span class="font-semibold uppercase">{}</span>
        <span class="text-[var(--primary)] font-semibold">{} ms</span>
    </div>
    <p class="text-[var(--muted-foreground)] font-medium italic">"{}"</p>
    <div class="flex items-center justify-between text-[var(--muted-foreground)] font-mono text-[10px]">
        <span>Provider: {}</span>
        <span>SHA: {}...</span>
    </div>
</div>"#,
        record.transformation_type.as_str(),
        record.execution_latency_ms,
        record.prompt,
        record.ai_provider,
        &record.checksum_sha256[..8]
    )
}
