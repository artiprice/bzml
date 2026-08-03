//! # Client-Side Interactive JavaScript Bundle
//!
//! Provides the standalone JavaScript for multi-select asset management (click, shift-range,
//! drag-paint), batched AI transformation and deletion with live progress feedback,
//! client-side filter/sort/view controls with kind-availability graying, a light/dark theme
//! toggle, a localStorage-backed storage-connection switcher, an FAQ accordion, an interactive
//! Canvas lineage provenance graph, and a toast notification system.

#![forbid(unsafe_code)]

/// Returns the complete client-side JavaScript engine embedded into the SPA shell.
#[must_use]
pub fn get_global_scripts() -> &'static str {
    r#"
/* === BZML Client-Side Interactive Engine === */

const selectedAssetIds = new Set();

document.addEventListener('DOMContentLoaded', () => {
    initToastSystem();
    initToolbarControls();
    initScrollHeaderShadow();
    initSelectionGestures();
    initThemeToggle();
    initSidebarToggle();
    initSidebarConnections();
    initFaqSection();
    initSettingsModal();
    refreshGridState();
});

document.body.addEventListener('htmx:afterSwap', (event) => {
    refreshGridState();
    // Newly-swapped cards carry empty per-card model dropdowns; fill them.
    if (typeof populateAllModelSelects === 'function') {
        try { populateAllModelSelects(); } catch (e) { /* non-fatal */ }
    }
    // After a "Generate Variation" (POST /api/v1/transform), pop the resulting asset open so the
    // user immediately sees the generated media.
    try {
        const path = (event.detail && event.detail.pathInfo && event.detail.pathInfo.requestPath) || '';
        const verb = (event.detail && event.detail.requestConfig && event.detail.requestConfig.verb) || '';
        if (path.indexOf('/api/v1/transform') !== -1 && verb.toLowerCase() === 'post') {
            const el = event.detail && event.detail.target;
            const card = el && el.classList && el.classList.contains('asset-card')
                ? el
                : (el && el.closest ? el.closest('.asset-card') : null);
            if (card && card.dataset && card.dataset.b2Key && typeof openViewer === 'function') {
                openViewer(card.dataset.b2Key, card.dataset.kind || 'image', card.dataset.filename || '');
            }
        }
    } catch (e) { /* non-fatal */ }
});

// A successful hx-delete removes the card without going through setCardSelected, so the
// tracked selection Set needs an explicit cleanup pass to avoid holding a stale asset id.
document.body.addEventListener('htmx:afterRequest', (event) => {
    const trigger = event.detail && event.detail.elt;
    if (!trigger || !trigger.classList || !trigger.classList.contains('delete-check')) return;
    if (!event.detail.successful) return;

    const card = trigger.closest('.asset-card');
    const id = card ? card.getAttribute('data-asset-id') : null;
    if (id) selectedAssetIds.delete(id);
});

/**
 * Global error notifications for HTMX-driven actions (Generate Variation, Register Model, model
 * downloads, deletes, etc.). When a request comes back non-2xx or fails to reach the server, show a
 * toast describing the problem instead of silently swapping an error fragment into the page.
 */
function bzmlHtmxErrorMessage(event) {
    const xhr = event.detail && event.detail.xhr;
    const path = (event.detail && event.detail.pathInfo && event.detail.pathInfo.requestPath) || '';
    // Prefer a human-readable message from the server response.
    let serverMsg = '';
    if (xhr && typeof xhr.responseText === 'string') {
        const text = xhr.responseText.trim();
        // If the server returned an HTML fragment, strip tags to get the gist; otherwise use as-is.
        if (text && text.length < 400) {
            serverMsg = text.replace(/<[^>]*>/g, ' ').replace(/\s+/g, ' ').trim();
        }
    }
    const status = xhr ? xhr.status : 0;

    // Tailor the lead-in to the action based on the request path.
    let action = 'Request failed';
    if (path.includes('/models/add')) action = 'Could not register model';
    else if (path.includes('/transform')) action = 'Generation failed';
    else if (path.includes('/models/') && path.includes('/download')) action = 'Download failed';
    else if (path.includes('/upload')) action = 'Upload failed';

    let detail;
    if (status === 0) {
        detail = 'the server is unreachable. Is BZML running?';
    } else if (status === 400) {
        detail = serverMsg || 'the request was rejected (check the selected model or inputs).';
    } else if (status === 404) {
        detail = serverMsg || 'the requested item was not found.';
    } else if (status === 409) {
        detail = serverMsg || 'it already exists.';
    } else if (status === 502 || status === 503) {
        detail = serverMsg || 'the model or external API is unavailable or not connected.';
    } else {
        detail = serverMsg || ('HTTP ' + status + '.');
    }
    return action + ': ' + detail;
}

document.body.addEventListener('htmx:responseError', (event) => {
    if (typeof showToast === 'function') showToast(bzmlHtmxErrorMessage(event), 'error');
});

document.body.addEventListener('htmx:sendError', (event) => {
    if (typeof showToast === 'function') {
        showToast('Network error: the server is unreachable. Is BZML running?', 'error');
    }
});

/**
 * Re-applies the active filter, sort order, selection affordances, and kind-tab availability
 * to whatever asset cards currently exist in the DOM. Safe to call after any grid mutation.
 */
function refreshGridState() {
    applyActiveFilter();
    applyActiveSort();
    syncSelectionAffordances();
    updateKindAvailability();
}

/* === Selection === */

/**
 * Sets a single card's selection state and keeps its checkbox + CSS class in sync.
 * The single point every selection interaction (click, shift-range, drag-paint, keyboard
 * toggle) routes through, so the tracked Set and the DOM can never drift apart.
 */
function setCardSelected(card, isSelected) {
    const assetId = card.getAttribute('data-asset-id');
    if (!assetId) return;

    if (isSelected) {
        selectedAssetIds.add(assetId);
    } else {
        selectedAssetIds.delete(assetId);
    }

    card.classList.toggle('is-selected', isSelected);
    // Two checkbox representations share this state: the grid-mode overlay on the thumbnail,
    // and the list-mode leading checkbox (which sits before the thumbnail, not on top of it).
    card.querySelectorAll('.select-check input, .select-check-list input').forEach((input) => {
        input.checked = isSelected;
    });
}

/** Selects (or deselects) every card between `fromIndex` and `toIndex`, inclusive. */
function applyRangeSelection(cards, fromIndex, toIndex, isSelected) {
    const start = Math.min(fromIndex, toIndex);
    const end = Math.max(fromIndex, toIndex);
    for (let i = start; i <= end; i += 1) {
        setCardSelected(cards[i], isSelected);
    }
}

function toggleCardSelection(checkbox, assetId) {
    const card = checkbox.closest('.asset-card');
    if (card) setCardSelected(card, checkbox.checked);
    syncSelectionAffordances();
}

/**
 * Mouse-driven selection: click a thumbnail (grid mode) or the leading checkbox (list mode) to
 * toggle it, shift-click to extend/shrink the range back to the last-clicked card — matching
 * whichever direction the target card implies (clicking into a selected card deselects the
 * range, clicking into an unselected one selects it) — or press and drag across multiple cards
 * to "paint" a selection the way Finder/Google Photos do.
 *
 * `.select-check` (grid overlay) is decorative (`pointer-events: none` in CSS), so its clicks
 * fall through to `.asset-thumb` beneath it. `.select-check-list` (list mode) is a real,
 * directly-clickable control instead — there's nothing behind it to fall through to — so it's
 * recognized as its own trigger zone here rather than being excluded as a generic form control.
 */
function initSelectionGestures() {
    let lastClickedIndex = null;
    let isDragSelecting = false;
    let dragSelectValue = true;
    let handledByMousedown = false;

    const grid = document.getElementById('asset-grid');
    if (!grid) return;

    const findTrigger = (target) => target.closest('.asset-thumb, .select-check-list');

    grid.addEventListener('mousedown', (event) => {
        if (event.button !== 0) return;
        // The per-row action bar (open / properties / copy / delete) and the variation form must
        // never start a selection drag — otherwise a click on those buttons in compact (list) view
        // gets swallowed as a row selection. The dedicated selection checkbox (`.select-check-list`)
        // is intentionally NOT excluded here; it's handled as a trigger below.
        if (event.target.closest('.list-actions, form') &&
            !event.target.closest('.select-check-list')) {
            return;
        }
        if (event.target.closest('button, select, a')) return;

        const trigger = findTrigger(event.target);
        const card = trigger ? trigger.closest('.asset-card') : null;
        if (!card) return;

        const cards = getVisibleCards();
        const index = cards.indexOf(card);
        if (index === -1) return;

        event.preventDefault();
        handledByMousedown = true;

        const assetId = card.getAttribute('data-asset-id') || '';

        if (event.shiftKey && lastClickedIndex !== null) {
            const rangeValue = !selectedAssetIds.has(assetId);
            applyRangeSelection(cards, lastClickedIndex, index, rangeValue);
            lastClickedIndex = index;
            syncSelectionAffordances();
            return;
        }

        dragSelectValue = !selectedAssetIds.has(assetId);
        setCardSelected(card, dragSelectValue);
        lastClickedIndex = index;
        isDragSelecting = true;
        syncSelectionAffordances();
    });

    grid.addEventListener('click', (event) => {
        if (handledByMousedown) {
            handledByMousedown = false;
            if (event.target.closest('.select-check-list, .select-check')) {
                event.preventDefault();
                event.stopPropagation();
            }
        }
    });

    grid.addEventListener('mouseover', (event) => {
        if (!isDragSelecting) return;
        const trigger = findTrigger(event.target);
        const card = trigger ? trigger.closest('.asset-card') : null;
        if (!card) return;
        setCardSelected(card, dragSelectValue);
        syncSelectionAffordances();
    });

    document.addEventListener('mouseup', () => {
        isDragSelecting = false;
    });
}

function syncSelectionAffordances() {
    const grid = document.getElementById('asset-grid');
    const count = selectedAssetIds.size;

    if (grid) {
        grid.classList.toggle('is-selecting', count > 0);
        // Keep checkboxes in sync with the tracked selection set (covers cards
        // re-rendered by htmx swaps that no longer reflect prior checked state).
        grid.querySelectorAll('.asset-card').forEach((card) => {
            const id = card.getAttribute('data-asset-id');
            const isSelected = id !== null && selectedAssetIds.has(id);
            card.classList.toggle('is-selected', isSelected);
            card.querySelectorAll('.select-check input, .select-check-list input').forEach((input) => {
                input.checked = isSelected;
            });
        });
    }

    const bar = document.getElementById('selection-bar');
    const countEl = document.getElementById('selection-count');
    const badgeEl = document.getElementById('selection-badge');
    if (countEl) countEl.textContent = `${count} selected`;
    if (badgeEl) badgeEl.textContent = String(count);
    if (bar) bar.classList.toggle('is-visible', count > 0);

    const selectAllToggle = document.getElementById('select-all-toggle');
    if (selectAllToggle && !selectAllToggle.disabled) {
        const visibleCards = getVisibleCards();
        const allSelected = visibleCards.length > 0 && visibleCards.every((card) =>
            selectedAssetIds.has(card.getAttribute('data-asset-id') || ''));
        selectAllToggle.checked = allSelected;
    }
}

function clearSelection() {
    selectedAssetIds.clear();
    syncSelectionAffordances();
}

function getVisibleCards() {
    const grid = document.getElementById('asset-grid');
    if (!grid) return [];
    return Array.from(grid.querySelectorAll('.asset-card')).filter((card) => card.style.display !== 'none');
}

function toggleSelectAll(checkbox) {
    const visibleCards = getVisibleCards();
    visibleCards.forEach((card) => {
        const id = card.getAttribute('data-asset-id');
        if (!id) return;
        if (checkbox.checked) {
            selectedAssetIds.add(id);
        } else {
            selectedAssetIds.delete(id);
        }
    });
    syncSelectionAffordances();
}

/**
 * Grays out kind tabs (and disables "select all") when there are currently zero assets of
 * that kind in the grid — the currently active tab is never grayed, even at zero, since it
 * must stay clickable to let the user switch away from it.
 */
function updateKindAvailability() {
    const grid = document.getElementById('asset-grid');
    if (!grid) return;

    const counts = Object.create(null);
    let total = 0;
    grid.querySelectorAll('.asset-card').forEach((card) => {
        const kind = card.getAttribute('data-kind') || 'unknown';
        counts[kind] = (counts[kind] || 0) + 1;
        total += 1;
    });

    document.querySelectorAll('.tab-trigger[data-kind]').forEach((tab) => {
        const kind = tab.getAttribute('data-kind') || 'all';
        const hasItems = kind === 'all' ? total > 0 : (counts[kind] || 0) > 0;
        tab.classList.toggle('is-disabled', !hasItems && !tab.classList.contains('is-active'));
    });

    const selectAllToggle = document.getElementById('select-all-toggle');
    if (selectAllToggle) {
        selectAllToggle.disabled = getVisibleCards().length === 0;
    }
}

/* === Batch Transformation === */

const BATCH_PROMPTS = {
    outpainting_16x9: 'Expand media bounds to widescreen 16:9 ratio',
    outpainting_9x16: 'Expand media bounds to portrait 9:16 ratio',
    video_teaser_5s: 'Generate a 5 second promotional video teaser',
    audio_voiceover: 'Generate an AI narrated voiceover track',
    background_removal: 'Isolate foreground subject and remove background',
};

async function submitBatchTransform() {
    const ids = Array.from(selectedAssetIds);
    if (ids.length === 0) return;

    const select = document.getElementById('batch-transformation');
    const applyBtn = document.getElementById('batch-apply-btn');
    const deleteBtn = document.getElementById('batch-delete-btn');
    const transformation = select ? select.value : 'outpainting_16x9';
    const prompt = BATCH_PROMPTS[transformation] || 'Generate AI variation';

    if (applyBtn) {
        applyBtn.disabled = true;
        applyBtn.dataset.originalLabel = applyBtn.textContent;
        applyBtn.textContent = `Processing 0/${ids.length}...`;
    }
    if (deleteBtn) deleteBtn.disabled = true;

    showToast(`Queued ${ids.length} asset${ids.length === 1 ? '' : 's'} for ${transformation.replace(/_/g, ' ')}...`);

    let completed = 0;
    const bumpProgress = () => {
        completed += 1;
        if (applyBtn) applyBtn.textContent = `Processing ${completed}/${ids.length}...`;
    };

    const outcomes = await Promise.allSettled(ids.map((id) =>
        runSingleTransform(id, transformation, prompt).then(
            (result) => { bumpProgress(); return result; },
            (err) => { bumpProgress(); throw err; },
        )));
    const failedCount = outcomes.filter((o) => o.status === 'rejected').length;
    const succeededCount = outcomes.length - failedCount;

    clearSelection();
    refreshGridState();

    if (applyBtn) {
        applyBtn.disabled = false;
        applyBtn.textContent = applyBtn.dataset.originalLabel || 'Apply to Selection';
    }
    if (deleteBtn) deleteBtn.disabled = false;

    if (failedCount === 0) {
        showToast(`Batch complete — ${succeededCount} asset${succeededCount === 1 ? '' : 's'} transformed.`);
    } else {
        showToast(`${succeededCount} succeeded, ${failedCount} failed. Check server logs.`, 'error');
    }
}

async function runSingleTransform(assetId, transformation, prompt) {
    const card = findCardByAssetId(assetId);
    if (card) card.classList.add('is-processing');

    let response;
    try {
        response = await fetch('/api/v1/transform', {
            method: 'POST',
            headers: { 'Content-Type': 'application/x-www-form-urlencoded' },
            body: new URLSearchParams({ asset_id: assetId, transformation, prompt }).toString(),
        });
    } catch (err) {
        if (card) card.classList.remove('is-processing');
        throw err;
    }

    if (!response.ok) {
        if (card) card.classList.remove('is-processing');
        throw new Error(`Transform failed for ${assetId}: HTTP ${response.status}`);
    }

    const html = await response.text();
    if (card) card.outerHTML = html;
}

/* === Bucket Sync === */

/**
 * Scans the configured B2 bucket for objects the local cache doesn't know about yet (e.g.
 * files uploaded some other way) and imports them, then refreshes the grid with whatever the
 * current search/filter state would now return.
 */
async function syncFromBucket() {
    const btn = document.getElementById('sync-bucket-btn');
    if (btn) {
        btn.disabled = true;
        btn.dataset.originalLabel = btn.querySelector('span').textContent;
        btn.querySelector('span').textContent = 'Syncing...';
    }

    showToast('Scanning B2 bucket for assets not yet in the library...');

    try {
        const response = await fetch('/api/v1/sync', { method: 'POST' });
        if (!response.ok) {
            throw new Error(`HTTP ${response.status}: ${await response.text()}`);
        }

        const summary = await response.json();
        const parts = [`${summary.imported} imported`];
        if (summary.skipped) parts.push(`${summary.skipped} already known`);
        if (summary.failed) parts.push(`${summary.failed} failed`);
        showToast(`Bucket sync complete — ${parts.join(', ')} (${summary.total_scanned} objects scanned).`,
            summary.failed ? 'error' : 'success');

        if (window.htmx) {
            htmx.ajax('POST', '/api/v1/search', {
                target: '#asset-grid',
                swap: 'innerHTML swap:120ms',
                values: { query: document.getElementById('search-input')?.value || '' },
            });
        }
    } catch (err) {
        showToast(`Bucket sync failed: ${err.message}`, 'error');
    } finally {
        if (btn) {
            btn.disabled = false;
            btn.querySelector('span').textContent = btn.dataset.originalLabel || 'Sync from B2';
        }
    }
}

/* === Batch Deletion === */

async function submitBatchDelete() {
    const ids = Array.from(selectedAssetIds);
    if (ids.length === 0) return;

    const confirmed = await showConfirmModal(
        `Delete ${ids.length} asset${ids.length === 1 ? '' : 's'}? This cannot be undone.`,
        { title: 'Delete assets', danger: true, confirmLabel: 'Delete' }
    );
    if (!confirmed) {
        return;
    }

    const deleteBtn = document.getElementById('batch-delete-btn');
    const applyBtn = document.getElementById('batch-apply-btn');
    if (deleteBtn) deleteBtn.disabled = true;
    if (applyBtn) applyBtn.disabled = true;

    let completed = 0;
    const badgeEl = document.getElementById('selection-badge');
    const bumpProgress = () => {
        completed += 1;
        if (badgeEl) badgeEl.textContent = `${completed}/${ids.length}`;
    };
    if (badgeEl) badgeEl.textContent = `0/${ids.length}`;

    showToast(`Deleting ${ids.length} asset${ids.length === 1 ? '' : 's'}...`);

    const outcomes = await Promise.allSettled(ids.map((id) =>
        runSingleDelete(id).then(
            (result) => { bumpProgress(); return result; },
            (err) => { bumpProgress(); throw err; },
        )));
    const failedCount = outcomes.filter((o) => o.status === 'rejected').length;
    const succeededCount = outcomes.length - failedCount;

    clearSelection();
    refreshGridState();

    if (deleteBtn) deleteBtn.disabled = false;
    if (applyBtn) applyBtn.disabled = false;

    if (failedCount === 0) {
        showToast(`Deleted ${succeededCount} asset${succeededCount === 1 ? '' : 's'}.`);
    } else {
        showToast(`${succeededCount} deleted, ${failedCount} failed.`, 'error');
    }
}

async function runSingleDelete(assetId) {
    const card = findCardByAssetId(assetId);
    if (!card) return;
    const key = card.dataset.b2Key;
    if (!key) return;

    card.classList.add('is-processing');

    let response;
    try {
        response = await fetch(`/api/v1/assets/${key}`, { method: 'DELETE' });
    } catch (err) {
        card.classList.remove('is-processing');
        throw err;
    }

    if (!response.ok) {
        card.classList.remove('is-processing');
        throw new Error(`Delete failed for ${assetId}: HTTP ${response.status}`);
    }

    card.classList.add('htmx-swapping');
    window.setTimeout(() => card.remove(), 150);
}

function findCardByAssetId(assetId) {
    return document.querySelector(`.asset-card[data-asset-id="${cssEscape(assetId)}"]`);
}

function cssEscape(value) {
    if (window.CSS && typeof window.CSS.escape === 'function') {
        return window.CSS.escape(value);
    }
    return String(value).replace(/[^a-zA-Z0-9_-]/g, '\\$&');
}

/* === Filtering, Sorting & View Mode === */

let activeKindFilter = 'all';
let activeSort = 'name';
let activeQuery = '';

function initToolbarControls() {
    const tabs = document.querySelectorAll('.tab-trigger[data-kind]');
    tabs.forEach((tab) => {
        tab.addEventListener('click', () => {
            if (tab.classList.contains('is-disabled')) return;
            tabs.forEach((t) => t.classList.remove('is-active'));
            tab.classList.add('is-active');
            activeKindFilter = tab.getAttribute('data-kind') || 'all';
            applyActiveFilter();
            updateKindAvailability();
        });
    });

    const sortSelect = document.getElementById('sort-select');
    if (sortSelect) {
        sortSelect.addEventListener('change', () => {
            activeSort = sortSelect.value;
            applyActiveSort();
        });
    }

    const viewButtons = document.querySelectorAll('.view-toggle-btn');
    viewButtons.forEach((btn) => {
        btn.addEventListener('click', () => {
            if (btn.classList.contains('is-active')) return;
            viewButtons.forEach((b) => b.classList.remove('is-active'));
            btn.classList.add('is-active');

            const grid = document.getElementById('asset-grid');
            if (!grid) return;

            // Grid <-> flex layout changes can't be transitioned directly, so fade the
            // whole grid out, swap the layout mode, then fade back in.
            grid.classList.add('is-fading');
            window.setTimeout(() => {
                grid.classList.toggle('view-list', btn.getAttribute('data-view') === 'list');
                requestAnimationFrame(() => grid.classList.remove('is-fading'));
            }, 140);
        });
    });

    const searchInput = document.getElementById('search-input');
    if (searchInput) {
        searchInput.addEventListener('input', () => {
            activeQuery = searchInput.value.trim().toLowerCase();
        });
    }
}

const FILTER_TRANSITION_MS = 180;

function applyActiveFilter() {
    const grid = document.getElementById('asset-grid');
    if (!grid) return;
    const cards = grid.querySelectorAll('.asset-card');
    cards.forEach((card) => {
        const kind = card.getAttribute('data-kind') || '';
        const matches = activeKindFilter === 'all' || kind === activeKindFilter;

        if (matches) {
            if (card.style.display === 'none') {
                card.style.display = '';
                // Force layout so the browser registers the pre-transition state before
                // removing the class, otherwise it would jump straight to the end state.
                void card.offsetWidth;
            }
            card.classList.remove('is-filtered-out');
        } else if (!card.classList.contains('is-filtered-out')) {
            card.classList.add('is-filtered-out');
            window.setTimeout(() => {
                if (card.classList.contains('is-filtered-out')) card.style.display = 'none';
            }, FILTER_TRANSITION_MS);
        }
    });
}

/**
 * Re-orders asset cards using the FLIP technique (First, Last, Invert, Play): record each
 * card's current screen position, perform the instant DOM reorder, then animate every card
 * from its old position to its new one so sorting reads as a smooth glide instead of a snap.
 */
function applyActiveSort() {
    const grid = document.getElementById('asset-grid');
    if (!grid) return;
    const cards = Array.from(grid.querySelectorAll('.asset-card'));
    if (cards.length === 0) return;

    const firstRects = new Map(cards.map((card) => [card, card.getBoundingClientRect()]));

    cards.sort((a, b) => {
        if (activeSort === 'size') {
            return Number(b.getAttribute('data-size') || 0) - Number(a.getAttribute('data-size') || 0);
        }
        if (activeSort === 'newest') {
            return Number(b.getAttribute('data-created') || 0) - Number(a.getAttribute('data-created') || 0);
        }
        const nameA = (a.getAttribute('data-filename') || '').toLowerCase();
        const nameB = (b.getAttribute('data-filename') || '').toLowerCase();
        return nameA.localeCompare(nameB);
    });

    cards.forEach((card) => grid.appendChild(card));

    cards.forEach((card) => {
        const first = firstRects.get(card);
        const last = card.getBoundingClientRect();
        const dx = first.left - last.left;
        const dy = first.top - last.top;
        if (!dx && !dy) return;

        card.style.transition = 'none';
        card.style.transform = `translate(${dx}px, ${dy}px)`;
        // Force a synchronous reflow so the browser commits the "from" transform before the
        // transition is re-enabled below — without this the two writes can get coalesced into
        // a single frame and the animation silently never plays.
        void card.offsetWidth;
        card.style.transition = 'transform 0.35s var(--ease-smooth)';
        card.style.transform = '';
        card.addEventListener('transitionend', () => {
            card.style.transition = '';
        }, { once: true });
    });
}

/* === Scroll-Aware Header Elevation === */

function initScrollHeaderShadow() {
    const header = document.getElementById('site-header');
    if (!header) return;

    const updateScrollState = () => {
        header.classList.toggle('is-scrolled', window.scrollY > 8);
    };

    window.addEventListener('scroll', updateScrollState, { passive: true });
    updateScrollState();
}

/* === Light / Dark Theme Toggle === */

const THEME_STORAGE_KEY = 'bzml-theme';

function initThemeToggle() {
    updateThemeIcon();
}

function toggleTheme() {
    const root = document.documentElement;
    const next = root.getAttribute('data-theme') === 'dark' ? 'light' : 'dark';
    root.setAttribute('data-theme', next);
    try {
        localStorage.setItem(THEME_STORAGE_KEY, next);
    } catch (e) {
        /* storage unavailable (private browsing, etc.) — theme just won't persist */
    }
    updateThemeIcon();
}

function updateThemeIcon() {
    const isDark = document.documentElement.getAttribute('data-theme') === 'dark';
    const lightIcon = document.getElementById('theme-icon-light');
    const darkIcon = document.getElementById('theme-icon-dark');
    if (lightIcon) lightIcon.classList.toggle('hidden', isDark);
    if (darkIcon) darkIcon.classList.toggle('hidden', !isDark);
}

/* === Settings & Cloud API Keys Modal === */

function initSettingsModal() {
    document.addEventListener('keydown', (e) => {
        if (e.key === 'Escape') {
            closeSettingsModal();
        }
    });
}

function openSettingsModal() {
    const modal = document.getElementById('settings-modal');
    if (modal) {
        modal.classList.remove('hidden');
        const input = modal.querySelector('input');
        if (input) input.focus();
    } else if (window.htmx) {
        htmx.ajax('GET', '/api/v1/settings', {
            target: 'body',
            swap: 'beforeend'
        });
    }
}

function closeSettingsModal() {
    const modal = document.getElementById('settings-modal');
    if (modal) {
        modal.classList.add('hidden');
    }
}

/* === Sidebar Toggle (collapses on desktop, off-canvas overlay on mobile — see CSS) === */

const SIDEBAR_HIDDEN_STORAGE_KEY = 'bzml-sidebar-hidden';
const MOBILE_SIDEBAR_QUERY = '(max-width: 860px)';

function initSidebarToggle() {
    let hidden = null;
    try {
        const stored = localStorage.getItem(SIDEBAR_HIDDEN_STORAGE_KEY);
        if (stored !== null) hidden = stored === '1';
    } catch (e) {
        /* storage unavailable */
    }

    // No explicit preference yet: default open on desktop, closed (off-canvas) on mobile.
    if (hidden === null) {
        hidden = window.matchMedia(MOBILE_SIDEBAR_QUERY).matches;
    }

    setSidebarHidden(hidden, false);
}

function toggleSidebar() {
    const shell = document.querySelector('.app-shell');
    if (!shell) return;
    setSidebarHidden(!shell.classList.contains('is-sidebar-hidden'), true);
}

function setSidebarHidden(hidden, persist) {
    const shell = document.querySelector('.app-shell');
    if (!shell) return;
    shell.classList.toggle('is-sidebar-hidden', hidden);

    const btn = document.getElementById('sidebar-toggle-btn');
    if (btn) btn.setAttribute('aria-label', hidden ? 'Show sidebar' : 'Hide sidebar');

    if (persist) {
        try {
            localStorage.setItem(SIDEBAR_HIDDEN_STORAGE_KEY, hidden ? '1' : '0');
        } catch (e) {
            /* storage unavailable */
        }
    }
}

/* === Sidebar: Storage Connections (local UI preview only — see FAQ) === */

const CONNECTIONS_STORAGE_KEY = 'bzml-connections';
const ACTIVE_CONNECTION_STORAGE_KEY = 'bzml-active-connection';

function loadConnections() {
    try {
        const raw = localStorage.getItem(CONNECTIONS_STORAGE_KEY);
        if (raw) {
            const parsed = JSON.parse(raw);
            if (Array.isArray(parsed) && parsed.length > 0) return parsed;
        }
    } catch (e) {
        /* corrupt or unavailable storage — fall through to the default */
    }
    return [{ id: 'default', label: 'Primary Bucket', bucket: 'Backblaze B2' }];
}

function saveConnections(connections) {
    try {
        localStorage.setItem(CONNECTIONS_STORAGE_KEY, JSON.stringify(connections));
    } catch (e) {
        /* storage unavailable */
    }
}

function getActiveConnectionId(connections) {
    let active = null;
    try {
        active = localStorage.getItem(ACTIVE_CONNECTION_STORAGE_KEY);
    } catch (e) {
        /* storage unavailable */
    }
    if (active && connections.some((c) => c.id === active)) return active;
    return connections.length > 0 ? connections[0].id : null;
}

function initSidebarConnections() {
    renderConnections();
}

function renderConnections() {
    const list = document.getElementById('connection-list');
    if (!list) return;

    const connections = loadConnections();
    const activeId = getActiveConnectionId(connections);

    // The remove button is absolutely positioned (`.connection-remove-btn` in CSS) and revealed
    // on hover, rather than a normal flex sibling — that's what keeps it from ever being
    // squeezed off the visible edge by a long label, no matter the connection count.
    list.innerHTML = connections.map((conn) => {
        const safeId = escapeHtml(conn.id);
        const removeBtn = connections.length > 1
            ? `<button type="button" class="connection-remove-btn" aria-label="Remove connection" title="Remove connection" onclick="removeConnection('${safeId}', event)">
                   <svg class="w-3 h-3" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12"/></svg>
               </button>`
            : '';

        return `<div class="connection-item ${conn.id === activeId ? 'is-active' : ''}" onclick="setActiveConnection('${safeId}')">
            <span class="connection-dot"></span>
            <span class="flex-1 min-w-0">
                <span class="block text-xs font-medium truncate">${escapeHtml(conn.label)}</span>
                <span class="block text-[10px] text-[var(--muted-foreground)] truncate">${escapeHtml(conn.bucket)}</span>
            </span>
            ${removeBtn}
        </div>`;
    }).join('');
}

function setActiveConnection(id) {
    try {
        localStorage.setItem(ACTIVE_CONNECTION_STORAGE_KEY, id);
    } catch (e) {
        /* storage unavailable */
    }
    renderConnections();

    const active = loadConnections().find((c) => c.id === id);
    if (active) {
        showToast(`Switched to "${active.label}" (UI preview only — the server still serves its configured bucket).`);
    }
}

function addConnection() {
    const label = window.prompt('Connection name (e.g. "Production Bucket"):');
    if (!label || !label.trim()) return;
    const bucket = window.prompt('Bucket / description (optional):', '') || 'Backblaze B2';

    const connections = loadConnections();
    const id = `conn_${Date.now()}`;
    connections.push({ id, label: label.trim(), bucket: bucket.trim() || 'Backblaze B2' });
    saveConnections(connections);
    setActiveConnection(id);
}

async function removeConnection(id, event) {
    if (event) event.stopPropagation();

    const connections = loadConnections();
    if (connections.length <= 1) {
        showToast('At least one connection must remain.', 'error');
        return;
    }
    const confirmed = await showConfirmModal('Remove this connection?', {
        title: 'Remove connection', danger: true, confirmLabel: 'Remove'
    });
    if (!confirmed) return;

    const remaining = connections.filter((c) => c.id !== id);
    saveConnections(remaining);

    let active = null;
    try {
        active = localStorage.getItem(ACTIVE_CONNECTION_STORAGE_KEY);
    } catch (e) {
        /* storage unavailable */
    }
    if (active === id && remaining[0]) {
        try {
            localStorage.setItem(ACTIVE_CONNECTION_STORAGE_KEY, remaining[0].id);
        } catch (e) {
            /* storage unavailable */
        }
    }
    renderConnections();
}

/* === Sidebar: FAQ Accordion === */

const FAQ_COLLAPSED_STORAGE_KEY = 'bzml-faq-collapsed';

function initFaqSection() {
    // Hidden by default — only shown if the user has explicitly opened it before.
    let collapsed = true;
    try {
        const stored = localStorage.getItem(FAQ_COLLAPSED_STORAGE_KEY);
        if (stored !== null) collapsed = stored === '1';
    } catch (e) {
        /* storage unavailable */
    }
    setFaqSectionCollapsed(collapsed);
}

/** The whole-section hide/show toggle (button in the "FAQ" header) — distinct from
 *  `toggleFaq`, which expands/collapses one individual question within the list. */
function toggleFaqSection() {
    const section = document.getElementById('sidebar-faq');
    if (!section) return;
    setFaqSectionCollapsed(!section.classList.contains('is-collapsed'));
}

function setFaqSectionCollapsed(collapsed) {
    const section = document.getElementById('sidebar-faq');
    if (!section) return;
    section.classList.toggle('is-collapsed', collapsed);

    const btn = document.querySelector('.faq-toggle-btn');
    if (btn) btn.setAttribute('aria-label', collapsed ? 'Show FAQ' : 'Hide FAQ');

    try {
        localStorage.setItem(FAQ_COLLAPSED_STORAGE_KEY, collapsed ? '1' : '0');
    } catch (e) {
        /* storage unavailable */
    }
}

function toggleFaq(trigger) {
    const item = trigger.closest('.faq-item');
    if (!item) return;
    const willOpen = !item.classList.contains('is-open');

    document.querySelectorAll('.faq-item.is-open').forEach((openItem) => {
        if (openItem !== item) openItem.classList.remove('is-open');
    });

    item.classList.toggle('is-open', willOpen);
}

/* === Toast Notification System === */

function initToastSystem() {
    window.showToast = function (message, type = 'success') {
        const container = document.getElementById('toast-container');
        if (!container) return;

        const toast = document.createElement('div');
        toast.className = `surface-elevated rounded-full px-5 py-3 text-xs font-medium flex items-center space-x-2 transform translate-y-3 scale-95 opacity-0 ${
            type === 'success' ? '' : 'border-red-400 text-red-900'
        }`;
        toast.style.transition = 'transform 0.3s var(--ease-smooth), opacity 0.25s var(--ease-smooth)';

        toast.innerHTML = `
            <span class="w-2 h-2 rounded-full ${type === 'success' ? 'bg-[var(--primary)]' : 'bg-red-500'}"></span>
            <span>${escapeHtml(message)}</span>
        `;

        container.appendChild(toast);

        requestAnimationFrame(() => {
            toast.classList.remove('translate-y-3', 'scale-95', 'opacity-0');
        });

        setTimeout(() => {
            toast.classList.add('translate-y-3', 'opacity-0');
            setTimeout(() => toast.remove(), 300);
        }, 3500);
    };
}

function escapeHtml(value) {
    const div = document.createElement('div');
    div.textContent = value;
    return div.innerHTML;
}

/**
 * Copies text payload to system clipboard and triggers toast notification.
 */
function copyToClipboard(text, label) {
    navigator.clipboard.writeText(text).then(() => {
        if (window.showToast) {
            window.showToast(`Copied ${label} to clipboard!`);
        }
    }).catch((err) => {
        console.error('Clipboard copy failed:', err);
    });
}

/**
 * Renders an interactive Lineage Provenance Graph on an HTML5 Canvas element.
 */
function renderLineageCanvasGraph(canvasId, parentId, childId, transformation) {
    const canvas = document.getElementById(canvasId);
    if (!canvas) return;

    const ctx = canvas.getContext('2d');
    const width = (canvas.width = canvas.parentElement.offsetWidth || 600);
    const height = (canvas.height = 240);

    ctx.clearRect(0, 0, width, height);

    const parentNode = { x: width * 0.25, y: height / 2, label: parentId, type: 'Parent Asset' };
    const childNode = { x: width * 0.75, y: height / 2, label: childId, type: 'AI Derived Asset' };

    const grad = ctx.createLinearGradient(parentNode.x, 0, childNode.x, 0);
    grad.addColorStop(0, '#8B8D95');
    grad.addColorStop(1, '#93463C');

    ctx.beginPath();
    ctx.moveTo(parentNode.x, parentNode.y);
    ctx.bezierCurveTo(width / 2, parentNode.y - 40, width / 2, childNode.y - 40, childNode.x, childNode.y);
    ctx.strokeStyle = grad;
    ctx.lineWidth = 3;
    ctx.setLineDash([6, 6]);
    ctx.stroke();
    ctx.setLineDash([]);

    ctx.fillStyle = '#FFFFFF';
    ctx.shadowColor = 'rgba(23,24,27,0.12)';
    ctx.shadowBlur = 10;
    ctx.beginPath();
    ctx.roundRect(width / 2 - 60, height / 2 - 18, 120, 36, 18);
    ctx.fill();
    ctx.shadowBlur = 0;

    ctx.fillStyle = '#17181B';
    ctx.font = 'bold 11px sans-serif';
    ctx.textAlign = 'center';
    ctx.fillText(transformation, width / 2, height / 2 + 4);

    function drawNode(node, isChild) {
        ctx.beginPath();
        ctx.arc(node.x, node.y, 22, 0, Math.PI * 2);
        ctx.fillStyle = isChild ? '#93463C' : '#17181B';
        ctx.fill();
        ctx.lineWidth = 4;
        ctx.strokeStyle = '#FFFFFF';
        ctx.stroke();

        ctx.fillStyle = '#17181B';
        ctx.font = 'bold 12px sans-serif';
        ctx.fillText(node.type, node.x, node.y + 40);

        ctx.fillStyle = '#64666F';
        ctx.font = '10px monospace';
        ctx.fillText(node.label.substring(0, 12) + '...', node.x, node.y + 54);
    }

    drawNode(parentNode, false);
    drawNode(childNode, true);
}
"#
}
