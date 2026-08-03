# Changelog

All notable changes to the BZML engine are documented here.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

The section header for a release must be `## [X.Y.Z] - YYYY-MM-DD`; the release workflow
extracts the body of the matching section as the GitHub Release notes.

## [Unreleased]

### Added
- **Real local Stable Diffusion inference via Candle.** When a downloaded local Hugging Face model
  is selected, the native engine now runs an actual SD v1.5 pipeline in pure Rust (CLIP text
  encoder → U-Net denoising loop with classifier-free guidance → VAE decode → PNG), using
  candle-transformers. Weights are resolved from the model directory in the standard diffusers
  layout; if any file is missing or loading fails, it falls back cleanly to the procedural
  synthesizer. The model downloader now inspects the repo's actual file listing (via the HF API),
  matches each SD component (text_encoder / unet / vae as safetensors, preferring full precision
  over fp16) against what really exists, downloads the tokenizer (from the repo or the canonical
  CLIP repo), and organizes everything into the fixed diffusers layout the engine reads — instead of
  guessing a single filename.
- **Model selection for generation.** Registered models can now actually be chosen when generating:
  a model dropdown in the Generate modal and on each card's "Generate Variation", populated from a
  new `GET /api/v1/models/list` endpoint. The selected model is threaded through the batcher to the
  worker, which routes accordingly (external-API models → cloud provider; local models → native
  engine) and records the chosen model in the asset's provenance. Previously registration and
  generation were disconnected — the registry was display-only.
- **Multiple simultaneous B2 connections**: a connection registry holds several live buckets at
  once, each addressable by id, with one active. New endpoints list/activate/disconnect connections
  (`GET /api/v1/connections`, `POST /api/v1/connections/{id}/activate`,
  `DELETE /api/v1/connections/{id}`); the sidebar shows all connections with switch/disconnect
  controls. The active connection is used by handlers and the batcher.
- `Makefile` with targets for build, tests, Tauri desktop, Docker, lint/format, and releases.
- Criterion **benchmark suite** (`benches/`): image generation (by resolution and prompt length),
  SHA-256 hashing (by payload size), and the multi-connection registry (active-client lookup,
  switch, list, insert). A `bench.yml` workflow runs them in CI and uploads the HTML reports.
- Public `bzml::util::sha256_hex` (moved out of the upload handler) for reuse and benchmarking.
- Offline procedural image synthesizer as the default generator (deterministic, prompt-seeded);
  real Candle/CLIP path retained for weights-backed deployments.
- Real Backblaze **Genblaze** SDK integration in the Python worker (multi-provider: OpenAI, GMICloud,
  Replicate, ElevenLabs, Google, Runway, Luma, Stability), verified against `genblaze-core`.
- Runtime bucket connection from the UI (`/api/v1/connection`) — connect without a `.env` file;
  the storage client is hot-swappable and shared with the batcher.
- Multipart uploads (`/api/v1/upload`) with drag-and-drop and content-sniffed MIME detection.
- In-UI multi-format viewer (image/video/audio/PDF) and provenance/lineage inspection
  (`/api/v1/lineage/{key}`) instead of opening a new browser tab.
- Real-time model-download progress via `/api/v1/models/{id}/status` polling, and a guard that
  rejects duplicate concurrent downloads (`409`).
- Faithful port of the standalone `project(1)` canvas boot/splash screen (served by Axum, no Node.js)
  with light/dark variants and a loading bar.
- In-app modal system replacing native `alert`/`confirm`/`prompt`.
- `.env.example`, CI workflow (`ci.yml`), Terraform workflow (`terraform.yml`), and this changelog.
- HTTP integration test suite (`tests/integration.rs`).

### Changed
- `Dockerfile` now builds on Debian slim (`python:3.11-slim-bookworm`) and installs the Genblaze
  worker `requirements.txt` — the compiled deps (pydantic-core, Pillow, ...) install from prebuilt
  manylinux wheels, which fail on Alpine/musl. Adds a `/health` HEALTHCHECK and `.dockerignore`.
- CI now builds the **Tauri desktop app** (native installers for Linux, macOS arm64/x64, Windows)
  via `tauri-apps/tauri-action`, attaching installers to tagged releases.
- Completed the Tauri v2 crate: added `src-tauri/Cargo.toml`, `build.rs`, an icon set, a static
  `frontend-dist` placeholder, and updated the desktop bootstrap to the hot-swappable storage API.
- PyInstaller worker freeze now installs from `adapters/python/requirements.txt` (was looking at a
  non-existent root path) and collects the dynamically-imported genblaze provider submodules.
- Docker images now publish semver moving tags (`:latest`, `:MAJOR.MINOR`, `:MAJOR`) plus the exact
  version, and a rolling `:edge` for untagged default-branch pushes.
- GitHub Releases are cut only on version tags (no more `release-<sha>` clutter).

### Fixed
- **In-UI viewer gained a Fullscreen button** and Generate / Generate Variation now pop the result
  open automatically so you see the generated media immediately.
- **Provenance failed for freshly-generated assets even though they had lineage** — lineage is now
  mirrored to the local store even when a B2 bucket is connected, and the lineage endpoint falls
  back to it on any B2 miss or error (previously a transient B2 read error returned 502).
- **Compact-mode action buttons** given maximum stacking priority (isolated context + max z-index +
  mousedown guard) so nothing can intercept their clicks.
- **Per-card model dropdown now refreshes** so newly-downloaded models become selectable instead of
  staying stuck on "not downloaded".
- **Linux desktop blank window / "Protocol error dispatching to Wayland display"** — the desktop
  binary disables WebKitGTK's DMABUF renderer + compositing on Linux by default (overridable).
- **Generation with a selected local model failed with "Invalid Checksum: SHA-256 must be exactly
  64 hex"** — the native worker was using a truncated custom hash. It now uses the real 64-hex
  SHA-256, so generating with a local model succeeds.
- **Error toasts were hidden behind the Settings modal blur** — the toast container sat below the
  modal in the stacking order. Raised it above all modals so error notifications are always visible.
- **AppImage build failure on Arch / non-Ubuntu** (`failed to run linuxdeploy`): the default bundle
  targets are now `deb` + `rpm` (which build everywhere), so `make tauri-build` works on Arch. CI
  still builds the portable AppImage on the Ubuntu runner (with `libfuse2` + `NO_STRIP`).
- **Per-card "Generate Variation" model dropdowns only showed "Default"** — they weren't being
  repopulated after HTMX swaps; now filled on boot and after every grid update.
- **Compact-mode action buttons**: hardened so a click on the row's action bar can never be captured
  as a row selection (stops the mousedown from reaching the selection gesture).
- **Model download 404 for non-SD "text to image" models** (e.g. TAESD, a standalone VAE): the
  downloader assumed every text-to-image model had the full SD `unet/text_encoder/vae` layout and
  404'd when it didn't. It now checks the repo's actual file listing and only uses the SD-layout
  download when both `unet/` and `text_encoder/` exist, otherwise falling back to a single-file
  download so registration/download still succeeds.
- **Icon buttons (open / properties / copy) still unresponsive in compact (list) view**: clicks were
  being captured as row selection because the list started in selection mode. The selection gesture
  now explicitly ignores clicks inside the per-row action bar and the variation form.
- **Error notifications**: failed actions (Generate, Generate Variation, Register Model, downloads,
  uploads) now show a clear toast describing the problem (unregistered model, unavailable/unconnected
  API, duplicate name, server unreachable, etc.) instead of failing silently or swapping an error
  fragment into the page.
- Added `make tauri-build-deb` / `tauri-build-appimage` targets and notes, since AppImage bundling
  (linuxdeploy) commonly fails in containers/CI; the .deb build sidesteps it.
- **Tauri desktop build failed** with `failed to read version JSON file` — `tauri.conf.json` had
  `"version": "../Cargo.toml"`, but Tauri treats `version` as a semver string or a `package.json`
  path. Removed the field so it falls back to the crate version in `src-tauri/Cargo.toml`.
- **Provenance returned `502 Bad Gateway` for synced (non-generated) assets.** A missing lineage
  sidecar was mis-classified: the S3 "not found" error was detected by fragile string matching that
  Backblaze B2's responses slipped past, so `download_object` returned a generic API error (→ 502)
  instead of not-found (→ 404). Now uses the SDK's typed error (`is_no_such_key`) plus the raw error
  code, so absent objects correctly yield 404 and the UI shows "no provenance record".
- **Opening the Model Manager repeatedly stacked modals**, so registering a model fired the POST
  many times (each stacked form submitted). The trigger now removes any existing modal first.
- Duplicate model registration now shows a clear styled message instead of a raw error string.
- **Icon buttons (open / properties / copy) didn't respond in compact (list) view** — inner SVGs
  could become the click target; `pointer-events: none` on button icons ensures the button fires.
- Removed an unused config helper that produced a dead-code warning.
- **Generation, viewing, and provenance now work fully offline (no B2 bucket).** Previously, without
  a connected bucket, generated bytes were discarded and `open`/`lineage` returned `503`, so "nothing
  generated" and provenance showed "could not load". Added an on-disk `LocalStore`: the batcher writes
  generated assets + lineage locally when no bucket is connected, and `open`/`lineage`/`upload` fall
  back to it.
- **Added a "Generate" button** so assets can be created from a prompt with an empty library —
  previously generation could only be triggered on already-selected existing assets, so a fresh
  install with no assets had no way to generate anything.
- `make tauri-build` failed with "no such command: tauri" — the Tauri CLI is the `tauri-cli` crate
  (binary `cargo-tauri`), not `cargo-tauri`. `tauri-deps` now installs it correctly and the
  build/dev targets depend on it so it's auto-installed.
- Generation previously produced a solid black image (stub); it now renders real, varied output.
- Terraform lifecycle rule that would hide/delete live media (`days_from_upload_to_hiding = 0`) —
  now keeps current files forever and cleans superseded versions after 30 days.
- Server port bounds validation (port `0` is rejected).

## [0.1.0] - 2026-01-01

### Added
- Initial BZML engine: Axum server, multi-tier cache (quick_cache + fjall), Backblaze B2 storage
  client, dynamic request batcher, Python worker orchestration, HTMX UI, and model registry.

[Unreleased]: https://github.com/artiprice/bzml/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/artiprice/bzml/releases/tag/v0.1.0
