//! # Extended Interaction Scripts (modals, connection, upload, viewer, lineage, splash)
//!
//! A second, self-contained JavaScript bundle appended after the core script. It replaces every
//! native `alert`/`confirm`/`prompt` with in-app modal dialogs, wires the real runtime bucket
//! connection form, drag-and-drop uploads, an in-UI multi-format asset viewer, provenance/lineage
//! inspection, and the animated boot/splash screen ported from the standalone canvas app.

#![forbid(unsafe_code)]

/// Returns the extended interaction JavaScript (concatenated after [`super::script::get_global_scripts`]).
#[must_use]
pub fn get_extended_scripts() -> String {
    // Split into focused chunks to stay well under literal-size limits and keep concerns separated.
    let mut js = String::new();
    js.push_str(MODAL_SYSTEM_JS);
    js.push_str(CONNECTION_JS);
    js.push_str(UPLOAD_JS);
    js.push_str(GENERATE_JS);
    js.push_str(VIEWER_JS);
    js.push_str(LINEAGE_JS);
    js.push_str(SPLASH_JS);
    js
}

/// Generic modal + confirm + input dialogs that replace native `alert`/`confirm`/`prompt`.
const MODAL_SYSTEM_JS: &str = r#"
/* ============================ UI MODAL SYSTEM ============================ */
/* Replaces window.alert / confirm / prompt with accessible in-app dialogs. */

function ensureModalRoot() {
    let root = document.getElementById('bzml-modal-root');
    if (!root) {
        root = document.createElement('div');
        root.id = 'bzml-modal-root';
        document.body.appendChild(root);
    }
    return root;
}

function closeModal() {
    const root = document.getElementById('bzml-modal-root');
    if (root) root.innerHTML = '';
    document.removeEventListener('keydown', modalKeyHandler);
}

function modalKeyHandler(e) {
    if (e.key === 'Escape') closeModal();
}

/* Base overlay wrapper. `inner` is trusted HTML built by callers below. */
function openModalShell(inner, opts) {
    opts = opts || {};
    const root = ensureModalRoot();
    const overlay = document.createElement('div');
    overlay.className = 'bzml-modal-overlay';
    overlay.addEventListener('click', (e) => { if (e.target === overlay && opts.dismissible !== false) closeModal(); });
    overlay.innerHTML = '<div class="bzml-modal-card" role="dialog" aria-modal="true">' + inner + '</div>';
    root.innerHTML = '';
    root.appendChild(overlay);
    document.addEventListener('keydown', modalKeyHandler);
    return overlay;
}

/* Informational alert replacement. Returns a Promise that resolves when dismissed. */
function showAlertModal(message, title) {
    return new Promise((resolve) => {
        openModalShell(
            '<h3 class="bzml-modal-title">' + (title || 'Notice') + '</h3>' +
            '<p class="bzml-modal-body">' + escapeHtml(message) + '</p>' +
            '<div class="bzml-modal-actions">' +
            '<button type="button" class="btn btn-primary" id="bzml-modal-ok" aria-label="Acknowledge notice">OK</button></div>'
        );
        document.getElementById('bzml-modal-ok').addEventListener('click', () => { closeModal(); resolve(true); });
    });
}

/* Confirm replacement. Resolves true (confirmed) / false (cancelled). */
function showConfirmModal(message, opts) {
    opts = opts || {};
    return new Promise((resolve) => {
        openModalShell(
            '<h3 class="bzml-modal-title">' + (opts.title || 'Please confirm') + '</h3>' +
            '<p class="bzml-modal-body">' + escapeHtml(message) + '</p>' +
            '<div class="bzml-modal-actions">' +
            '<button type="button" class="btn btn-ghost" id="bzml-modal-cancel" aria-label="Cancel action">' + (opts.cancelLabel || 'Cancel') + '</button>' +
            '<button type="button" class="' + (opts.danger ? 'btn-danger' : 'btn-primary') + '" id="bzml-modal-confirm" aria-label="Confirm action">' +
            (opts.confirmLabel || 'Confirm') + '</button></div>'
        );
        document.getElementById('bzml-modal-cancel').addEventListener('click', () => { closeModal(); resolve(false); });
        document.getElementById('bzml-modal-confirm').addEventListener('click', () => { closeModal(); resolve(true); });
    });
}

/* Prompt replacement supporting one or more labelled fields.
   `fields`: [{name, label, type, placeholder, value, required}]. Resolves an object or null. */
function showFormModal(title, fields, opts) {
    opts = opts || {};
    return new Promise((resolve) => {
        const rows = fields.map((f) => {
            const id = 'bzml-field-' + f.name;
            const val = f.value != null ? String(f.value).replace(/"/g, '&quot;') : '';
            return '<label class="bzml-field-label" for="' + id + '">' + escapeHtml(f.label) + '</label>' +
                '<input class="bzml-field-input" id="' + id + '" name="' + f.name + '" type="' + (f.type || 'text') + '" ' +
                'placeholder="' + (f.placeholder ? escapeHtml(f.placeholder) : '') + '" value="' + val + '" ' +
                (f.required ? 'required' : '') + '>';
        }).join('');

        openModalShell(
            '<h3 class="bzml-modal-title">' + escapeHtml(title) + '</h3>' +
            '<div class="bzml-form-grid">' + rows + '</div>' +
            '<div id="bzml-form-status" class="bzml-form-status"></div>' +
            '<div class="bzml-modal-actions">' +
            '<button type="button" class="btn btn-ghost" id="bzml-modal-cancel" aria-label="Cancel dialog">Cancel</button>' +
            '<button type="button" class="btn btn-primary" id="bzml-modal-submit" aria-label="Submit form">' + (opts.submitLabel || 'Save') + '</button></div>'
        );

        const collect = () => {
            const out = {};
            let ok = true;
            fields.forEach((f) => {
                const el = document.getElementById('bzml-field-' + f.name);
                out[f.name] = el ? el.value.trim() : '';
                if (f.required && !out[f.name]) ok = false;
            });
            return ok ? out : null;
        };

        document.getElementById('bzml-modal-cancel').addEventListener('click', () => { closeModal(); resolve(null); });
        document.getElementById('bzml-modal-submit').addEventListener('click', () => {
            const data = collect();
            if (!data) {
                const s = document.getElementById('bzml-form-status');
                if (s) s.textContent = 'Please fill in all required fields.';
                return;
            }
            closeModal();
            resolve(data);
        });
    });
}

/* Minimal HTML escaper for user-supplied strings rendered into modals. */
function escapeHtml(str) {
    return String(str)
        .replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')
        .replace(/"/g, '&quot;').replace(/'/g, '&#39;');
}

/* Route HTMX's hx-confirm through the in-app modal instead of window.confirm. */
document.addEventListener('htmx:confirm', function (evt) {
    // Only intercept elements that opted in via hx-confirm.
    const question = evt.detail.question;
    if (!question) return;
    evt.preventDefault();
    showConfirmModal(question, { title: 'Please confirm', danger: true, confirmLabel: 'Delete' })
        .then((ok) => { if (ok) evt.detail.issueRequest(true); });
});
"#;

/// Real runtime bucket connection via `/api/v1/connection`, replacing the localStorage prompts.
const CONNECTION_JS: &str = r#"
/* ============================ BUCKET CONNECTIONS (multi) ============================ */
/* The engine holds several live B2 connections at once (see /api/v1/connections). This UI lets you
   add buckets, switch the active one, and disconnect individual connections — all live. */

async function addConnection() {
    const data = await showFormModal('Connect to a Backblaze B2 bucket', [
        { name: 'bucket_name', label: 'Bucket name', placeholder: 'my-media-bucket', required: true },
        { name: 'key_id', label: 'Key ID', placeholder: 'B2 application key ID', required: true },
        { name: 'application_key', label: 'Application key', type: 'password', placeholder: 'B2 application key', required: true },
        { name: 'endpoint_url', label: 'Endpoint (optional)', placeholder: 's3.eu-central-003.backblazeb2.com' },
        { name: 'region', label: 'Region (optional)', placeholder: 'eu-central-003' },
    ], { submitLabel: 'Connect' });
    if (!data) return;

    showToast('Connecting to bucket "' + data.bucket_name + '"...');
    try {
        const body = new URLSearchParams(data).toString();
        const res = await fetch('/api/v1/connection', {
            method: 'POST',
            headers: { 'Content-Type': 'application/x-www-form-urlencoded' },
            body,
        });
        const html = await res.text();
        const failed = /bg-red-900/.test(html);
        if (failed) {
            showToast('Connection failed. Check the credentials and try again.', 'error');
            await showAlertModal(stripTags(html), 'Connection failed');
        } else {
            showToast('Connected to "' + data.bucket_name + '" (now active). Syncing library...');
            await renderConnections();
            await refreshConnectionBadge();
            if (typeof syncFromBucket === "function") syncFromBucket();
        }
    } catch (err) {
        showToast('Connection error: ' + err.message, 'error');
    }
}

/* Renders the list of all live connections into #connection-list, with active highlight,
   a "switch" action on inactive ones, and a disconnect button. Overrides the legacy
   localStorage-based renderer. */
async function renderConnections() {
    const list = document.getElementById('connection-list');
    if (!list) return;
    let connections = [];
    try {
        const res = await fetch('/api/v1/connections');
        connections = await res.json();
    } catch (e) {
        list.innerHTML = '<div class="text-[10px] text-[var(--muted-foreground)] px-1 py-2">Could not load connections.</div>';
        return;
    }

    if (!connections.length) {
        list.innerHTML = '<div class="text-[10px] text-[var(--muted-foreground)] px-1 py-2">No buckets connected. Click “Add Connection”.</div>';
        return;
    }

    list.innerHTML = connections.map(function (c) {
        var activeCls = c.active ? 'conn-item conn-item-active' : 'conn-item';
        var dot = c.active ? '<span class="conn-item-dot conn-item-dot-on"></span>' : '<span class="conn-item-dot"></span>';
        var switchBtn = c.active
            ? '<span class="conn-item-badge">active</span>'
            : '<button class="conn-item-btn" onclick="switchConnection(\'' + c.id + '\')" title="Make active">Switch</button>';
        return '<div class="' + activeCls + '">' +
            '<div class="conn-item-main" onclick="switchConnection(\'' + c.id + '\')">' +
            dot + '<span class="conn-item-name" title="' + escapeHtml(c.bucket_name) + '">' + escapeHtml(c.bucket_name) + '</span></div>' +
            '<div class="conn-item-actions">' + switchBtn +
            '<button class="conn-item-btn conn-item-btn-danger" onclick="disconnectConnection(\'' + c.id + '\', \'' + escapeHtml(c.bucket_name) + '\')" title="Disconnect">&#10005;</button>' +
            '</div></div>';
    }).join('');
}

async function switchConnection(id) {
    try {
        const res = await fetch('/api/v1/connections/' + id + '/activate', { method: 'POST' });
        if (!res.ok) { showToast('Could not switch connection.', 'error'); return; }
        const info = await res.json();
        showToast('Switched to "' + (info.bucket || id) + '". Reloading library...');
        await renderConnections();
        await refreshConnectionBadge();
        if (typeof syncFromBucket === "function") syncFromBucket();
    } catch (e) {
        showToast('Switch error: ' + e.message, 'error');
    }
}

async function disconnectConnection(id, name) {
    const ok = await showConfirmModal('Disconnect from "' + name + '"? Other connections stay active.', {
        title: 'Disconnect', danger: true, confirmLabel: 'Disconnect'
    });
    if (!ok) return;
    try {
        const res = await fetch('/api/v1/connections/' + id, { method: 'DELETE' });
        if (!res.ok) { showToast('Could not disconnect.', 'error'); return; }
        const info = await res.json();
        showToast('Disconnected "' + name + '".' + (info.remaining ? ' ' + info.remaining + ' remaining.' : ''));
        await renderConnections();
        await refreshConnectionBadge();
    } catch (e) {
        showToast('Disconnect error: ' + e.message, 'error');
    }
}

async function refreshConnectionBadge() {
    try {
        const res = await fetch('/api/v1/connection/status');
        const status = await res.json();
        const badge = document.getElementById('connection-status-badge');
        if (badge) {
            if (status.connected) {
                var extra = status.count > 1 ? (' (+' + (status.count - 1) + ')') : '';
                badge.textContent = status.bucket + extra;
                badge.className = 'conn-badge conn-online';
            } else {
                badge.textContent = 'Not connected';
                badge.className = 'conn-badge conn-offline';
            }
        }
    } catch (e) { /* status endpoint unavailable */ }
}

function stripTags(html) {
    const tmp = document.createElement('div');
    tmp.innerHTML = html;
    return (tmp.textContent || tmp.innerText || '').trim();
}
"#;

/// Drag-and-drop + button uploads via `/api/v1/upload`.
const UPLOAD_JS: &str = r#"
/* ============================ UPLOAD ============================ */

function triggerUploadPicker() {
    let input = document.getElementById('bzml-upload-input');
    if (!input) {
        input = document.createElement('input');
        input.type = 'file';
        input.id = 'bzml-upload-input';
        input.multiple = true;
        input.style.display = 'none';
        input.addEventListener('change', () => {
            if (input.files && input.files.length) uploadFiles(input.files);
            input.value = '';
        });
        document.body.appendChild(input);
    }
    input.click();
}

async function uploadFiles(fileList) {
    const files = Array.from(fileList);
    if (!files.length) return;

    const form = new FormData();
    files.forEach((f) => form.append('file', f, f.name));

    showToast('Uploading ' + files.length + ' file' + (files.length === 1 ? '' : 's') + '...');
    try {
        const res = await fetch('/api/v1/upload', { method: 'POST', body: form });
        if (!res.ok) {
            const msg = await res.text();
            showToast('Upload failed: ' + msg, 'error');
            return;
        }
        const cardsHtml = await res.text();
        const grid = document.getElementById('asset-grid');
        if (grid && cardsHtml.trim()) {
            grid.insertAdjacentHTML('afterbegin', cardsHtml);
            if (window.htmx) window.htmx.process(grid);
        }
        if (typeof refreshGridState === 'function') refreshGridState();
        showToast('Uploaded ' + files.length + ' file' + (files.length === 1 ? '' : 's') + '.');
    } catch (err) {
        showToast('Upload error: ' + err.message, 'error');
    }
}

/* Whole-window drag-and-drop overlay. */
function initDropZone() {
    let dragDepth = 0;
    const overlay = document.createElement('div');
    overlay.id = 'bzml-drop-overlay';
    overlay.innerHTML = '<div class="bzml-drop-inner"><div class="bzml-drop-icon">&#8681;</div>' +
        '<div>Drop files to upload to your bucket</div></div>';
    document.body.appendChild(overlay);

    window.addEventListener('dragenter', (e) => {
        e.preventDefault();
        dragDepth += 1;
        overlay.classList.add('active');
    });
    window.addEventListener('dragover', (e) => { e.preventDefault(); });
    window.addEventListener('dragleave', (e) => {
        e.preventDefault();
        dragDepth = Math.max(0, dragDepth - 1);
        if (dragDepth === 0) overlay.classList.remove('active');
    });
    window.addEventListener('drop', (e) => {
        e.preventDefault();
        dragDepth = 0;
        overlay.classList.remove('active');
        if (e.dataTransfer && e.dataTransfer.files && e.dataTransfer.files.length) {
            uploadFiles(e.dataTransfer.files);
        }
    });
}
"#;

/// Generate-from-scratch: opens a prompt modal and creates a brand-new asset via the batcher, then
/// prepends the resulting card to the grid. Works with or without a connected bucket (offline
/// generations are stored locally so they remain viewable).
const GENERATE_JS: &str = r#"
function openGenerateModal() {
    var transformations = [
        ['outpainting_16x9', 'Cinematic 16:9'],
        ['outpainting_9x16', 'Vertical 9:16'],
        ['video_teaser_5s', 'Video teaser (5s frame)'],
        ['custom_remix', 'Square remix'],
    ];
    var options = transformations.map(function (t) {
        return '<option value="' + t[0] + '">' + t[1] + '</option>';
    }).join('');

    openModalShell(
        '<h3 class="bzml-modal-title">Generate a new asset</h3>' +
        '<div class="bzml-form-grid">' +
        '<label class="bzml-field-label" for="bzml-gen-prompt">Prompt</label>' +
        '<textarea class="bzml-field-input" id="bzml-gen-prompt" rows="3" placeholder="Describe what to generate, e.g. a neon city skyline at dusk"></textarea>' +
        '<label class="bzml-field-label" for="bzml-gen-model">Model</label>' +
        '<select class="bzml-field-input" id="bzml-gen-model"><option value="">Default (built-in engine)</option></select>' +
        '<label class="bzml-field-label" for="bzml-gen-transform">Output format</label>' +
        '<select class="bzml-field-input" id="bzml-gen-transform">' + options + '</select>' +
        '</div>' +
        '<div id="bzml-form-status" class="bzml-form-status"></div>' +
        '<div class="bzml-modal-actions">' +
        '<button class="btn-ghost" id="bzml-gen-cancel">Cancel</button>' +
        '<button class="btn-primary" id="bzml-gen-submit">Generate</button></div>'
    );

    // Populate the model dropdown from the registry (ready local models + external APIs).
    populateModelSelect(document.getElementById('bzml-gen-model'));

    document.getElementById('bzml-gen-cancel').addEventListener('click', function () { closeModal(); });
    document.getElementById('bzml-gen-submit').addEventListener('click', function () {
        var prompt = (document.getElementById('bzml-gen-prompt').value || '').trim();
        var transformation = document.getElementById('bzml-gen-transform').value;
        var modelId = document.getElementById('bzml-gen-model').value;
        if (!prompt) {
            var s = document.getElementById('bzml-form-status');
            if (s) s.textContent = 'Please enter a prompt.';
            return;
        }
        closeModal();
        runGenerateFromScratch(transformation, prompt, modelId);
    });
}

/* Fills a <select> with the registered models. Local models that aren't downloaded yet are shown
   but disabled (you must download them first). External API models are always selectable. */
async function populateModelSelect(select) {
    if (!select) return;
    try {
        const res = await fetch('/api/v1/models/list');
        if (!res.ok) return;
        const models = await res.json();
        appendModelOptions(select, models);
    } catch (e) { /* leave just the default option */ }
}

function appendModelOptions(select, models) {
    // Rebuild the option list each time so newly-downloaded ("ready") models become selectable
    // without a page reload. Preserve the leading "Default" option and the current selection.
    var current = select.value;
    var first = select.querySelector('option'); // the "Default (built-in engine)" option
    select.innerHTML = '';
    if (first) select.appendChild(first);
    models.forEach(function (m) {
        var opt = document.createElement('option');
        opt.value = m.id;
        var suffix = m.kind === 'external' ? ' (API)' : (m.ready ? '' : ' — not downloaded');
        opt.textContent = m.name + suffix;
        if (m.kind === 'local' && !m.ready) opt.disabled = true;
        select.appendChild(opt);
    });
    // Restore selection if it's still valid and selectable.
    var match = Array.prototype.find.call(select.options, function (o) {
        return o.value === current && !o.disabled;
    });
    select.value = match ? current : '';
    select.dataset.populated = '1';
}

/* Populates every per-card model dropdown (`.bzml-model-select`) in one fetch. Called on boot and
   after the grid changes so newly-rendered cards get the model list too. */
async function populateAllModelSelects() {
    var selects = document.querySelectorAll('.bzml-model-select');
    if (!selects.length) return;
    try {
        const res = await fetch('/api/v1/models/list');
        if (!res.ok) return;
        const models = await res.json();
        selects.forEach(function (s) { appendModelOptions(s, models); });
    } catch (e) { /* ignore */ }
}

async function runGenerateFromScratch(transformation, prompt, modelId) {
    showToast('Generating "' + transformation.replace(/_/g, ' ') + '"...');
    try {
        // A synthetic parent id is fine: the native generator creates from the prompt alone.
        var params = { asset_id: 'scratch', transformation: transformation, prompt: prompt };
        if (modelId) params.model_id = modelId;
        var res = await fetch('/api/v1/transform', {
            method: 'POST',
            headers: { 'Content-Type': 'application/x-www-form-urlencoded' },
            body: new URLSearchParams(params).toString(),
        });
        if (!res.ok) {
            var errText = '';
            try { errText = (await res.text()).replace(/<[^>]*>/g, ' ').replace(/\s+/g, ' ').trim(); } catch (e) {}
            var reason = errText && errText.length < 300 ? errText
                : (res.status === 502 || res.status === 503
                    ? 'the model or external API is unavailable or not connected.'
                    : 'HTTP ' + res.status + '.');
            showToast('Generation failed: ' + reason, 'error');
            return;
        }
        var html = await res.text();
        var grid = document.getElementById('asset-grid');
        var newCard = null;
        if (grid) {
            // Remove any "empty library" placeholder, then prepend the new card.
            var empty = grid.querySelector('.grid-empty-state, .empty-state');
            if (empty) empty.remove();
            grid.insertAdjacentHTML('afterbegin', html);
            newCard = grid.firstElementChild;
            if (window.htmx && typeof window.htmx.process === 'function') {
                window.htmx.process(newCard);
            }
        }
        showToast('Generated a new asset.');
        if (typeof refreshGridState === 'function') refreshGridState();
        // Pop the generated result open immediately so the user sees it.
        if (newCard && newCard.dataset && newCard.dataset.b2Key) {
            openViewer(newCard.dataset.b2Key, newCard.dataset.kind || 'image', newCard.dataset.filename || '');
        }
    } catch (err) {
        showToast('Generation error: ' + err.message, 'error');
    }
}
"#;

/// In-UI multi-format viewer streaming bytes through `/api/v1/assets/open/{key}`.
const VIEWER_JS: &str = r#"
/* ============================ IN-UI ASSET VIEWER ============================ */

/* Opens an asset inline in a modal, choosing the right element for its kind.
   `kind` is one of image/video/audio/document/other; `key` is the B2 object key. */
function openViewer(key, kind, filename) {
    const src = '/api/v1/assets/open/' + encodeURI(key);
    const dl = src + '?download=1';
    let media;
    switch (kind) {
        case 'image':
            media = '<img class="bzml-viewer-media" src="' + src + '" alt="' + escapeHtml(filename || key) + '">';
            break;
        case 'video':
            media = '<video class="bzml-viewer-media" src="' + src + '" controls autoplay playsinline></video>';
            break;
        case 'audio':
            media = '<div class="bzml-viewer-audio"><audio src="' + src + '" controls autoplay></audio></div>';
            break;
        case 'document':
            media = '<iframe class="bzml-viewer-frame" src="' + src + '" title="' + escapeHtml(filename || key) + '"></iframe>';
            break;
        default:
            media = '<div class="bzml-viewer-fallback">Preview not available for this file type.</div>';
    }

    openModalShell(
        '<div class="bzml-viewer" id="bzml-viewer-root">' +
        '<div class="bzml-viewer-head">' +
        '<span class="bzml-viewer-name">' + escapeHtml(filename || key) + '</span>' +
        '<div class="bzml-viewer-tools">' +
        '<button class="btn-ghost" onclick="toggleViewerFullscreen()">Fullscreen</button>' +
        '<button class="btn-ghost" onclick="openLineage(\'' + encodeURI(key).replace(/'/g, "%27") + '\')">Properties</button>' +
        '<a class="btn-ghost" href="' + dl + '">Download</a>' +
        '<button class="btn-ghost" onclick="closeModal()">Close</button>' +
        '</div></div>' + media +
        '</div>',
        { dismissible: true }
    );
}

/* Toggles true browser fullscreen for the in-UI viewer. */
function toggleViewerFullscreen() {
    var root = document.getElementById('bzml-viewer-root');
    if (!root) return;
    if (!document.fullscreenElement) {
        (root.requestFullscreen ? root.requestFullscreen()
            : root.webkitRequestFullscreen ? root.webkitRequestFullscreen()
            : Promise.resolve()).catch(function () {});
    } else {
        (document.exitFullscreen ? document.exitFullscreen() : Promise.resolve()).catch(function () {});
    }
}
"#;

/// Provenance / lineage inspection via `/api/v1/lineage/{key}`.
const LINEAGE_JS: &str = r#"
/* ============================ LINEAGE / PROVENANCE ============================ */

async function openLineage(key) {
    showToast('Loading provenance...');
    try {
        const res = await fetch('/api/v1/lineage/' + key);
        const html = await res.text();
        if (res.status === 404) {
            await showAlertModal('This asset has no provenance record. Lineage is recorded only for AI-generated assets.', 'No provenance');
            return;
        }
        if (!res.ok) {
            showToast('Could not load provenance.', 'error');
            return;
        }
        // The lineage endpoint returns a full modal fragment; inject it directly.
        const root = ensureModalRoot();
        root.innerHTML = html;
        if (window.htmx) window.htmx.process(root);
        // Kick off the canvas graph renderer if the returned markup defines one.
        if (typeof renderLineageCanvasGraph === 'function') {
            try { renderLineageCanvasGraph(); } catch (e) { /* optional */ }
        }
    } catch (err) {
        showToast('Provenance error: ' + err.message, 'error');
    }
}
"#;

/// Animated boot/splash screen ported from the standalone canvas app.
const SPLASH_JS: &str = r#"
/* ============================ BOOT / SPLASH SCREEN ============================ */
/* Faithful port of the standalone project(1) canvas (App.tsx): stepped-edge neural
   graph with glow nodes, moving light streaks, a central ring, the on-canvas BZML
   wordmark + subtitle, corner labels and a 4-point star, in both dark and light
   variants with a light/dark toggle — plus a loading bar. Rendered with vanilla
   canvas (no React, no Node). Fades out once the library grid is ready. */

function initSplashScreen() {
    if (document.getElementById('bzml-splash')) return;

    var splash = document.createElement('div');
    splash.id = 'bzml-splash';
    splash.innerHTML =
        '<canvas id="bzml-splash-canvas" style="image-rendering:crisp-edges"></canvas>' +
        '<button id="bzml-splash-toggle" type="button">' +
        '<span id="bzml-splash-toggle-icon" style="font-size:14px">&#9789;</span>' +
        '<span id="bzml-splash-toggle-label">Dark</span></button>' +
        '<div id="bzml-splash-bar"><span></span></div>';
    document.body.appendChild(splash);

    var canvas = document.getElementById('bzml-splash-canvas');
    var ctx = canvas.getContext('2d');

    // Light/dark state (starts dark, matching the original default `light = false`).
    var lightState = false;
    var toggle = document.getElementById('bzml-splash-toggle');
    var toggleIcon = document.getElementById('bzml-splash-toggle-icon');
    var toggleLabel = document.getElementById('bzml-splash-toggle-label');
    function applyToggleStyle() {
        toggle.style.background = lightState ? 'rgba(20,10,5,0.12)' : 'rgba(255,255,255,0.1)';
        toggle.style.border = lightState ? '1px solid rgba(20,10,5,0.25)' : '1px solid rgba(255,255,255,0.2)';
        toggle.style.color = lightState ? 'rgba(20,10,5,0.75)' : 'rgba(255,255,255,0.75)';
        toggleIcon.innerHTML = lightState ? '&#9728;&#65038;' : '&#9789;';
        toggleLabel.textContent = lightState ? 'Light' : 'Dark';
    }
    toggle.addEventListener('click', function () { lightState = !lightState; applyToggleStyle(); });
    applyToggleStyle();

    var dpr = window.devicePixelRatio || 1;
    function resize() {
        canvas.width = canvas.offsetWidth * dpr;
        canvas.height = canvas.offsetHeight * dpr;
        ctx.setTransform(1, 0, 0, 1, 0, 0);
        ctx.scale(dpr, dpr);
    }
    resize();
    window.addEventListener('resize', resize);

    var W = function () { return canvas.offsetWidth; };
    var H = function () { return canvas.offsetHeight; };

    // 28 nodes with pulse (matches the original exactly).
    var nodes = [];
    for (var i = 0; i < 28; i++) {
        nodes.push({
            x: Math.random() * W(),
            y: Math.random() * H(),
            r: Math.random() * 3 + 1.5,
            pulse: Math.random() * Math.PI * 2,
            speed: 0.02 + Math.random() * 0.015,
        });
    }

    // Edges between nodes closer than 220px.
    var edges = [];
    for (var a = 0; a < nodes.length; a++) {
        for (var b = 0; b < nodes.length; b++) {
            if (a >= b) continue;
            var dd = Math.hypot(nodes[a].x - nodes[b].x, nodes[a].y - nodes[b].y);
            if (dd < 220) edges.push([a, b]);
        }
    }

    // 5 moving light streaks.
    var streaks = [];
    for (var s = 0; s < 5; s++) {
        streaks.push({
            y: H() * (0.3 + s * 0.08),
            progress: Math.random(),
            speed: 0.0012 + Math.random() * 0.0008,
            width: 180 + Math.random() * 200,
            hue: s % 2 === 0 ? 0 : 200,
            opacity: 0.55 + Math.random() * 0.3,
        });
    }

    var frame = 0;
    var t = 0;

    function draw() {
        t += 1;
        var w = W();
        var h = H();
        var isLight = lightState;

        // Background.
        if (isLight) {
            ctx.fillStyle = '#f4f0ea';
            ctx.fillRect(0, 0, w, h);
            var bgl = ctx.createRadialGradient(w / 2, h / 2, 0, w / 2, h / 2, w * 0.8);
            bgl.addColorStop(0, 'rgba(255,245,235,0.6)');
            bgl.addColorStop(1, 'rgba(220,210,200,0.4)');
            ctx.fillStyle = bgl;
            ctx.fillRect(0, 0, w, h);
        } else {
            ctx.fillStyle = '#05060f';
            ctx.fillRect(0, 0, w, h);
            var bgd = ctx.createRadialGradient(w / 2, h / 2, 0, w / 2, h / 2, w * 0.7);
            bgd.addColorStop(0, 'rgba(20,10,5,0.0)');
            bgd.addColorStop(1, 'rgba(0,0,0,0.7)');
            ctx.fillStyle = bgd;
            ctx.fillRect(0, 0, w, h);
        }

        // Edges (right-angle stepped routing).
        edges.forEach(function (e) {
            var na = nodes[e[0]];
            var nb = nodes[e[1]];
            var d = Math.hypot(na.x - nb.x, na.y - nb.y);
            var alpha = (1 - d / 220) * (isLight ? 0.22 : 0.35);
            ctx.save();
            ctx.strokeStyle = isLight ? 'rgba(160,80,20,' + alpha + ')' : 'rgba(200,90,30,' + alpha + ')';
            ctx.lineWidth = 0.8;
            ctx.beginPath();
            ctx.moveTo(na.x, na.y);
            var mx = (na.x + nb.x) / 2;
            ctx.lineTo(mx, na.y);
            ctx.lineTo(mx, nb.y);
            ctx.lineTo(nb.x, nb.y);
            ctx.stroke();
            ctx.restore();
        });

        // Nodes with radial glow + bright core.
        nodes.forEach(function (n) {
            n.pulse += n.speed;
            var glow = 0.6 + 0.4 * Math.sin(n.pulse);

            var g = ctx.createRadialGradient(n.x, n.y, 0, n.x, n.y, n.r * 5);
            g.addColorStop(0, isLight ? 'rgba(200,80,10,' + (0.4 * glow) + ')' : 'rgba(255,110,40,' + (0.5 * glow) + ')');
            g.addColorStop(1, 'transparent');
            ctx.fillStyle = g;
            ctx.beginPath();
            ctx.arc(n.x, n.y, n.r * 5, 0, Math.PI * 2);
            ctx.fill();

            ctx.fillStyle = isLight ? 'rgba(180,70,10,' + (0.9 * glow) + ')' : 'rgba(255,200,140,' + (0.85 * glow) + ')';
            ctx.beginPath();
            ctx.arc(n.x, n.y, n.r, 0, Math.PI * 2);
            ctx.fill();
        });

        // Light streaks (blurred moving ellipses).
        streaks.forEach(function (st) {
            st.progress += st.speed;
            if (st.progress > 1.15) st.progress = -0.1;

            var cxs = st.progress * (w + st.width) - st.width / 2;
            var sy = st.y + Math.sin(t * 0.008 + st.y) * 18;

            ctx.save();
            ctx.filter = 'blur(18px)';
            var sg = ctx.createLinearGradient(cxs - st.width / 2, 0, cxs + st.width / 2, 0);
            if (isLight) {
                var baseOp = st.opacity * 0.45;
                sg.addColorStop(0, 'transparent');
                sg.addColorStop(0.2, 'hsla(' + st.hue + ',90%,45%,' + (baseOp * 0.5) + ')');
                sg.addColorStop(0.5, 'hsla(' + (st.hue + 15) + ',90%,50%,' + baseOp + ')');
                sg.addColorStop(0.8, 'hsla(' + (st.hue + 180) + ',75%,55%,' + (baseOp * 0.6) + ')');
                sg.addColorStop(1, 'transparent');
            } else {
                sg.addColorStop(0, 'transparent');
                sg.addColorStop(0.2, 'hsla(' + st.hue + ',100%,60%,' + (st.opacity * 0.5) + ')');
                sg.addColorStop(0.5, 'hsla(' + (st.hue + 15) + ',100%,70%,' + st.opacity + ')');
                sg.addColorStop(0.8, 'hsla(' + (st.hue + 180) + ',80%,70%,' + (st.opacity * 0.6) + ')');
                sg.addColorStop(1, 'transparent');
            }
            ctx.fillStyle = sg;
            ctx.beginPath();
            ctx.ellipse(cxs, sy, st.width / 2, 18, Math.PI * -0.08, 0, Math.PI * 2);
            ctx.fill();
            ctx.restore();
        });

        // Central ring + radial glow.
        var cx = w / 2;
        var cy = h / 2;
        var ringR = Math.min(w, h) * 0.22;

        ctx.save();
        ctx.strokeStyle = isLight ? 'rgba(160,100,60,0.5)' : 'rgba(60,60,80,0.7)';
        ctx.lineWidth = 1.5;
        ctx.beginPath();
        ctx.arc(cx, cy, ringR, 0, Math.PI * 2);
        ctx.stroke();

        var rg = ctx.createRadialGradient(cx, cy, Math.max(0, ringR - 10), cx, cy, ringR + 10);
        rg.addColorStop(0, 'rgba(200,80,20,0.0)');
        rg.addColorStop(0.5, isLight ? 'rgba(180,70,10,0.12)' : 'rgba(200,80,20,0.18)');
        rg.addColorStop(1, 'transparent');
        ctx.fillStyle = rg;
        ctx.beginPath();
        ctx.arc(cx, cy, ringR + 10, 0, Math.PI * 2);
        ctx.fill();
        ctx.restore();

        // BZML wordmark + subtitle.
        ctx.save();
        ctx.textAlign = 'center';
        ctx.textBaseline = 'middle';
        var fs = Math.min(w, h) * 0.13;
        ctx.font = '700 ' + fs + 'px "Inter", sans-serif';
        ctx.shadowColor = isLight ? 'rgba(180,70,10,0.3)' : 'rgba(255,100,30,0.6)';
        ctx.shadowBlur = isLight ? 24 : 40;
        ctx.fillStyle = isLight ? '#1a0e06' : '#f0ece4';
        ctx.fillText('BZML', cx, cy - fs * 0.08);

        ctx.shadowBlur = 0;
        ctx.font = '300 ' + (fs * 0.15) + 'px "Inter", sans-serif';
        ctx.fillStyle = isLight ? 'rgba(40,20,10,0.45)' : 'rgba(255,255,255,0.45)';
        ctx.fillText('HIGH-ASSURANCE GENERATIVE ENGINE', cx, cy + fs * 0.55);
        ctx.restore();

        // Top-left label.
        ctx.save();
        ctx.font = '300 ' + Math.min(w * 0.022, 18) + 'px "Inter", sans-serif';
        ctx.fillStyle = isLight ? 'rgba(20,10,5,0.85)' : 'rgba(255,255,255,0.85)';
        ctx.textAlign = 'left';
        ctx.textBaseline = 'top';
        ctx.fillText('artiprice/bzml', w * 0.04, h * 0.05);
        ctx.restore();

        // Top-right label (two lines).
        ctx.save();
        ctx.font = '300 ' + Math.min(w * 0.018, 15) + 'px "Inter", sans-serif';
        ctx.fillStyle = isLight ? 'rgba(20,10,5,0.65)' : 'rgba(255,255,255,0.7)';
        ctx.textAlign = 'right';
        ctx.textBaseline = 'top';
        ctx.fillText('High-Assurance', w * 0.96, h * 0.05);
        ctx.fillText('Generative Media Engine', w * 0.96, h * 0.05 + Math.min(w * 0.022, 18) + 4);
        ctx.restore();

        // Bottom-right 4-point star.
        var stx = w * 0.94;
        var sty = h * 0.88;
        var sr = 8;
        ctx.save();
        ctx.fillStyle = isLight ? 'rgba(20,10,5,0.5)' : 'rgba(255,255,255,0.6)';
        ctx.beginPath();
        for (var k = 0; k < 4; k++) {
            var angle = (k * Math.PI) / 2 - Math.PI / 2;
            var innerAngle = angle + Math.PI / 4;
            ctx.lineTo(stx + Math.cos(angle) * sr, sty + Math.sin(angle) * sr);
            ctx.lineTo(stx + Math.cos(innerAngle) * sr * 0.28, sty + Math.sin(innerAngle) * sr * 0.28);
        }
        ctx.closePath();
        ctx.fill();
        ctx.restore();

        frame = requestAnimationFrame(draw);
    }
    draw();

    // Dismiss when the grid is ready (or after a max timeout as a safety net).
    function dismiss() {
        if (!splash.parentNode) return;
        splash.classList.add('bzml-splash-hide');
        setTimeout(function () {
            cancelAnimationFrame(frame);
            window.removeEventListener('resize', resize);
            if (splash.parentNode) splash.parentNode.removeChild(splash);
        }, 650);
    }
    window.__bzmlDismissSplash = dismiss;

    var MIN_MS = 1100;
    var MAX_MS = 4500;
    var began = performance.now();
    var check = function () {
        var grid = document.getElementById('asset-grid');
        var ready = grid && grid.querySelector('[data-b2-key]');
        var elapsed = performance.now() - began;
        if ((ready && elapsed > MIN_MS) || elapsed > MAX_MS) { dismiss(); return; }
        setTimeout(check, 150);
    };
    setTimeout(check, MIN_MS);
}

/* Boot the splash + drag/drop + connection badge as early as possible. */
(function bootExtras() {
    function go() {
        try { initSplashScreen(); } catch (e) { /* non-fatal */ }
        try { initDropZone(); } catch (e) { /* non-fatal */ }
        try { refreshConnectionBadge(); } catch (e) { /* non-fatal */ }
        try { renderConnections(); } catch (e) { /* non-fatal */ }
        try { populateAllModelSelects(); } catch (e) { /* non-fatal */ }
    }
    if (document.readyState === 'loading') {
        document.addEventListener('DOMContentLoaded', go);
    } else {
        go();
    }
})();
"#;
