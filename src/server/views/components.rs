//! # Granular UI Component Partial Builders
//!
//! Generates individual HTML components: the sticky liquid-glass header, the left sidebar
//! (storage connections + FAQ), the functional library toolbar (search, kind filters, sort,
//! view mode), the floating batch-selection bar, and compact asset cards with multi-select and
//! delete affordances — all in the flat, bordered shadcn/ui visual language.

#![forbid(unsafe_code)]

use crate::domain::Asset;

/// Renders the sticky header with unified Model & API Registry button (⚙️).
#[must_use]
pub fn render_header_component() -> String {
    r##"<header id="site-header" class="sticky top-0 z-50 surface-header">
    <div class="px-5 py-3 flex items-center justify-between">
        <div class="flex items-center gap-3">
            <button id="sidebar-toggle-btn" type="button" class="icon-btn" aria-label="Toggle sidebar" onclick="toggleSidebar()">
                <svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4 6h16M4 12h16M4 18h16"/></svg>
            </button>
            <span class="font-semibold text-lg tracking-tight">BZML</span>
        </div>

        <div class="flex items-center gap-3">
            <div class="header-status-text flex items-center space-x-2 text-xs font-medium text-[var(--muted-foreground)]">
                <span class="status-dot is-live"></span>
                <span>Backblaze B2 Connected</span>
            </div>

            <!-- Prominent Cloud API Keys / Settings Button (🔑) -->
            <button id="cloud-api-keys-btn"
                    type="button" 
                    class="btn btn-outline text-xs px-3 py-1.5 flex items-center gap-1.5 shadow-xs hover:border-[var(--primary)] transition-all"
                    aria-label="Cloud API Keys"
                    title="Configure Cloud API Keys (OpenAI / Replicate)"
                    onclick="openSettingsModal()"
                    hx-get="/api/v1/settings"
                    hx-target="body"
                    hx-swap="beforeend"
                    hx-on:htmx:before-request="var m=document.getElementById('settings-modal'); if(m) { m.classList.remove('hidden'); return false; }">
                <svg class="w-3.5 h-3.5 text-[var(--primary)]" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M15 7a2 2 0 012 2m4 0a6 6 0 01-7.743 5.743L11 17H9v2H7v2H4a1 1 0 01-1-1v-2.586a1 1 0 01.293-.707l5.964-5.964A6 6 0 1121 9z"/></svg>
                <span class="font-medium">🔑 Cloud API Keys</span>
            </button>

            <!-- Unified Model & API Manager Button (⚙️) -->
            <button type="button" 
                    class="icon-btn"
                    aria-label="Model and API Settings"
                    title="Manage Local Models & Custom APIs"
                    hx-get="/api/v1/models"
                    hx-target="body"
                    hx-swap="beforeend"
                    hx-on:htmx:before-request="var m=document.getElementById('model-manager-modal'); if(m) m.remove();">
                <svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M10.325 4.317c.426-1.756 2.924-1.756 3.35 0a1.724 1.724 0 002.573 1.066c1.543-.94 3.31.826 2.37 2.37a1.724 1.724 0 001.065 2.572c1.756.426 1.756 2.924 0 3.35a1.724 1.724 0 00-1.066 2.573c.94 1.543-.826 3.31-2.37 2.37a1.724 1.724 0 00-2.572 1.065c-.426 1.756-2.924 1.756-3.35 0a1.724 1.724 0 00-2.573-1.066c-1.543.94-3.31-.826-2.37-2.37a1.724 1.724 0 00-1.065-2.572c-1.756-.426-1.756-2.924 0-3.35a1.724 1.724 0 001.066-2.573c-.94-1.543.826-3.31 2.37-2.37.996.608 2.296.07 2.572-1.065z"/><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M15 12a3 3 0 11-6 0 3 3 0 016 0z"/></svg>
            </button>

            <!-- Theme Toggle Button -->
            <button id="theme-toggle-btn" type="button" class="icon-btn" aria-label="Toggle color theme" onclick="toggleTheme()">
                <svg id="theme-icon-light" class="w-4 h-4 hidden" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 3v1m0 16v1m9-9h-1M4 12H3m15.364 6.364l-.707-.707M6.343 6.343l-.707-.707m12.728 0l-.707.707M6.343 17.657l-.707.707M16 12a4 4 0 11-8 0 4 4 0 018 0z"/></svg>
                <svg id="theme-icon-dark" class="w-4 h-4 hidden" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M20.354 15.354A9 9 0 018.646 3.646 9.003 9.003 0 0012 21a9.003 9.003 0 008.354-5.646z"/></svg>
            </button>
        </div>
    </div>
</header>
"##
        .to_string()
}

/// Renders the left sidebar: an independently scrollable storage connection switcher, and an
/// FAQ accordion pinned to the bottom (with its own scroll and a collapse toggle) so a very
/// long connections list can never push the FAQ off-screen or fight it for space.
#[must_use]
pub fn render_sidebar_component() -> String {
    r##"<aside class="sidebar">
    <div class="sidebar-connections">
        <div class="sidebar-section flex items-center justify-between">
            <span>Connections</span>
            <span id="connection-status-badge" class="conn-badge conn-offline">Not connected</span>
        </div>
        <div id="connection-list" class="sidebar-connections-scroll space-y-1"></div>
        <div class="px-3 py-3 border-t border-[var(--border)]">
            <button type="button" class="btn btn-outline w-full text-xs py-2" onclick="addConnection()">
                <svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 4v16m8-8H4"/></svg>
                <span>Add Connection</span>
            </button>
            <p class="text-[10px] text-[var(--muted-foreground)] mt-2 leading-relaxed">
                Connect directly to a Backblaze B2 bucket by entering its credentials — no
                <code>.env</code> file required. The connection applies immediately to the running
                server and is shared by the library and the generation engine.
            </p>
        </div>
    </div>

    <div class="sidebar-faq" id="sidebar-faq">
        <div class="sidebar-faq-header sidebar-section">
            <span>FAQ</span>
            <button type="button" class="faq-toggle-btn icon-btn" style="width:1.5rem;height:1.5rem;" aria-label="Hide FAQ" onclick="toggleFaqSection()">
                <svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M19 9l-7 7-7-7"/></svg>
            </button>
        </div>
        <div class="sidebar-faq-scroll" id="faq-list">
            <div class="faq-item" data-faq>
                <button type="button" class="faq-trigger" onclick="toggleFaq(this)">
                    <span>Is this an official Backblaze product?</span>
                    <svg class="faq-chevron w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M19 9l-7 7-7-7"/></svg>
                </button>
                <div class="faq-panel"><div class="faq-panel-inner"><p>
                    No. BZML is an independent, third-party project — it is not affiliated
                    with, endorsed by, or sponsored by Backblaze, Inc. It uses the Backblaze B2
                    object storage service (via its S3-compatible API) as a storage backend,
                    the same way it could point at any other S3-compatible provider.
                </p></div></div>
            </div>
            <div class="faq-item" data-faq>
                <button type="button" class="faq-trigger" onclick="toggleFaq(this)">
                    <span>What is a B2 Key ID?</span>
                    <svg class="faq-chevron w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M19 9l-7 7-7-7"/></svg>
                </button>
                <div class="faq-panel"><div class="faq-panel-inner"><p>
                    The public identifier half of a Backblaze B2 application key. It's paired
                    with a secret <code>Application Key</code> to authenticate S3-compatible API
                    requests. Both live in the server's environment configuration and are never
                    sent to the browser.
                </p></div></div>
            </div>
            <div class="faq-item" data-faq>
                <button type="button" class="faq-trigger" onclick="toggleFaq(this)">
                    <span>What is an Application Key?</span>
                    <svg class="faq-chevron w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M19 9l-7 7-7-7"/></svg>
                </button>
                <div class="faq-panel"><div class="faq-panel-inner"><p>
                    The secret credential paired with a Key ID, granting read/write access to a
                    bucket. Configured once via <code>B2_APPLICATION_KEY</code> in the server's
                    <code>.env</code> file — treat it like a password and never paste it into
                    this UI or a lineage record.
                </p></div></div>
            </div>
            <div class="faq-item" data-faq>
                <button type="button" class="faq-trigger" onclick="toggleFaq(this)">
                    <span>What is a Bucket?</span>
                    <svg class="faq-chevron w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M19 9l-7 7-7-7"/></svg>
                </button>
                <div class="faq-panel"><div class="faq-panel-inner"><p>
                    The named storage container in B2 holding your assets and their
                    <code>*.lineage.json</code> provenance sidecars. Set via
                    <code>B2_BUCKET_NAME</code>.
                </p></div></div>
            </div>
            <div class="faq-item" data-faq>
                <button type="button" class="faq-trigger" onclick="toggleFaq(this)">
                    <span>What are Endpoint &amp; Region?</span>
                    <svg class="faq-chevron w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M19 9l-7 7-7-7"/></svg>
                </button>
                <div class="faq-panel"><div class="faq-panel-inner"><p>
                    The specific B2 datacenter your bucket lives in (e.g.
                    <code>eu-central-003</code>) and its API host
                    (<code>s3.eu-central-003.backblazeb2.com</code>) — these determine where
                    requests are routed.
                </p></div></div>
            </div>
            <div class="faq-item" data-faq>
                <button type="button" class="faq-trigger" onclick="toggleFaq(this)">
                    <span>How is my data cached?</span>
                    <svg class="faq-chevron w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M19 9l-7 7-7-7"/></svg>
                </button>
                <div class="faq-panel"><div class="faq-panel-inner"><p>
                    Asset metadata is served from an in-memory L1 cache (sub-millisecond),
                    backed by an L2 on-disk LSM-tree for persistence across restarts. The actual
                    media bytes live in Backblaze B2 itself.
                </p></div></div>
            </div>
            <div class="faq-item" data-faq>
                <button type="button" class="faq-trigger" onclick="toggleFaq(this)">
                    <span>Deleting an asset — what happens?</span>
                    <svg class="faq-chevron w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M19 9l-7 7-7-7"/></svg>
                </button>
                <div class="faq-panel"><div class="faq-panel-inner"><p>
                    Removes the entry from both cache tiers immediately (what you see in the
                    library), then best-effort deletes the underlying B2 object. This cannot be
                    undone.
                </p></div></div>
            </div>
        </div>
    </div>
</aside>"##
        .to_string()
}

/// Renders the primary library toolbar: search, kind filter tabs, sort, view mode, select-all.
#[must_use]
pub fn render_toolbar_component() -> String {
    r##"<section class="surface rounded-xl p-4 md:p-5 mb-6">
    <div class="flex flex-col lg:flex-row lg:items-center lg:justify-between gap-3 mb-4">
        <div>
            <h1 class="text-xl font-semibold tracking-tight">Media Library</h1>
            <p class="text-xs font-medium text-[var(--muted-foreground)] uppercase tracking-wider mt-0.5">Backblaze B2 Archive</p>
        </div>

        <form hx-post="/api/v1/search"
              hx-target="#asset-grid"
              hx-swap="innerHTML swap:120ms"
              hx-trigger="keyup changed delay:200ms from:#search-input, submit, load"
              class="relative w-full lg:w-96">
            <input id="search-input"
                   type="text"
                   name="query"
                   placeholder="Search by filename, key, or format..."
                   autocomplete="off"
                   class="field w-full pl-4 pr-11 py-2.5 rounded-lg text-sm">
            <button type="submit" class="absolute right-1.5 top-1.5 bottom-1.5 w-8 rounded-md flex items-center justify-center text-[var(--muted-foreground)] hover:text-[var(--foreground)] transition-colors" aria-label="Search">
                <svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2.5" d="M21 21l-6-6m2-5a7 7 0 11-14 0 7 7 0 0114 0z"/></svg>
            </button>
        </form>
    </div>

    <div class="flex flex-wrap items-center justify-between gap-3">
        <div class="flex flex-wrap items-center gap-3">
            <div class="tab-list">
                <button type="button" class="tab-trigger is-active" data-kind="all">All</button>
                <button type="button" class="tab-trigger" data-kind="image">Images</button>
                <button type="button" class="tab-trigger" data-kind="video">Video</button>
                <button type="button" class="tab-trigger" data-kind="audio">Audio</button>
                <button type="button" class="tab-trigger" data-kind="document">Documents</button>
            </div>

            <label class="flex items-center gap-2 pl-3 border-l border-[var(--border)] text-xs font-medium text-[var(--muted-foreground)] cursor-pointer select-none">
                <span class="checkbox">
                    <input id="select-all-toggle" type="checkbox" onchange="toggleSelectAll(this)">
                    <span class="checkbox-mark"></span>
                </span>
                Select all
            </label>
        </div>

        <div class="flex items-center gap-2">
            <button id="generate-btn" type="button" class="btn btn-primary text-xs px-3 py-1.5" onclick="openGenerateModal()" title="Generate a new asset from a prompt">
                <svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M5 3v4M3 5h4M6 17v4m-2-2h4m5-16l2.286 6.857L21 12l-5.714 2.143L13 21l-2.286-6.857L5 12l5.714-2.143L13 3z"/></svg>
                <span>Generate</span>
            </button>

            <button id="upload-btn" type="button" class="btn btn-outline text-xs px-3 py-1.5" onclick="triggerUploadPicker()" title="Upload files to your bucket">
                <svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4 16v1a3 3 0 003 3h10a3 3 0 003-3v-1m-4-8l-4-4m0 0L7 8m4-4v12"/></svg>
                <span>Upload</span>
            </button>

            <button id="sync-bucket-btn" type="button" class="btn btn-outline text-xs px-3 py-1.5" onclick="syncFromBucket()" title="Scan the B2 bucket for objects not yet in the library">
                <svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4 4v5h.582m15.356 2A8.001 8.001 0 004.582 9m0 0H9m11 11v-5h-.581m0 0a8.003 8.003 0 01-15.357-2m15.357 2H15"/></svg>
                <span>Sync from B2</span>
            </button>

            <select id="sort-select" class="field text-xs font-medium px-2.5 py-1.5 rounded-md">
                <option value="name">Sort: Name</option>
                <option value="newest">Sort: Newest</option>
                <option value="size">Sort: Largest</option>
            </select>

            <div class="flex items-center gap-1 p-1 rounded-md bg-[var(--muted)]">
                <button type="button" class="view-toggle-btn icon-btn is-active" data-view="grid" aria-label="Grid view">
                    <svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4 4h7v7H4V4zm9 0h7v7h-7V4zM4 13h7v7H4v-7zm9 0h7v7h-7v-7z"/></svg>
                </button>
                <button type="button" class="view-toggle-btn icon-btn" data-view="list" aria-label="List view">
                    <svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4 6h16M4 12h16M4 18h16"/></svg>
                </button>
            </div>
        </div>
    </div>
</section>"##
        .to_string()
}

/// Renders the floating batch-selection action bar (hidden until an asset is selected).
#[must_use]
pub fn render_selection_bar_component() -> String {
    r##"<div id="selection-bar" class="selection-bar">
    <div class="surface-elevated rounded-full pl-1.5 pr-2.5 py-1.5 flex items-center gap-2">
        <span id="selection-badge" class="w-7 h-7 rounded-full flex items-center justify-center text-xs font-semibold flex-none" style="background: var(--primary); color: var(--primary-foreground);">0</span>
        <span id="selection-count" class="text-sm font-medium whitespace-nowrap flex-none">0 selected</span>

        <select id="batch-transformation" class="field flex-1 min-w-0 text-xs px-3 py-2 rounded-full">
            <option value="outpainting_16x9">Outpainting (16:9)</option>
            <option value="outpainting_9x16">Outpainting (9:16)</option>
            <option value="video_teaser_5s">Video Teaser (5s)</option>
            <option value="audio_voiceover">AI Voiceover</option>
            <option value="background_removal">Background Isolation</option>
        </select>

        <button id="batch-apply-btn" type="button" onclick="submitBatchTransform()" class="btn btn-primary px-4 py-2 text-xs whitespace-nowrap flex-none">Apply to Selection</button>
        <button id="batch-delete-btn" type="button" onclick="submitBatchDelete()" class="btn btn-destructive px-3 py-2 text-xs whitespace-nowrap flex-none" aria-label="Delete selected">
            <svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M19 7l-.867 12.142A2 2 0 0116.138 21H7.862a2 2 0 01-1.995-1.858L5 7m5 4v6m4-6v6M9 7V4a1 1 0 011-1h4a1 1 0 011 1v3M4 7h16"/></svg>
        </button>
        <button type="button" onclick="clearSelection()" class="btn btn-ghost px-3 py-2 text-xs whitespace-nowrap flex-none">Clear</button>
    </div>
</div>"##
        .to_string()
}

/// Renders a shimmering skeleton placeholder grid shown before the initial library load resolves.
#[must_use]
pub fn render_skeleton_grid_component() -> String {
    let skeleton_card = r##"<div class="surface rounded-lg p-4 flex flex-col justify-between">
        <div>
            <div class="flex items-center justify-between mb-3">
                <span class="shimmer-bg rounded-full h-4 w-14"></span>
                <span class="shimmer-bg rounded-full h-3 w-10"></span>
            </div>
            <div class="shimmer-bg w-full h-28 rounded-md mb-3"></div>
            <div class="shimmer-bg rounded-full h-3 w-3/4 mb-2"></div>
            <div class="shimmer-bg rounded-full h-3 w-1/2 mb-3"></div>
        </div>
        <div class="shimmer-bg rounded-md h-8 w-full"></div>
    </div>"##;

    skeleton_card.repeat(6)
}

/// Renders the HTML partial grid of asset cards.
#[must_use]
pub fn render_asset_grid_component(assets: &[Asset]) -> String {
    if assets.is_empty() {
        return r##"<div class="col-span-full surface rounded-lg p-10 text-center">
            <svg class="w-10 h-10 mx-auto text-[var(--muted-foreground)] mb-3" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M19 11H5m14 0a2 2 0 012 2v6a2 2 0 01-2 2H5a2 2 0 01-2-2v-6a2 2 0 012-2m14 0V9a2 2 0 00-2-2M5 11V9a2 2 0 012-2m0 0V5a2 2 0 012-2h6a2 2 0 012 2v2M7 7h10"/></svg>
            <h3 class="text-base font-semibold mb-1">No Assets Match Your Search</h3>
            <p class="text-xs text-[var(--muted-foreground)]">Try a different filename, key, or format keyword.</p>
        </div>"##
            .to_string();
    }

    assets.iter().map(render_asset_card_component).collect()
}

/// Renders an individual asset card with dynamic Image/Video previews.
#[must_use]
pub fn render_asset_card_component(asset: &Asset) -> String {
    let size_kb = asset.metadata.content_length_bytes / 1024;

    // Dynamically generate the visual preview content based on asset kind.
    // The `<img src="/api/v1/assets/open/...">` utilizes our server's redirect to automatically fetch
    // a secure, time-limited presigned B2 URL to display the private image directly in the UI.
    let thumbnail_content = match asset.kind {
        crate::domain::AssetKind::Image => format!(
            r#"<img src="/api/v1/assets/open/{b2_key}" loading="lazy" alt="{filename}" class="w-full h-full object-cover" />"#,
            b2_key = asset.b2_key,
            filename = asset.filename.replace('"', "&quot;")
        ),
        crate::domain::AssetKind::Video => format!(
            r#"<video src="/api/v1/assets/open/{b2_key}" preload="metadata" muted loop onmouseover="this.play()" onmouseout="this.pause()" class="w-full h-full object-cover"></video>
            <div class="absolute inset-0 flex items-center justify-center pointer-events-none">
                <svg class="w-10 h-10 text-white drop-shadow-md opacity-80" fill="currentColor" viewBox="0 0 24 24"><path d="M8 5v14l11-7z"/></svg>
            </div>"#,
            b2_key = asset.b2_key
        ),
        crate::domain::AssetKind::Audio => r#"<svg class="w-8 h-8 text-[var(--muted-foreground)]" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M9 19V6l12-3v13M9 19c0 1.105-1.343 2-3 2s-3-.895-3-2 1.343-2 3-2 3 .895 3 2zm12-3c0 1.105-1.343 2-3 2s-3-.895-3-2 1.343-2 3-2 3 .895 3 2zM9 10l12-3"/></svg>"#.to_string(),
        _ => r#"<svg class="w-8 h-8 text-[var(--muted-foreground)]" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M7 21h10a2 2 0 002-2V9.414a1 1 0 00-.293-.707l-5.414-5.414A1 1 0 0012.586 3H7a2 2 0 00-2 2v14a2 2 0 002 2z"/></svg>"#.to_string(),
    };

    format!(
        r##"<div class="asset-card surface-card rounded-lg p-4 flex flex-col justify-between"
     id="asset-card-{id}"
     data-asset-id="{id}"
     data-kind="{kind}"
     data-filename="{filename}"
     data-size="{size_bytes}"
     data-created="{created}"
     data-b2-key="{b2_key}">
    <div class="asset-card-body">
        <label class="checkbox select-check-list" title="Select">
            <input type="checkbox" onchange="toggleCardSelection(this, this.closest('.asset-card').dataset.assetId)">
            <span class="checkbox-mark"></span>
        </label>

        <div class="asset-card-meta flex items-center justify-between mb-3">
            <span class="badge">{kind}</span>
            <span class="asset-size text-xs font-mono font-medium text-[var(--muted-foreground)]">{size_kb} KB</span>
        </div>

        <div class="asset-thumb relative w-full h-28 rounded-md mb-3 flex items-center justify-center overflow-hidden bg-[var(--muted)]">
            <label class="select-check" title="Select">
                <input type="checkbox" onchange="toggleCardSelection(this, this.closest('.asset-card').dataset.assetId)">
                <span class="select-check-mark"></span>
            </label>
            <button type="button" class="delete-check" aria-label="Delete asset" title="Delete"
                    hx-delete="/api/v1/assets/{b2_key}"
                    hx-target="closest .asset-card"
                    hx-swap="delete swap:150ms"
                    hx-confirm="Delete this asset? This cannot be undone.">
                <svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M19 7l-.867 12.142A2 2 0 0116.138 21H7.862a2 2 0 01-1.995-1.858L5 7m5 4v6m4-6v6M9 7V4a1 1 0 011-1h4a1 1 0 011 1v3M4 7h16"/></svg>
            </button>
            <button type="button" class="copy-check" aria-label="Copy B2 key" title="Copy B2 key"
                    data-b2-key="{b2_key}" onclick="copyToClipboard(this.dataset.b2Key, 'B2 Key')">
                <svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M8 16H6a2 2 0 01-2-2V6a2 2 0 012-2h8a2 2 0 012 2v2m-6 12h8a2 2 0 002-2v-8a2 2 0 00-2-2h-8a2 2 0 00-2 2v8a2 2 0 002 2z"/></svg>
            </button>
            <button type="button" class="open-check" aria-label="Open asset" title="Open"
                    onclick="const c=this.closest('.asset-card'); openViewer(c.dataset.b2Key, c.dataset.kind, c.dataset.filename)">
                <svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M10 6H6a2 2 0 00-2 2v10a2 2 0 002 2h10a2 2 0 002-2v-4M14 4h6m0 0v6m0-6L10 14"/></svg>
            </button>
            <button type="button" class="open-check" aria-label="Properties &amp; lineage" title="Properties"
                    onclick="const c=this.closest('.asset-card'); openLineage(encodeURI(c.dataset.b2Key))">
                <svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M13 16h-1v-4h-1m1-4h.01M21 12a9 9 0 11-18 0 9 9 0 0118 0z"/></svg>
            </button>
            
            <!-- Dynamic Image / Video Preview -->
            {thumbnail_content}
        </div>

        <div class="asset-card-text min-w-0 mb-3">
            <h3 class="font-semibold text-sm truncate mb-0.5" title="{filename}">{filename}</h3>
            <p class="text-xs text-[var(--muted-foreground)] font-mono truncate">ID: {id}</p>
        </div>
    </div>

    <div class="list-actions" onmousedown="event.stopPropagation()">
        <button type="button" class="icon-btn" aria-label="Open asset" title="Open"
                onclick="const c=this.closest('.asset-card'); openViewer(c.dataset.b2Key, c.dataset.kind, c.dataset.filename)">
            <svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M10 6H6a2 2 0 00-2 2v10a2 2 0 002 2h10a2 2 0 002-2v-4M14 4h6m0 0v6m0-6L10 14"/></svg>
        </button>
        <button type="button" class="icon-btn" aria-label="Properties &amp; lineage" title="Properties"
                onclick="const c=this.closest('.asset-card'); openLineage(encodeURI(c.dataset.b2Key))">
            <svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M13 16h-1v-4h-1m1-4h.01M21 12a9 9 0 11-18 0 9 9 0 0118 0z"/></svg>
        </button>
        <button type="button" class="icon-btn" aria-label="Copy B2 key" title="Copy B2 key"
                data-b2-key="{b2_key}" onclick="copyToClipboard(this.dataset.b2Key, 'B2 Key')">
            <svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M8 16H6a2 2 0 01-2-2V6a2 2 0 012-2h8a2 2 0 012 2v2m-6 12h8a2 2 0 002-2v-8a2 2 0 00-2-2h-8a2 2 0 00-2 2v8a2 2 0 002 2z"/></svg>
        </button>
        <button type="button" class="icon-btn is-destructive" aria-label="Delete asset" title="Delete"
                hx-delete="/api/v1/assets/{b2_key}"
                hx-target="closest .asset-card"
                hx-swap="delete swap:150ms"
                hx-confirm="Delete this asset? This cannot be undone.">
            <svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M19 7l-.867 12.142A2 2 0 0116.138 21H7.862a2 2 0 01-1.995-1.858L5 7m5 4v6m4-6v6M9 7V4a1 1 0 011-1h4a1 1 0 011 1v3M4 7h16"/></svg>
        </button>
    </div>

    <form hx-post="/api/v1/transform"
          hx-target="closest .asset-card"
          hx-swap="outerHTML swap:150ms"
          class="space-y-2 mt-1 pt-3 border-t border-[var(--border)]">
        <input type="hidden" name="asset_id" value="{id}">
        <input type="hidden" name="prompt" value="Expand media bounds to widescreen 16:9 ratio">

        <select name="transformation" class="field w-full text-xs px-3 py-2 rounded-md">
            <option value="outpainting_16x9">Generative Outpainting (16:9)</option>
            <option value="outpainting_9x16">Generative Outpainting (9:16)</option>
            <option value="video_teaser_5s">Video Teaser (5s)</option>
            <option value="audio_voiceover">AI Voiceover</option>
            <option value="background_removal">Background Isolation</option>
        </select>

        <select name="model_id" class="field w-full text-xs px-3 py-2 rounded-md bzml-model-select">
            <option value="">Default model (built-in engine)</option>
        </select>

        <button type="submit" class="btn btn-primary w-full py-2 px-4 text-xs tracking-wide">
            <svg class="w-3.5 h-3.5" fill="currentColor" viewBox="0 0 24 24"><path d="M12 2a10 10 0 1010 10A10 10 0 0012 2zm-2 14.5v-9l6 4.5z"/></svg>
            <span>Generate Variation</span>
        </button>
    </form>
</div>"##,
        id = asset.id.as_str(),
        kind = asset.kind.as_str(),
        filename = asset.filename,
        size_bytes = asset.metadata.content_length_bytes,
        created = asset.created_at_unix_timestamp,
        size_kb = size_kb,
        b2_key = asset.b2_key,
        thumbnail_content = thumbnail_content,
    )
}
