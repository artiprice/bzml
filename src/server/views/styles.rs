//! # shadcn/ui-Style Design Tokens & Component Stylesheet
//!
//! Flat, bordered, neutral surfaces with restrained shadows — the shadcn/ui visual language,
//! implemented as plain CSS custom properties (`--background`, `--foreground`, `--card`,
//! `--primary`, `--border`, `--ring`, `--radius`, ...) rather than a Tailwind config, since the
//! app runs on the Tailwind Play CDN with no build step.
//!
//! Deliberately has **no** `backdrop-filter` or `mix-blend-mode` on repeated elements (cards,
//! badges, chips): those forced a live per-element blur/blend composite on every one of the
//! dozens of cards in the grid, which was the dominant cause of jank. The one exception is the
//! sticky header, a single fixed element where a light blur is idiomatic shadcn and effectively
//! free.

#![forbid(unsafe_code)]

/// Returns the complete global CSS stylesheet embedded into the SPA shell.
#[must_use]
pub fn get_global_styles() -> &'static str {
    r#"
/* === Design Tokens === */

:root {
    --background: #FAF8F3;
    --foreground: #17181B;

    --card: #FFFFFF;
    --card-foreground: #17181B;

    --popover: #FFFFFF;
    --popover-foreground: #17181B;

    --primary: #93463C;
    --primary-hover: #7A3931;
    --primary-foreground: #FBF4F3;
    --primary-subtle: #F4E4E1;

    --secondary: #F4F4F5;
    --secondary-foreground: #17181B;

    --muted: #F4F4F5;
    --muted-foreground: #71717A;

    --accent: #F4F4F5;
    --accent-foreground: #17181B;

    --destructive: #B3261E;
    --destructive-foreground: #FFFFFF;

    --border: #E4E4E7;
    --input: #E4E4E7;
    --ring: #93463C;
    --ring-glow: rgba(147, 70, 60, 0.22);

    --radius: 0.65rem;

    --shadow-xs: 0 1px 2px rgba(23, 24, 27, 0.04);
    --shadow-sm: 0 1px 3px rgba(23, 24, 27, 0.06), 0 1px 2px rgba(23, 24, 27, 0.04);
    --shadow-md: 0 6px 16px rgba(23, 24, 27, 0.08), 0 2px 6px rgba(23, 24, 27, 0.05);
    --shadow-lg: 0 16px 36px rgba(23, 24, 27, 0.12), 0 4px 12px rgba(23, 24, 27, 0.06);

    --ease-smooth: cubic-bezier(0.16, 1, 0.3, 1);
    --ease-standard: cubic-bezier(0.4, 0, 0.2, 1);
}

/* Theme is resolved explicitly by an inline script in <head> (localStorage, falling back to
   `prefers-color-scheme`) that sets `data-theme` on <html> before first paint — so light/dark
   is a deliberate, user-toggleable, persisted choice rather than only following the OS. */
:root[data-theme="dark"] {
    --background: #0f1013;
    --foreground: #f3f4f6;

    --card: #17181c;
    --card-foreground: #f3f4f6;

    --popover: #1c1d22;
    --popover-foreground: #f3f4f6;

    --primary: #e06d53;
    --primary-hover: #e87e66;
    --primary-foreground: #ffffff;
    --primary-subtle: rgba(224, 109, 83, 0.18);

    --secondary: #22242b;
    --secondary-foreground: #f3f4f6;

    --muted: #1e2026;
    --muted-foreground: #9ca3af;

    --accent: #23252d;
    --accent-foreground: #f3f4f6;

    --destructive: #ef4444;
    --destructive-foreground: #ffffff;

    --border: #282a34;
    --input: #282a34;
    --ring: #e06d53;
    --ring-glow: rgba(224, 109, 83, 0.3);

    --shadow-xs: 0 1px 2px rgba(0, 0, 0, 0.4);
    --shadow-sm: 0 2px 4px rgba(0, 0, 0, 0.45);
    --shadow-md: 0 6px 18px rgba(0, 0, 0, 0.5);
    --shadow-lg: 0 16px 40px rgba(0, 0, 0, 0.6);
}

/* One-time smooth cross-fade when the theme toggle flips `data-theme` — not a continuous
   per-frame cost, just a brief transition at the moment of the switch. */
* {
    scrollbar-width: thin;
    scrollbar-color: var(--border) transparent;
    transition: background-color 0.2s var(--ease-standard), border-color 0.2s var(--ease-standard);
}

body {
    background-color: var(--background);
    color: var(--foreground);
    font-family: 'Inter', -apple-system, BlinkMacSystemFont, "Helvetica Neue", Helvetica, Arial, sans-serif;
    font-weight: 450;
}

::selection {
    background: var(--primary-subtle);
    color: var(--primary);
}

/* === Surfaces === */

/* Radius is intentionally not set here: these classes are always paired with an explicit
   Tailwind `rounded-*` utility in the markup, which varies per instance (pill vs rounded-xl).
   Setting `border-radius` on both a custom class and a same-specificity Tailwind utility class
   makes the outcome depend on Tailwind's runtime injection order rather than authorial intent. */
.surface {
    background: var(--card);
    color: var(--card-foreground);
    border: 1px solid var(--border);
    box-shadow: var(--shadow-xs);
}

.surface-elevated {
    background: var(--card);
    color: var(--card-foreground);
    border: 1px solid var(--border);
    box-shadow: var(--shadow-md);
}

/* The one deliberate liquid-glass surface in the app: a single fixed header, not a repeated
   element, so a heavier blur is cheap here even though it would be expensive per-card. */
.surface-header {
    background: color-mix(in srgb, var(--background) 65%, transparent);
    backdrop-filter: blur(20px) saturate(180%);
    -webkit-backdrop-filter: blur(20px) saturate(180%);
    border-bottom: 1px solid color-mix(in srgb, var(--border) 70%, transparent);
    box-shadow: var(--shadow-sm);
}

.surface-card {
    background: var(--card);
    color: var(--card-foreground);
    border: 1px solid var(--border);
    box-shadow: var(--shadow-xs);
    transition: box-shadow 0.2s var(--ease-standard), border-color 0.2s var(--ease-standard),
        transform 0.2s var(--ease-smooth), opacity 0.2s var(--ease-smooth);
}

.surface-card:hover {
    border-color: var(--primary);
    box-shadow: var(--shadow-md);
    transform: translateY(-2px);
}

/* === App Shell: Sidebar Layout === */
.app-shell {
    display: flex;
    min-height: 100vh;
    align-items: stretch;
}

/* The sidebar itself never scrolls — `.sidebar-connections` and `.sidebar-faq` below are two
   independently scrolling regions, so an arbitrarily long connections list (hundreds, even
   thousands of entries) can never push the FAQ section off-screen or fight it for space. */
.sidebar {
    width: 17rem;
    flex: none;
    display: flex;
    flex-direction: column;
    border-right: 1px solid var(--border);
    background: var(--card);
    position: sticky;
    top: 0;
    height: 100vh;
    overflow: hidden;
    transition: width 0.25s var(--ease-smooth), border-color 0.25s var(--ease-standard);
}

/* Children stay pinned at the sidebar's full width even while the sidebar itself animates to
   0 — combined with the parent's `overflow: hidden` this reads as the content sliding out of
   view rather than reflowing/squishing as it collapses. */
.sidebar-connections,
.sidebar-faq {
    width: 17rem;
    flex-shrink: 0;
}

.app-shell.is-sidebar-hidden .sidebar {
    width: 0;
    border-right-color: transparent;
}

.sidebar-backdrop {
    display: none;
}

.app-main {
    flex: 1 1 auto;
    min-width: 0;
    display: flex;
    flex-direction: column;
}

/* Below this width the sidebar becomes a fixed off-canvas overlay (slides in over the content,
   with a tap-to-close backdrop) instead of squeezing the library into a sliver of the screen. */
@media (max-width: 860px) {
    .sidebar {
        position: fixed;
        top: 0;
        left: 0;
        z-index: 70;
        width: 17rem;
        transform: translateX(-100%);
        box-shadow: var(--shadow-lg);
        transition: transform 0.25s var(--ease-smooth);
    }

    .app-shell:not(.is-sidebar-hidden) .sidebar {
        transform: translateX(0);
    }

    .app-shell.is-sidebar-hidden .sidebar {
        width: 17rem;
        border-right-color: var(--border);
    }

    .sidebar-backdrop {
        display: block;
        position: fixed;
        inset: 0;
        z-index: 65;
        background: rgba(0, 0, 0, 0.45);
        opacity: 0;
        pointer-events: none;
        transition: opacity 0.25s var(--ease-standard);
    }

    .app-shell:not(.is-sidebar-hidden) .sidebar-backdrop {
        opacity: 1;
        pointer-events: auto;
    }
}

.sidebar-section {
    padding: 1rem 1rem 0.25rem;
    font-size: 0.65rem;
    font-weight: 700;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--muted-foreground);
}

/* === Sidebar: Connections === */
/* Takes all the vertical space the FAQ (fixed-height below) doesn't need. `min-height: 0` is
   required here: flex children default to `min-height: auto` (their content size), which would
   silently prevent this from ever shrinking enough for its own `overflow-y: auto` to engage. */
.sidebar-connections {
    flex: 1 1 auto;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
}

.sidebar-connections-scroll {
    flex: 1 1 auto;
    min-height: 0;
    overflow-y: auto;
    overflow-x: hidden;
}

.connection-item {
    position: relative;
    display: flex;
    align-items: center;
    gap: 0.65rem;
    width: calc(100% - 1rem);
    box-sizing: border-box;
    padding: 0.55rem 1.85rem 0.55rem 0.75rem;
    margin: 0 0.5rem 0.15rem;
    border-radius: calc(var(--radius) - 0.25rem);
    background: transparent;
    border: 1px solid transparent;
    color: var(--foreground);
    text-align: left;
    cursor: pointer;
    transition: background 0.15s var(--ease-standard), border-color 0.15s var(--ease-standard);
}

.connection-item:hover {
    background: var(--accent);
}

.connection-item.is-active {
    background: var(--primary-subtle);
    border-color: var(--primary);
}

.connection-dot {
    width: 0.5rem;
    height: 0.5rem;
    border-radius: 9999px;
    flex: none;
    background: var(--muted-foreground);
}

.connection-item.is-active .connection-dot {
    background: var(--primary);
    box-shadow: 0 0 0 3px var(--primary-subtle);
}

/* Positioned out of the flex flow entirely (not a flex sibling of the dot/text) so it can
   never be squeezed off the visible edge by width competition — this is what was getting
   clipped before. Revealed on hover/focus rather than always visible. */
.connection-remove-btn {
    position: absolute;
    top: 50%;
    right: 0.4rem;
    transform: translateY(-50%) scale(0.9);
    width: 1.5rem;
    height: 1.5rem;
    flex: none;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border-radius: 9999px;
    color: var(--muted-foreground);
    background: transparent;
    opacity: 0;
    transition: opacity 0.15s var(--ease-standard), background 0.15s var(--ease-standard),
        color 0.15s var(--ease-standard), transform 0.15s var(--ease-smooth);
}

.connection-item:hover .connection-remove-btn,
.connection-remove-btn:focus-visible {
    opacity: 1;
    transform: translateY(-50%) scale(1);
}

.connection-remove-btn:hover {
    background: var(--destructive);
    color: var(--destructive-foreground);
}

/* === Sidebar: FAQ Accordion (pinned to the bottom, capped and independently scrollable) === */
/* Expanded/collapsed uses the same `grid-template-rows: 1fr <-> 0fr` trick as individual FAQ
   items below — it animates smoothly to and from the section's real content height without
   having to guess a max-height in advance (a plain `max-height` transition either overshoots
   or looks capped depending on how much content there actually is). */
.sidebar-faq {
    flex: none;
    display: grid;
    grid-template-rows: auto 1fr;
    max-height: 45vh;
    border-top: 1px solid var(--border);
    transition: grid-template-rows 0.25s var(--ease-smooth), max-height 0.25s var(--ease-smooth);
}

.sidebar-faq.is-collapsed {
    grid-template-rows: auto 0fr;
    max-height: none;
}

.sidebar-faq-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-right: 0.75rem;
}

.sidebar-faq-scroll {
    min-height: 0;
    overflow-y: auto;
    overflow-x: hidden;
}

.faq-toggle-btn svg {
    transition: transform 0.2s var(--ease-smooth);
}

.sidebar-faq.is-collapsed .faq-toggle-btn svg {
    transform: rotate(180deg);
}

.faq-item {
    border-bottom: 1px solid var(--border);
}

.faq-trigger {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem;
    padding: 0.7rem 1rem;
    font-size: 0.75rem;
    font-weight: 600;
    color: var(--foreground);
    background: transparent;
    text-align: left;
    cursor: pointer;
}

.faq-trigger:hover {
    color: var(--primary);
}

.faq-trigger .faq-chevron {
    flex: none;
    transition: transform 0.2s var(--ease-smooth);
    color: var(--muted-foreground);
}

.faq-item.is-open .faq-chevron {
    transform: rotate(180deg);
}

.faq-panel {
    display: grid;
    grid-template-rows: 0fr;
    transition: grid-template-rows 0.25s var(--ease-smooth);
}

.faq-item.is-open .faq-panel {
    grid-template-rows: 1fr;
}

.faq-panel-inner {
    overflow: hidden;
}

.faq-panel p {
    padding: 0 1rem 0.85rem;
    font-size: 0.72rem;
    line-height: 1.5;
    color: var(--muted-foreground);
}

.faq-panel code {
    background: var(--muted);
    color: var(--foreground);
    padding: 0.1rem 0.35rem;
    border-radius: 0.25rem;
    font-size: 0.68rem;
}

/* === Custom Checkbox (toolbar "select all") === */
.checkbox {
    position: relative;
    display: inline-flex;
    width: 1rem;
    height: 1rem;
    flex: none;
}

.checkbox input {
    position: absolute;
    inset: 0;
    opacity: 0;
    margin: 0;
    cursor: pointer;
}

.checkbox input:disabled {
    cursor: not-allowed;
}

.checkbox-mark {
    width: 1rem;
    height: 1rem;
    border-radius: 0.28rem;
    border: 1.5px solid var(--input);
    background: var(--background);
    transition: border-color 0.15s var(--ease-standard), background 0.15s var(--ease-standard), opacity 0.15s var(--ease-standard);
}

.checkbox input:checked ~ .checkbox-mark {
    border-color: var(--primary);
    background: var(--primary);
    background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='%23FBF4F3' stroke-width='4' stroke-linecap='round' stroke-linejoin='round'%3E%3Cpolyline points='20 6 9 17 4 12'/%3E%3C/svg%3E");
    background-size: 70%;
    background-position: center;
    background-repeat: no-repeat;
}

.checkbox input:focus-visible ~ .checkbox-mark {
    box-shadow: 0 0 0 3px var(--ring-glow);
}

.checkbox input:disabled ~ .checkbox-mark {
    opacity: 0.4;
}

/* === Buttons === */
.btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 0.4rem;
    border: 1px solid transparent;
    border-radius: calc(var(--radius) - 0.15rem);
    font-weight: 500;
    white-space: nowrap;
    cursor: pointer;
    transition: background 0.15s var(--ease-standard), color 0.15s var(--ease-standard),
        border-color 0.15s var(--ease-standard), box-shadow 0.15s var(--ease-standard),
        transform 0.15s var(--ease-smooth);
}

.btn:active {
    transform: scale(0.97);
}

.btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
    transform: none;
}

.btn:focus-visible {
    outline: none;
    box-shadow: 0 0 0 3px var(--ring-glow);
}

.btn-primary {
    background: var(--primary);
    color: var(--primary-foreground);
    box-shadow: var(--shadow-xs);
}

.btn-primary:hover {
    background: var(--primary-hover);
}

.btn-outline {
    background: transparent;
    color: var(--foreground);
    border-color: var(--border);
}

.btn-outline:hover {
    background: var(--accent);
    border-color: var(--primary);
}

.btn-ghost {
    background: transparent;
    color: var(--muted-foreground);
}

.btn-ghost:hover {
    background: var(--accent);
    color: var(--accent-foreground);
}

.btn-destructive {
    background: var(--destructive);
    color: var(--destructive-foreground);
    box-shadow: var(--shadow-xs);
}

.btn-destructive:hover {
    background: color-mix(in srgb, var(--destructive) 85%, black);
}

.icon-btn {
    width: 2.25rem;
    height: 2.25rem;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border-radius: calc(var(--radius) - 0.25rem);
    color: var(--muted-foreground);
    background: transparent;
    transition: background 0.15s var(--ease-standard), color 0.15s var(--ease-standard);
}

.icon-btn:hover {
    background: var(--card);
    color: var(--foreground);
    box-shadow: var(--shadow-xs);
}

.icon-btn.is-active {
    background: var(--primary);
    color: var(--primary-foreground);
}

/* === Segmented Tabs (kind filter) === */
.tab-list {
    display: inline-flex;
    align-items: center;
    gap: 0.15rem;
    padding: 0.2rem;
    background: var(--muted);
    border-radius: calc(var(--radius) - 0.1rem);
}

.tab-trigger {
    font-size: 0.72rem;
    font-weight: 600;
    letter-spacing: 0.01em;
    text-transform: uppercase;
    padding: 0.35rem 0.75rem;
    border-radius: calc(var(--radius) - 0.3rem);
    color: var(--muted-foreground);
    background: transparent;
    cursor: pointer;
    white-space: nowrap;
    transition: background 0.15s var(--ease-standard), color 0.15s var(--ease-standard),
        box-shadow 0.15s var(--ease-standard);
}

.tab-trigger:hover {
    color: var(--foreground);
}

.tab-trigger.is-active {
    background: var(--card);
    color: var(--foreground);
    box-shadow: var(--shadow-xs);
}

/* Set by script.rs when a kind has zero assets in the current grid — still visible (so the
   library taxonomy stays legible) but visually inert and non-interactive. */
.tab-trigger.is-disabled {
    color: var(--muted-foreground);
    opacity: 0.4;
    cursor: not-allowed;
    pointer-events: none;
}

/* === Badge === */
.badge {
    display: inline-flex;
    align-items: center;
    font-size: 0.65rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.03em;
    padding: 0.25rem 0.6rem;
    border-radius: 9999px;
    background: var(--primary-subtle);
    color: var(--primary);
}

/* === Form Controls === */
.field {
    background: var(--background);
    color: var(--foreground);
    border: 1px solid var(--input);
    border-radius: calc(var(--radius) - 0.25rem);
    transition: border-color 0.15s var(--ease-standard), box-shadow 0.15s var(--ease-standard);
}

.field:focus,
.field:focus-visible {
    outline: none;
    border-color: var(--ring);
    box-shadow: 0 0 0 3px var(--ring-glow);
}

/* === Status Dot === */
.status-dot {
    width: 0.5rem;
    height: 0.5rem;
    border-radius: 9999px;
    background: var(--primary);
    box-shadow: 0 0 0 3px var(--primary-subtle);
}

@keyframes pulse-glow {
    0%, 100% { opacity: 1; box-shadow: 0 0 0 3px var(--primary-subtle); }
    50% { opacity: 0.55; box-shadow: 0 0 0 5px transparent; }
}

.status-dot.is-live {
    animation: pulse-glow 2.4s infinite ease-in-out;
}

.status-dot.is-offline {
    background: var(--muted-foreground);
    box-shadow: 0 0 0 3px var(--muted);
}

/* === Selection Checkbox === */
/* Purely a visual indicator: mouse interaction (click, shift-range, drag-paint) is all
   handled by the `.asset-thumb` mousedown/mouseover gesture handlers in script.rs, so this
   is taken out of hit-testing entirely and clicks pass straight through to the thumbnail.
   The input remains focusable for keyboard users (Tab + Space still toggles it natively). */
.select-check {
    position: absolute;
    top: 0.5rem;
    left: 0.5rem;
    z-index: 3;
    display: inline-flex;
    width: 1.6rem;
    height: 1.6rem;
    align-items: center;
    justify-content: center;
    border-radius: 9999px;
    background: var(--card);
    border: 1px solid var(--border);
    box-shadow: var(--shadow-sm);
    opacity: 0;
    transform: scale(0.9);
    transition: opacity 0.2s var(--ease-smooth), transform 0.2s var(--ease-smooth), background 0.15s var(--ease-standard);
    pointer-events: none;
}

.asset-thumb:hover .select-check,
.asset-card.is-selected .select-check,
.asset-grid.is-selecting .select-check {
    opacity: 1;
    transform: scale(1);
}

/* === Per-card Delete Button === */
/* Mirrors `.select-check`'s corner treatment on the opposite side; a real `<button>` (not a
   decorative overlay), driven declaratively by `hx-delete` + `hx-confirm` in the markup. */
.delete-check {
    position: absolute;
    top: 0.5rem;
    right: 0.5rem;
    z-index: 3;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 1.6rem;
    height: 1.6rem;
    border-radius: 9999px;
    background: var(--card);
    border: 1px solid var(--border);
    box-shadow: var(--shadow-sm);
    color: var(--muted-foreground);
    opacity: 0;
    transform: scale(0.9);
    cursor: pointer;
    transition: opacity 0.2s var(--ease-smooth), transform 0.2s var(--ease-smooth),
        background 0.15s var(--ease-standard), color 0.15s var(--ease-standard);
}

.asset-thumb:hover .delete-check {
    opacity: 1;
    transform: scale(1);
}

.delete-check:hover {
    background: var(--destructive);
    color: var(--destructive-foreground);
    border-color: var(--destructive);
}

/* === Per-card Copy Button === */
/* Sits in a third corner (bottom-right) rather than the old full-cover centered overlay, which
   used to visually collide with `.select-check` / `.delete-check` on hover — three small,
   independently positioned corner buttons never overlap, regardless of thumbnail width. */
.copy-check {
    position: absolute;
    bottom: 0.5rem;
    right: 0.5rem;
    z-index: 3;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 1.6rem;
    height: 1.6rem;
    border-radius: 9999px;
    background: var(--card);
    border: 1px solid var(--border);
    box-shadow: var(--shadow-sm);
    color: var(--muted-foreground);
    opacity: 0;
    transform: scale(0.9);
    cursor: pointer;
    transition: opacity 0.2s var(--ease-smooth), transform 0.2s var(--ease-smooth),
        background 0.15s var(--ease-standard), color 0.15s var(--ease-standard);
}

.asset-thumb:hover .copy-check {
    opacity: 1;
    transform: scale(1);
}

.copy-check:hover {
    background: var(--primary);
    color: var(--primary-foreground);
    border-color: var(--primary);
}

/* === Per-card Open Button (fourth corner: bottom-left) === */
/* Opens any asset kind — image, video, audio, document — via a presigned B2 URL; the server
   redirect handles content negotiation, so this button needs no kind-specific logic. */
.open-check {
    position: absolute;
    bottom: 0.5rem;
    left: 0.5rem;
    z-index: 3;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 1.6rem;
    height: 1.6rem;
    border-radius: 9999px;
    background: var(--card);
    border: 1px solid var(--border);
    box-shadow: var(--shadow-sm);
    color: var(--muted-foreground);
    opacity: 0;
    transform: scale(0.9);
    cursor: pointer;
    transition: opacity 0.2s var(--ease-smooth), transform 0.2s var(--ease-smooth),
        background 0.15s var(--ease-standard), color 0.15s var(--ease-standard);
}

.asset-thumb:hover .open-check {
    opacity: 1;
    transform: scale(1);
}

.open-check:hover {
    background: var(--primary);
    color: var(--primary-foreground);
    border-color: var(--primary);
}

/* === List View: checkbox leads the row (not overlaid on the thumbnail), and a dedicated
   action cluster carries copy/delete/open — a 48px list thumbnail has no room for four corner
   buttons, so those three move into a normal-sized row of icon buttons instead. === */
.select-check-list,
.list-actions {
    display: none;
}

/* Icons inside buttons must not swallow clicks: without this, a click landing on an inner <svg>
   or <path> can become the event target and, combined with certain layouts, prevent the button's
   onclick from behaving as expected. Forcing pointer-events to the button guarantees the action
   fires — this is what makes the open/properties/copy icon buttons work in compact (list) mode. */
.icon-btn svg,
.btn svg,
.list-actions button svg {
    pointer-events: none;
}

.asset-grid.view-list .select-check-list {
    display: inline-flex;
    order: 0;
    flex: none;
    position: relative;
    z-index: 25;
    opacity: 1;
    transform: none;
    pointer-events: auto !important;
    cursor: pointer;
}

.asset-grid.view-list .select-check-list input {
    position: absolute;
    inset: 0;
    opacity: 0;
    margin: 0;
    cursor: pointer;
    z-index: 26;
    pointer-events: auto !important;
}

.asset-grid.view-list .asset-thumb .select-check,
.asset-grid.view-list .asset-thumb .delete-check,
.asset-grid.view-list .asset-thumb .copy-check,
.asset-grid.view-list .asset-thumb .open-check {
    display: none;
}

/* List view action bar & all interactive row elements elevated for reliable clickability */
.asset-grid.view-list .list-actions {
    display: flex;
    align-items: center;
    gap: 0.25rem;
    flex: none;
    position: relative;
    z-index: 30;
    isolation: isolate;
    pointer-events: auto !important;
}

.list-actions .icon-btn,
.list-actions button {
    width: 1.9rem;
    height: 1.9rem;
    position: relative;
    z-index: 31;
    pointer-events: auto !important;
    cursor: pointer;
}

.list-actions .icon-btn.is-destructive:hover {
    background: var(--destructive);
    color: var(--destructive-foreground);
}

.select-check input {
    position: absolute;
    inset: 0;
    opacity: 0;
    margin: 0;
    cursor: pointer;
}

.select-check-mark {
    width: 0.9rem;
    height: 0.9rem;
    border-radius: 9999px;
    border: 2px solid var(--muted-foreground);
    background: transparent;
    transition: border-color 0.15s var(--ease-standard), background 0.15s var(--ease-standard), box-shadow 0.15s var(--ease-standard);
}

@keyframes check-pop {
    0% { transform: scale(0.55); }
    65% { transform: scale(1.18); }
    100% { transform: scale(1); }
}

.select-check input:checked ~ .select-check-mark {
    border-color: transparent;
    background: var(--primary);
    box-shadow: 0 0 0 3px var(--ring-glow);
    animation: check-pop 0.28s var(--ease-smooth);
}

.select-check input:checked ~ .select-check-mark::after {
    content: '';
    display: block;
    width: 100%;
    height: 100%;
    background: center / 70% no-repeat;
    background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='%23FBF4F3' stroke-width='4' stroke-linecap='round' stroke-linejoin='round'%3E%3Cpolyline points='20 6 9 17 4 12'/%3E%3C/svg%3E");
}

.asset-card.is-selected {
    border-color: var(--primary);
    box-shadow: 0 0 0 2px var(--ring-glow), var(--shadow-md);
}

/* === Asset Cards: entrance, reordering, filtering === */
@keyframes card-enter {
    from { opacity: 0; transform: translateY(6px); }
    to { opacity: 1; transform: translateY(0); }
}

.asset-card {
    animation: card-enter 0.35s var(--ease-smooth) both;
}

.asset-card.is-filtered-out {
    opacity: 0;
    transform: scale(0.96);
    pointer-events: none;
}

.asset-card.htmx-swapping {
    opacity: 0;
    transform: scale(0.97);
}

.asset-grid {
    transition: opacity 0.15s var(--ease-smooth);
}

.asset-grid.htmx-swapping,
.asset-grid.is-fading {
    opacity: 0;
}

.asset-thumb {
    background: var(--muted);
    box-shadow: inset 0 1px 2px rgba(23, 24, 27, 0.06);
    cursor: pointer;
}

/* === Processing Overlay (batch transform in flight) === */
.asset-card.is-processing {
    pointer-events: none;
}

.asset-card.is-processing .asset-thumb::after {
    content: '';
    position: absolute;
    inset: 0;
    background: color-mix(in srgb, var(--card) 65%, transparent);
    border-radius: inherit;
    z-index: 1;
}

.asset-card.is-processing .asset-thumb::before {
    content: '';
    position: absolute;
    top: 50%;
    left: 50%;
    width: 1.6rem;
    height: 1.6rem;
    margin: -0.8rem 0 0 -0.8rem;
    border-radius: 9999px;
    border: 3px solid var(--primary-subtle);
    border-top-color: var(--primary);
    animation: spin 0.75s linear infinite;
    z-index: 2;
}

@keyframes spin {
    to { transform: rotate(360deg); }
}

/* === Skeleton Loading Cards === */
@keyframes shimmer {
    0% { background-position: -200% 0; }
    100% { background-position: 200% 0; }
}

.shimmer-bg {
    background-color: var(--muted);
    background-image: linear-gradient(90deg, transparent 0%, color-mix(in srgb, var(--foreground) 6%, transparent) 50%, transparent 100%);
    background-repeat: no-repeat;
    background-size: 200% 100%;
    animation: shimmer 2.2s infinite;
}

/* === Asset Grid: List View === */
.asset-grid.view-list {
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
}

.asset-grid.view-list .asset-card {
    flex-direction: row;
    align-items: center;
    padding: 0.6rem 1rem;
    gap: 1rem;
    position: relative;
    z-index: 1;
    pointer-events: auto !important;
}

.asset-grid.view-list .asset-card-body {
    display: flex;
    flex-direction: row;
    align-items: center;
    gap: 1rem;
    flex: 1 1 auto;
    min-width: 0;
    position: relative;
    z-index: 10;
    pointer-events: auto !important;
}

.asset-grid.view-list .asset-thumb {
    order: 1;
    width: 3rem;
    height: 3rem;
    flex: none;
    margin-bottom: 0;
    position: relative;
    z-index: 15;
    pointer-events: auto !important;
    cursor: pointer;
}

/* A 3rem thumbnail has no room for three corner buttons — keep only selection (the primary
   interaction); delete/copy are still reachable via the batch bar or by switching to grid view. */
.asset-grid.view-list .delete-check,
.asset-grid.view-list .copy-check {
    display: none;
}

.asset-grid.view-list .asset-card-text {
    order: 2;
    flex: 1 1 auto;
    min-width: 0;
    margin-bottom: 0;
    position: relative;
    z-index: 15;
    pointer-events: auto !important;
}

.asset-grid.view-list .asset-card-meta {
    order: 3;
    flex: none;
    flex-direction: column;
    align-items: flex-end;
    gap: 0.3rem;
    margin-bottom: 0;
    position: relative;
    z-index: 15;
    pointer-events: auto !important;
}

.asset-grid.view-list .asset-card form {
    flex: none;
    width: auto;
    display: flex;
    flex-direction: row;
    align-items: center;
    gap: 0.5rem;
    margin: 0;
    padding: 0;
    border: none;
    position: relative;
    z-index: 25;
    pointer-events: auto !important;
}

.asset-grid.view-list .asset-card form select,
.asset-grid.view-list .asset-card form button,
.asset-grid.view-list .asset-card form input {
    position: relative;
    z-index: 26;
    pointer-events: auto !important;
    cursor: pointer;
}

.asset-grid.view-list .asset-card form select {
    width: 14rem;
}

/* === Selection / Batch Bar === */
.selection-bar {
    position: fixed;
    left: 50%;
    bottom: 1.5rem;
    transform: translate(-50%, calc(100% + 2rem)) scale(0.96);
    opacity: 0;
    pointer-events: none;
    transition: transform 0.3s var(--ease-smooth), opacity 0.25s var(--ease-smooth);
    z-index: 40;
    width: min(94vw, 44rem);
}

.selection-bar.is-visible {
    transform: translate(-50%, 0) scale(1);
    opacity: 1;
    pointer-events: auto;
}

.selection-bar .surface-elevated {
    box-shadow: var(--shadow-lg);
}

/* === Responsive: Phones === */
@media (max-width: 640px) {
    .app-main > main {
        padding-left: 0.75rem;
        padding-right: 0.75rem;
        padding-bottom: 6rem;
    }

    /* The "Backblaze B2 Connected" status label competes with the wordmark and toggle
       buttons for very little width — keep just the pulsing dot, drop the text. */
    .header-status-text {
        display: none;
    }

    /* A fixed 14rem transformation select plus checkbox + thumbnail + text + action icons
       cannot fit in one unbreakable row at phone widths — let it wrap onto its own line
       instead of forcing horizontal overflow. */
    .asset-grid.view-list .asset-card {
        flex-wrap: wrap;
        row-gap: 0.5rem;
    }

    .asset-grid.view-list .asset-card form {
        flex: 1 1 100%;
        width: 100%;
    }

    .asset-grid.view-list .asset-card form select {
        width: auto;
        flex: 1 1 auto;
        min-width: 0;
    }

    /* The pill shape reads oddly once the batch bar's contents wrap to multiple lines, so
       relax it to a rounded rectangle and let the transformation select take its own row. */
    .selection-bar {
        width: 94vw;
    }

    .selection-bar .surface-elevated {
        border-radius: var(--radius);
        flex-wrap: wrap;
        justify-content: center;
    }

    .selection-bar #batch-transformation {
        flex: 1 1 100%;
        order: 5;
    }
}

/* === Scrollbar === */
::-webkit-scrollbar {
    width: 8px;
    height: 8px;
}
::-webkit-scrollbar-track {
    background: transparent;
}
::-webkit-scrollbar-thumb {
    background: var(--border);
    border-radius: 9999px;
    border: 2px solid transparent;
    background-clip: content-box;
    transition: background 0.2s var(--ease-standard);
}
::-webkit-scrollbar-thumb:hover {
    background: var(--muted-foreground);
}

/* ============================ EXTENDED UI: MODALS ============================ */
#bzml-modal-root { position: relative; z-index: 60; }
.bzml-modal-overlay {
    position: fixed; inset: 0; z-index: 60;
    display: flex; align-items: center; justify-content: center;
    padding: 1rem;
    background: rgba(0,0,0,0.5);
    backdrop-filter: blur(4px);
    animation: bzmlFade 0.15s var(--ease-standard);
}
.bzml-modal-card {
    background: var(--background);
    border: 1px solid var(--border);
    border-radius: 0.9rem;
    box-shadow: 0 24px 60px rgba(0,0,0,0.35);
    width: 100%; max-width: 30rem;
    padding: 1.5rem;
    animation: bzmlPop 0.18s var(--ease-standard);
}
.bzml-modal-title { font-size: 1.05rem; font-weight: 600; margin-bottom: 0.6rem; color: var(--foreground); }
.bzml-modal-body { font-size: 0.85rem; color: var(--muted-foreground); line-height: 1.5; }
.bzml-modal-actions { display: flex; justify-content: flex-end; gap: 0.6rem; margin-top: 1.4rem; }
.bzml-form-grid { display: grid; gap: 0.35rem; margin-top: 0.4rem; }
.bzml-field-label { font-size: 0.72rem; font-weight: 600; color: var(--muted-foreground); margin-top: 0.5rem; }
.bzml-field-input {
    width: 100%; padding: 0.5rem 0.7rem;
    background: var(--muted); border: 1px solid var(--border); border-radius: 0.5rem;
    color: var(--foreground); font-size: 0.85rem;
}
.bzml-field-input:focus { outline: none; border-color: var(--primary); }
.bzml-form-status { font-size: 0.72rem; color: #f87171; margin-top: 0.6rem; min-height: 1rem; }

.btn-danger {
    display: inline-flex; align-items: center; gap: 0.4rem;
    padding: 0.5rem 0.9rem; border-radius: 0.5rem;
    background: #dc2626; color: #fff; font-size: 0.8rem; font-weight: 600;
    border: 1px solid #dc2626; cursor: pointer; transition: background 0.15s var(--ease-standard);
}
.btn-danger:hover { background: #b91c1c; }

@keyframes bzmlFade { from { opacity: 0; } to { opacity: 1; } }
@keyframes bzmlPop { from { opacity: 0; transform: translateY(8px) scale(0.98); } to { opacity: 1; transform: none; } }

/* ============================ EXTENDED UI: DRAG-DROP UPLOAD ============================ */
#bzml-drop-overlay {
    position: fixed; inset: 0; z-index: 55; display: none;
    align-items: center; justify-content: center;
    background: rgba(0,0,0,0.55); backdrop-filter: blur(3px);
    pointer-events: none;
}
#bzml-drop-overlay.active { display: flex; }
.bzml-drop-inner {
    border: 2px dashed var(--primary); border-radius: 1rem;
    padding: 3rem 4rem; text-align: center; color: #fff;
    font-size: 1rem; font-weight: 600; background: rgba(0,0,0,0.4);
}
.bzml-drop-icon { font-size: 2.5rem; margin-bottom: 0.6rem; color: var(--primary); }

/* ============================ EXTENDED UI: ASSET VIEWER ============================ */
.bzml-viewer-head { display: flex; align-items: center; justify-content: space-between; gap: 1rem; margin-bottom: 1rem; }
.bzml-viewer-name { font-weight: 600; font-size: 0.9rem; color: var(--foreground); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.bzml-viewer-tools { display: flex; gap: 0.4rem; flex-shrink: 0; }
.bzml-modal-card:has(.bzml-viewer-media), .bzml-modal-card:has(.bzml-viewer-frame) { max-width: 56rem; }
.bzml-viewer-media { display: block; max-width: 100%; max-height: 70vh; margin: 0 auto; border-radius: 0.6rem; }
.bzml-viewer-frame { width: 100%; height: 70vh; border: 1px solid var(--border); border-radius: 0.6rem; background: #fff; }
.bzml-viewer-audio { padding: 2rem; text-align: center; }
.bzml-viewer-audio audio { width: 100%; }
.bzml-viewer-fallback { padding: 3rem; text-align: center; color: var(--muted-foreground); font-size: 0.85rem; }

/* Fullscreen viewer: the container is promoted to the browser's fullscreen element. Fill the screen
   with a dark backdrop and scale the media up to the available space. */
.bzml-viewer:fullscreen {
    background: #000;
    padding: 1rem 1.25rem;
    display: flex;
    flex-direction: column;
    width: 100vw;
    height: 100vh;
}
.bzml-viewer:fullscreen .bzml-viewer-media {
    max-width: 100%;
    max-height: calc(100vh - 4rem);
    margin: auto;
}
.bzml-viewer:fullscreen .bzml-viewer-frame {
    height: calc(100vh - 4rem);
}
.bzml-viewer:-webkit-full-screen {
    background: #000;
    width: 100vw;
    height: 100vh;
}

/* ============================ EXTENDED UI: CONNECTION BADGE ============================ */
.conn-badge { display: inline-flex; align-items: center; gap: 0.35rem; font-size: 0.68rem; font-weight: 600; padding: 0.2rem 0.55rem; border-radius: 9999px; }
.conn-badge::before { content: ""; width: 0.45rem; height: 0.45rem; border-radius: 9999px; background: currentColor; }
.conn-online { color: #10b981; background: rgba(16,185,129,0.12); }
.conn-offline { color: #94a3b8; background: rgba(148,163,184,0.12); }

/* Multi-connection sidebar list items. */
.conn-item {
    display: flex; align-items: center; justify-content: space-between; gap: 0.4rem;
    padding: 0.35rem 0.5rem; border-radius: 0.5rem;
    border: 1px solid transparent; transition: background 0.15s var(--ease-standard);
}
.conn-item:hover { background: var(--muted); }
.conn-item-active { background: rgba(16,185,129,0.08); border-color: rgba(16,185,129,0.35); }
.conn-item-main { display: flex; align-items: center; gap: 0.45rem; min-width: 0; flex: 1; cursor: pointer; }
.conn-item-dot { width: 0.45rem; height: 0.45rem; border-radius: 9999px; background: var(--muted-foreground); flex-shrink: 0; }
.conn-item-dot-on { background: #10b981; box-shadow: 0 0 6px rgba(16,185,129,0.7); }
.conn-item-name { font-size: 0.72rem; font-weight: 500; color: var(--foreground); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.conn-item-actions { display: flex; align-items: center; gap: 0.25rem; flex-shrink: 0; }
.conn-item-badge { font-size: 9px; font-weight: 600; color: #10b981; text-transform: uppercase; letter-spacing: 0.05em; }
.conn-item-btn {
    font-size: 10px; padding: 0.1rem 0.4rem; border-radius: 0.35rem;
    background: var(--muted); border: 1px solid var(--border); color: var(--muted-foreground);
    cursor: pointer; transition: all 0.15s var(--ease-standard);
}
.conn-item-btn:hover { color: var(--foreground); border-color: var(--primary); }
.conn-item-btn-danger:hover { color: #f87171; border-color: #f87171; }

/* ============================ EXTENDED UI: SPLASH / BOOT ============================ */
/* Faithful port of project(1): the canvas fills the screen and paints its own dark/light
   background (#05060f / #f4f0ea), wordmark, streaks, ring, labels and star. This layer only
   provides the full-screen overlay, the canvas sizing, the bottom-centre light/dark toggle
   (styled inline by the script, matching the original), and the loading bar. */
#bzml-splash {
    position: fixed; inset: 0; z-index: 80;
    background: #05060f;              /* matches the canvas dark background to avoid any flash */
    transition: opacity 0.6s ease;
}
#bzml-splash.bzml-splash-hide { opacity: 0; }
#bzml-splash-canvas {
    position: absolute; inset: 0;
    width: 100%; height: 100%; display: block;
    image-rendering: crisp-edges;
}
/* Bottom-centre pill toggle (positioning here; colours are set inline by the script). */
#bzml-splash-toggle {
    position: absolute; bottom: 1.5rem; left: 50%; transform: translateX(-50%);
    display: inline-flex; align-items: center; gap: 0.5rem;
    padding: 0.5rem 1rem; border-radius: 9999px;
    font-size: 0.72rem; font-weight: 500; letter-spacing: 0.15em; text-transform: uppercase;
    cursor: pointer; -webkit-backdrop-filter: blur(8px); backdrop-filter: blur(8px);
    transition: all 0.3s ease; z-index: 2;
}
/* Slim loading bar just above the toggle. */
#bzml-splash-bar {
    position: absolute; bottom: 4.2rem; left: 50%; transform: translateX(-50%);
    width: 200px; height: 3px; border-radius: 9999px;
    background: rgba(255,255,255,0.12); overflow: hidden; z-index: 2;
}
#bzml-splash-bar span {
    display: block; height: 100%; width: 40%; border-radius: 9999px;
    background: linear-gradient(90deg, rgba(255,110,40,0.4), rgba(255,110,40,1), rgba(255,110,40,0.4));
    animation: bzmlLoad 1.1s ease-in-out infinite;
}
@keyframes bzmlLoad { 0% { transform: translateX(-120%); } 100% { transform: translateX(320%); } }

/* ============================ EXTENDED UI: MODEL DOWNLOAD PROGRESS ============================ */
.model-dl-progress { display: flex; align-items: center; gap: 0.4rem; min-width: 92px; }
.model-dl-track { flex: 1; height: 5px; border-radius: 9999px; background: var(--muted); overflow: hidden; }
.model-dl-bar {
    height: 100%; border-radius: 9999px; background: var(--primary);
    width: 0%; transition: width 0.4s var(--ease-standard);
}
.model-dl-pct { font-size: 9px; font-weight: 600; color: var(--muted-foreground); min-width: 26px; text-align: right; }
"#
}
