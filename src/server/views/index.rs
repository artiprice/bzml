//! # Primary SPA Shell Page Renderer
//!
//! Assembles the master Single Page Application HTML document: an early inline theme-resolution
//! script (to avoid a light/dark flash of unstyled content), the sticky liquid-glass header, the
//! left sidebar (storage connections + FAQ), the functional library toolbar, the HTMX asset
//! grid, and the floating batch-selection bar — in the flat shadcn/ui visual language.

#![forbid(unsafe_code)]

use super::components::{
    render_header_component, render_selection_bar_component, render_sidebar_component,
    render_skeleton_grid_component, render_toolbar_component,
};
use super::interactions::get_extended_scripts;
use super::script::get_global_scripts;
use super::styles::get_global_styles;

/// Renders the primary Single Page Application HTML master shell.
#[must_use]
pub fn render_index_page() -> String {
    let global_css = get_global_styles();
    let global_js = get_global_scripts();
    let extended_js = get_extended_scripts();

    let header_html = render_header_component();
    let sidebar_html = render_sidebar_component();
    let toolbar_html = render_toolbar_component();
    let selection_bar_html = render_selection_bar_component();
    let skeleton_html = render_skeleton_grid_component();

    format!(
        r##"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>BZML — Media Library</title>

    <!-- Resolve the color theme before first paint (localStorage, falling back to the OS
         preference) so switching pages never flashes the wrong theme. -->
    <script>
        (function () {{
            var stored = null;
            try {{ stored = localStorage.getItem('bzml-theme'); }} catch (e) {{ /* storage unavailable */ }}
            var theme = stored || (window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light');
            document.documentElement.setAttribute('data-theme', theme);
        }})();
    </script>

    <!-- External HTMX 1.9.10 Engine, Tailwind CSS & Inter Typeface -->
    <script src="https://unpkg.com/htmx.org@1.9.10"></script>
    <script src="https://cdn.tailwindcss.com"></script>
    <link rel="preconnect" href="https://fonts.googleapis.com">
    <link rel="preconnect" href="https://fonts.gstatic.com" crossorigin>
    <link href="https://fonts.googleapis.com/css2?family=Inter:wght@400;500;600;700&display=swap" rel="stylesheet">

    <!-- shadcn/ui-Style Embedded Stylesheet -->
    <style>
        {}
    </style>
</head>
<body class="min-h-screen text-[var(--foreground)] antialiased">

    <div class="app-shell">
        <!-- Left Sidebar: Storage Connections + FAQ -->
        {}

        <!-- Mobile-only tap-to-close scrim behind the off-canvas sidebar -->
        <div class="sidebar-backdrop" onclick="toggleSidebar()"></div>

        <div class="app-main">
            <!-- Sticky Liquid-Glass Header -->
            {}

            <!-- Main Content Container -->
            <main class="max-w-[1800px] w-full mx-auto px-5 py-4 pb-24">

                <!-- Library Toolbar: Search, Kind Filters, Sort, View Mode -->
                {}

                <!-- Dynamic HTMX Asset Grid (shimmering skeleton until the initial load resolves) -->
                <div id="asset-grid" class="asset-grid grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-4 xl:grid-cols-5 gap-4">
                    {}
                </div>

            </main>
        </div>
    </div>

    <!-- Toast Notification Container -->
    <div id="toast-container" class="fixed bottom-6 right-6 space-y-3 pointer-events-none" style="z-index: 100;"></div>

    <!-- Floating Batch-Selection Action Bar -->
    {}

    <!-- Client-Side Interactive JavaScript Bundle -->
    <script>
        {}
    </script>

    <!-- Extended Interactions: modals, connection, upload, viewer, lineage, splash -->
    <script>
        {}
    </script>
</body>
</html>"##,
        global_css,
        sidebar_html,
        header_html,
        toolbar_html,
        skeleton_html,
        selection_bar_html,
        global_js,
        extended_js
    )
}
