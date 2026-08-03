//! # Model Manager View Partial
//!
//! HTMX modal component allowing live selection between multiple models and API targets,
//! with dynamically synced preset chips generated straight from domain defaults.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

use crate::domain::model_registry::{ModelEntry, ModelStatus, ModelTargetKind};
use crate::domain::model_registry_default::default_model_presets;

/// Renders the Model Manager Modal with a list of registered models and dynamically generated preset chips.
#[must_use]
pub fn render_model_manager_modal(models: &[ModelEntry]) -> String {
    // Build the list of registered models with Download / Delete buttons
    let mut registered_models_html = String::new();

    if models.is_empty() {
        registered_models_html.push_str(r#"<div class="p-4 text-xs text-[var(--muted-foreground)]">No models registered yet.</div>"#);
    } else {
        for m in models {
            let (status_color, status_text) = match &m.status {
                ModelStatus::Ready => ("text-emerald-500", "Ready".to_string()),
                ModelStatus::NotDownloaded => (
                    "text-[var(--muted-foreground)]",
                    "Not Downloaded".to_string(),
                ),
                ModelStatus::Downloading { progress_pct } => {
                    ("text-blue-400", format!("Downloading ({progress_pct:.1}%)"))
                }
                ModelStatus::MissingOrUnreachable(_) => ("text-red-400", "Missing".to_string()),
                ModelStatus::Error(_) => ("text-red-500", "Error".to_string()),
            };

            let target_desc = match &m.kind {
                ModelTargetKind::LocalHuggingFace { repo_id, .. } => format!("Local HF: {repo_id}"),
                ModelTargetKind::ExternalApi { endpoint_url, .. } => format!("API: {endpoint_url}"),
            };

            // Download button + inline progress bar. The button calls startModelDownload(), which
            // disables it immediately (preventing a double-click double-download) and polls the
            // status endpoint to animate the progress bar in real time.
            let is_downloadable_local = matches!(m.kind, ModelTargetKind::LocalHuggingFace { .. });
            let initial_pct = match &m.status {
                ModelStatus::Downloading { progress_pct } => *progress_pct,
                _ => 0.0,
            };
            let is_downloading = matches!(m.status, ModelStatus::Downloading { .. });
            let show_download_btn = is_downloadable_local
                && matches!(
                    m.status,
                    ModelStatus::NotDownloaded
                        | ModelStatus::Error(_)
                        | ModelStatus::MissingOrUnreachable(_)
                );

            let download_controls = if is_downloadable_local {
                let safe_name = m.name.replace('\'', "\\'");
                let btn_hidden = if show_download_btn {
                    ""
                } else {
                    "style=\"display:none\""
                };
                let bar_hidden = if is_downloading {
                    ""
                } else {
                    "style=\"display:none\""
                };
                format!(
                    r#"<button type="button" id="dl-btn-{id}" {btn_hidden} onclick="startModelDownload('{id}', '{safe_name}')" class="btn btn-outline text-[10px] px-2 py-1 h-6">Download</button>
                    <div id="dl-progress-{id}" class="model-dl-progress" {bar_hidden}>
                        <div class="model-dl-track"><div id="dl-bar-{id}" class="model-dl-bar" style="width:{initial_pct:.1}%"></div></div>
                        <span id="dl-pct-{id}" class="model-dl-pct">{initial_pct:.0}%</span>
                    </div>"#,
                    id = m.id,
                    safe_name = safe_name,
                    btn_hidden = btn_hidden,
                    bar_hidden = bar_hidden,
                    initial_pct = initial_pct,
                )
            } else {
                String::new()
            };
            let download_btn = download_controls;

            registered_models_html.push_str(&format!(
                r#"<div class="flex items-center justify-between p-3 border-b border-[var(--border)] last:border-0">
                    <div class="min-w-0 flex-1 pr-3">
                        <div class="flex items-center gap-2 mb-0.5">
                            <span class="text-xs font-semibold truncate">{name}</span>
                            <span class="text-[9px] px-1.5 py-0.5 rounded-full bg-[var(--muted)] text-[var(--muted-foreground)] uppercase tracking-wider">{class_str}</span>
                        </div>
                        <div class="text-[10px] text-[var(--muted-foreground)] truncate">{target_desc} &bull; <span id="dl-status-{id}" class="{status_color} font-medium">{status_text}</span></div>
                    </div>
                    <div class="flex items-center gap-2 flex-none">
                        {download_btn}
                        <button type="button" hx-delete="/api/v1/models/{id}" hx-target="closest div.flex.items-center.justify-between" hx-swap="delete" class="icon-btn is-destructive w-6 h-6" title="Delete Model">
                            <svg class="w-3 h-3" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M19 7l-.867 12.142A2 2 0 0116.138 21H7.862a2 2 0 01-1.995-1.858L5 7m5 4v6m4-6v6M9 7V4a1 1 0 011-1h4a1 1 0 011 1v3M4 7h16"/></svg>
                        </button>
                    </div>
                </div>"#,
                name = m.name,
                class_str = m.class.as_str(),
                target_desc = target_desc,
                status_color = status_color,
                status_text = status_text,
                download_btn = download_btn,
                id = m.id
            ));
        }
    }

    // Dynamically build Quick Preset Chips straight from domain SSOT (default_model_presets)
    let default_presets = default_model_presets(0);
    let mut preset_chips_html = String::new();

    for preset in default_presets {
        if let ModelTargetKind::LocalHuggingFace { repo_id, .. } = preset.kind {
            let safe_name = preset.name.replace('\'', "\\'");
            preset_chips_html.push_str(&format!(
                r#"<button type="button" class="btn btn-outline text-[11px] px-2.5 py-1" onclick="fillPreset('{safe_name}', '{class_code}', '{repo_id}')">{display_name}</button>"#,
                safe_name = safe_name,
                class_code = preset.class.as_str(),
                repo_id = repo_id,
                display_name = preset.name
            ));
        }
    }

    format!(
        // Note: Using r##"..."## here to avoid collision with `hx-target="#..."`
        r##"<div id="model-manager-modal" class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/60 backdrop-blur-sm">
            <div class="surface-elevated rounded-xl max-w-2xl w-full p-6 relative overflow-hidden max-h-[90vh] flex flex-col">
                <button onclick="document.getElementById('model-manager-modal').remove()" class="icon-btn absolute right-4 top-4">✕</button>

                <h2 class="text-base font-semibold mb-1">Model & Custom API Provider Registry</h2>
                <p class="text-xs text-[var(--muted-foreground)] mb-3">
                    Manage local AI models for offline generation or add external API endpoints.
                </p>

                <!-- Quick Preset Chips Bar (Dynamically Synced with Domain Defaults) -->
                <div class="mb-4 p-3 bg-[var(--muted)] rounded-lg flex-none">
                    <span class="block text-[11px] font-bold uppercase tracking-wider text-[var(--muted-foreground)] mb-2">
                        ⚡ Quick 1-Click Presets
                    </span>
                    <div class="flex flex-wrap gap-1.5">
                        {preset_chips_html}
                    </div>
                </div>

                <div class="overflow-y-auto flex-1 pr-1 space-y-4">
                    <!-- Registered Models List (with Download / Delete buttons) -->
                    <div class="surface rounded-lg border border-[var(--border)] overflow-hidden">
                        <h3 class="text-xs font-bold uppercase p-3 bg-[var(--muted)] border-b border-[var(--border)]">Registered Models</h3>
                        <div class="divide-y divide-[var(--border)]">
                            {registered_models_html}
                        </div>
                    </div>

                    <!-- Register New Model / Custom API Form -->
                    <div class="surface p-4 rounded-lg border border-[var(--border)]">
                        <h3 class="text-xs font-bold uppercase mb-2">Register Custom Model / Endpoint</h3>
                        <form hx-post="/api/v1/models/add" hx-target="#add-model-status" class="space-y-3">
                            <div class="grid grid-cols-2 gap-3">
                                <div>
                                    <label class="block text-[11px] font-medium mb-1">Display Name (Unique)</label>
                                    <input id="form-name" type="text" name="name" placeholder="e.g. SDXS 1-Step CPU" class="field w-full px-3 py-1.5 text-xs rounded-md" required>
                                </div>
                                <div>
                                    <label class="block text-[11px] font-medium mb-1">Modality Class</label>
                                    <select id="form-class" name="class" class="field w-full px-3 py-1.5 text-xs rounded-md">
                                        <option value="text_to_image">Text to Image</option>
                                        <option value="image_to_image">Image to Image</option>
                                        <option value="image_to_video">Image to Video</option>
                                        <option value="text_to_speech">Text to Speech</option>
                                        <option value="video_to_text">Video to Text</option>
                                    </select>
                                </div>
                            </div>

                            <div class="grid grid-cols-2 gap-3">
                                <div>
                                    <label class="block text-[11px] font-medium mb-1">Target Type</label>
                                    <select name="target_type" class="field w-full px-3 py-1.5 text-xs rounded-md">
                                        <option value="local_hf">Local Hugging Face Repo</option>
                                        <option value="external_api">External Custom API</option>
                                    </select>
                                </div>
                                <div>
                                    <label class="block text-[11px] font-medium mb-1">HF Repo ID or API URL</label>
                                    <input id="form-repo" type="text" name="repo_or_url" placeholder="IDKiro/sdxs-512-dreamshaper" class="field w-full px-3 py-1.5 text-xs rounded-md" required>
                                </div>
                            </div>

                            <div id="add-model-status"></div>
                            <button type="submit" class="btn btn-primary w-full py-2 text-xs">Register Model / API</button>
                        </form>
                    </div>
                </div>
            </div>
            <script>
                function fillPreset(name, modalityClass, repo) {{
                    var n = document.getElementById('form-name');
                    var c = document.getElementById('form-class');
                    var r = document.getElementById('form-repo');
                    if (n) n.value = name;
                    if (c) c.value = modalityClass;
                    if (r) r.value = repo;
                }}

                // Track in-flight polls so we never start two pollers for the same model.
                window.__bzmlModelPolls = window.__bzmlModelPolls || {{}};

                async function startModelDownload(id, name) {{
                    var btn = document.getElementById('dl-btn-' + id);
                    // Guard: if already downloading (button hidden/disabled), ignore the extra click.
                    if (btn && btn.dataset.busy === '1') return;
                    if (btn) {{ btn.dataset.busy = '1'; btn.disabled = true; btn.style.display = 'none'; }}

                    var progress = document.getElementById('dl-progress-' + id);
                    if (progress) progress.style.display = 'flex';
                    setModelProgress(id, 0);
                    if (typeof showToast === 'function') showToast('Download started for ' + name + '...');

                    try {{
                        var res = await fetch('/api/v1/models/download/' + id, {{ method: 'POST' }});
                        if (res.status === 409) {{
                            // Already downloading/ready elsewhere — just attach the poller.
                            pollModelStatus(id, name);
                            return;
                        }}
                        if (!res.ok) {{
                            var msg = await res.text();
                            if (typeof showToast === 'function') showToast('Download failed: ' + msg, 'error');
                            resetModelDownloadButton(id);
                            return;
                        }}
                        pollModelStatus(id, name);
                    }} catch (err) {{
                        if (typeof showToast === 'function') showToast('Download error: ' + err.message, 'error');
                        resetModelDownloadButton(id);
                    }}
                }}

                function setModelProgress(id, pct) {{
                    var bar = document.getElementById('dl-bar-' + id);
                    var label = document.getElementById('dl-pct-' + id);
                    var clamped = Math.max(0, Math.min(100, pct));
                    if (bar) bar.style.width = clamped.toFixed(1) + '%';
                    if (label) label.textContent = Math.round(clamped) + '%';
                }}

                function resetModelDownloadButton(id) {{
                    var btn = document.getElementById('dl-btn-' + id);
                    var progress = document.getElementById('dl-progress-' + id);
                    if (btn) {{ btn.dataset.busy = ''; btn.disabled = false; btn.style.display = ''; }}
                    if (progress) progress.style.display = 'none';
                }}

                function pollModelStatus(id, name) {{
                    if (window.__bzmlModelPolls[id]) return; // already polling
                    window.__bzmlModelPolls[id] = true;

                    var tick = async function () {{
                        try {{
                            var res = await fetch('/api/v1/models/' + id + '/status');
                            if (!res.ok) throw new Error('status ' + res.status);
                            var s = await res.json();
                            var statusEl = document.getElementById('dl-status-' + id);

                            if (s.status === 'downloading') {{
                                var pct = s.progress_pct || 0;
                                setModelProgress(id, pct);
                                if (statusEl) {{ statusEl.textContent = 'Downloading (' + pct.toFixed(1) + '%)'; statusEl.className = 'text-blue-400 font-medium'; }}
                                setTimeout(tick, 700);
                            }} else if (s.status === 'ready') {{
                                setModelProgress(id, 100);
                                if (statusEl) {{ statusEl.textContent = 'Ready'; statusEl.className = 'text-emerald-500 font-medium'; }}
                                var progress = document.getElementById('dl-progress-' + id);
                                if (progress) setTimeout(function () {{ progress.style.display = 'none'; }}, 800);
                                window.__bzmlModelPolls[id] = false;
                                if (typeof showToast === 'function') showToast((name || 'Model') + ' is ready.');
                            }} else if (s.status === 'error' || s.status === 'missing') {{
                                if (statusEl) {{ statusEl.textContent = s.status === 'error' ? 'Error' : 'Missing'; statusEl.className = 'text-red-500 font-medium'; }}
                                resetModelDownloadButton(id);
                                window.__bzmlModelPolls[id] = false;
                                if (typeof showToast === 'function' && s.message) showToast('Download failed: ' + s.message, 'error');
                            }} else {{
                                // not_downloaded
                                resetModelDownloadButton(id);
                                window.__bzmlModelPolls[id] = false;
                            }}
                        }} catch (e) {{
                            // Transient error — retry a couple of times then give up gracefully.
                            setTimeout(tick, 1500);
                        }}
                    }};
                    tick();
                }}

                // On modal open, resume polling for any model already mid-download so the bar keeps
                // moving in real time even across modal reopens.
                (function resumeActiveDownloads() {{
                    document.querySelectorAll('[id^="dl-progress-"]').forEach(function (el) {{
                        if (el.style.display !== 'none') {{
                            var id = el.id.replace('dl-progress-', '');
                            var btn = document.getElementById('dl-btn-' + id);
                            if (btn) {{ btn.dataset.busy = '1'; btn.disabled = true; btn.style.display = 'none'; }}
                            pollModelStatus(id, '');
                        }}
                    }});
                }})();
            </script>
        </div>"##
    )
}
