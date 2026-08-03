#!/usr/bin/env python3
"""BZML Genblaze Cloud Worker Adapter.

Executes a single generative-media step through the **real** Backblaze Genblaze SDK
(https://github.com/backblaze-labs/genblaze) and prints a JSON payload on stdout that matches the
Rust ``WorkerResult`` domain type. The Rust engine owns the single Backblaze B2 upload path, so this
worker deliberately generates media into a local ``output_dir`` and hands the raw bytes back as
base64 — it never talks to B2 itself.

Real SDK facts this adapter relies on (verified against the published PyPI/GitHub docs):

* Imports: ``from genblaze_core import Modality, Pipeline`` and provider classes such as
  ``from genblaze_openai import DalleProvider, SoraProvider, OpenAITTSProvider``.
* ``Pipeline("name").step(provider, model=..., prompt=..., modality=Modality.X, **params).run(timeout=...)``
  returns a ``(run, manifest)`` tuple.
* ``run.steps[0].assets[0]`` exposes ``.url`` (which may be a local ``file://`` path when ``output_dir``
  is set, a provider CDN URL, or a B2 URL when a sink is used), ``.sha256`` and ``.mime_type``.
* ``manifest.canonical_hash`` / ``manifest.verify()`` give provenance integrity.
* Provider credentials come from environment variables (``OPENAI_API_KEY``, ``GMI_API_KEY``,
  ``REPLICATE_API_TOKEN``, ``ELEVENLABS_API_KEY``, ``GEMINI_API_KEY``, ``RUNWAYML_API_SECRET``,
  ``LUMAAI_API_KEY``, ``STABILITY_API_KEY``).

Exit codes: 0 on success (JSON on stdout), non-zero on failure (human-readable reason on stderr).
"""

from __future__ import annotations

import argparse
import base64
import hashlib
import json
import os
import sys
import time
import urllib.parse
import urllib.request

# ---------------------------------------------------------------------------
# Genblaze core (required). Provider adapters are imported lazily/defensively.
# ---------------------------------------------------------------------------
try:
    from genblaze_core import Modality, Pipeline

    GENBLAZE_CORE_AVAILABLE = True
except ImportError:
    GENBLAZE_CORE_AVAILABLE = False


# Provider availability is probed lazily inside ``build_step`` so a missing optional adapter never
# breaks import of this module (which the Rust orchestrator validates as an existence check).
def _try_import(module: str, names: tuple[str, ...]):
    """Import ``names`` from ``module``; return a dict of name->obj or an empty dict on failure."""
    try:
        mod = __import__(module, fromlist=list(names))
        return {name: getattr(mod, name) for name in names if hasattr(mod, name)}
    except ImportError:
        return {}


def _is_valid_credential(val: str | None) -> bool:
    """Returns True if val is non-empty and does not contain standard placeholder strings."""
    if not val:
        return False
    trimmed = val.strip().lower()
    if (
        not trimmed
        or trimmed.startswith("your_")
        or trimmed.startswith("your-")
        or trimmed.startswith("<")
        or "placeholder" in trimmed
        or "change_me" in trimmed
    ):
        return False
    return True


def build_step(transformation: str, output_dir: str, custom_api_key: str | None):
    """Selects a concrete Genblaze provider + model for the requested transformation.

    Returns a tuple ``(provider_name, provider, model, modality, extra_params, ext, mime, kind,
    width, height, duration)``. Raises ``RuntimeError`` if no provider credentials are available for
    the requested modality.
    """
    # --- VIDEO ---------------------------------------------------------------
    if transformation == "video_teaser_5s":
        openai = _try_import("genblaze_openai", ("SoraProvider",))
        gmi = _try_import("genblaze_gmicloud", ("GMICloudVideoProvider",))
        runway = _try_import("genblaze_runway", ("RunwayProvider",))
        luma = _try_import("genblaze_luma", ("LumaProvider",))

        if "SoraProvider" in openai and _is_valid_credential(os.getenv("OPENAI_API_KEY")):
            return (
                "OpenAI Sora",
                openai["SoraProvider"](output_dir=output_dir),
                "sora-2",
                Modality.VIDEO,
                {"seconds": 5, "size": "1280x720"},
                "mp4",
                "video/mp4",
                "video",
                1280,
                720,
                5,
            )
        if "GMICloudVideoProvider" in gmi and (_is_valid_credential(os.getenv("GMI_API_KEY")) or _is_valid_credential(custom_api_key)):
            return (
                "GMI Cloud Video",
                gmi["GMICloudVideoProvider"](output_dir=output_dir, api_key=custom_api_key),
                "Kling-Image2Video-V2.1-Master",
                Modality.VIDEO,
                {"duration": 5, "aspect_ratio": "16:9"},
                "mp4",
                "video/mp4",
                "video",
                1280,
                720,
                5,
            )
        if "RunwayProvider" in runway and _is_valid_credential(os.getenv("RUNWAYML_API_SECRET")):
            return (
                "Runway Gen-4",
                runway["RunwayProvider"](output_dir=output_dir),
                "gen4_turbo",
                Modality.VIDEO,
                {"duration": 5},
                "mp4",
                "video/mp4",
                "video",
                1280,
                720,
                5,
            )
        if "LumaProvider" in luma and _is_valid_credential(os.getenv("LUMAAI_API_KEY")):
            return (
                "Luma Dream Machine",
                luma["LumaProvider"](output_dir=output_dir),
                "ray-2",
                Modality.VIDEO,
                {},
                "mp4",
                "video/mp4",
                "video",
                1280,
                720,
                5,
            )
        raise RuntimeError(
            "No video provider credentials found (set OPENAI_API_KEY, GMI_API_KEY, "
            "RUNWAYML_API_SECRET, or LUMAAI_API_KEY)."
        )

    # --- AUDIO ---------------------------------------------------------------
    if transformation == "audio_voiceover":
        eleven = _try_import("genblaze_elevenlabs", ("ElevenLabsTTSProvider",))
        stability = _try_import("genblaze_stability_audio", ("StabilityAudioProvider",))
        openai = _try_import("genblaze_openai", ("OpenAITTSProvider",))
        gmi = _try_import("genblaze_gmicloud", ("GMICloudAudioProvider",))

        if "ElevenLabsTTSProvider" in eleven and _is_valid_credential(os.getenv("ELEVENLABS_API_KEY")):
            return (
                "ElevenLabs TTS",
                eleven["ElevenLabsTTSProvider"](output_dir=output_dir),
                "eleven_v3",
                Modality.AUDIO,
                {"voice_id": "JBFqnCBsd6RMkjVDRZzb"},
                "mp3",
                "audio/mpeg",
                "audio",
                None,
                None,
                10,
            )
        if "OpenAITTSProvider" in openai and _is_valid_credential(os.getenv("OPENAI_API_KEY")):
            return (
                "OpenAI TTS",
                openai["OpenAITTSProvider"](output_dir=output_dir),
                "tts-1-hd",
                Modality.AUDIO,
                {"voice": "nova", "response_format": "mp3"},
                "mp3",
                "audio/mpeg",
                "audio",
                None,
                None,
                10,
            )
        if "StabilityAudioProvider" in stability and _is_valid_credential(os.getenv("STABILITY_API_KEY")):
            return (
                "Stability Audio",
                stability["StabilityAudioProvider"](output_dir=output_dir),
                "stable-audio-2.5",
                Modality.AUDIO,
                {"duration": 20},
                "mp3",
                "audio/mpeg",
                "audio",
                None,
                None,
                20,
            )
        if "GMICloudAudioProvider" in gmi and (_is_valid_credential(os.getenv("GMI_API_KEY")) or _is_valid_credential(custom_api_key)):
            return (
                "GMI Cloud Audio",
                gmi["GMICloudAudioProvider"](output_dir=output_dir, api_key=custom_api_key),
                "ElevenLabs-TTS-v3",
                Modality.AUDIO,
                {},
                "mp3",
                "audio/mpeg",
                "audio",
                None,
                None,
                10,
            )
        raise RuntimeError(
            "No audio provider credentials found (set ELEVENLABS_API_KEY, OPENAI_API_KEY, "
            "STABILITY_API_KEY, or GMI_API_KEY)."
        )

    # --- IMAGE (default: outpainting_16x9 / 9x16 / background_removal / custom_remix) --------------
    if transformation == "outpainting_16x9":
        width, height, size = 1792, 1024, "1792x1024"
    elif transformation == "outpainting_9x16":
        width, height, size = 1024, 1792, "1024x1792"
    else:
        width, height, size = 1024, 1024, "1024x1024"

    openai = _try_import("genblaze_openai", ("DalleProvider",))
    gmi = _try_import("genblaze_gmicloud", ("GMICloudImageProvider",))
    replicate = _try_import("genblaze_replicate", ("ReplicateProvider",))
    google = _try_import("genblaze_google", ("GoogleImageProvider",))

    if "DalleProvider" in openai and _is_valid_credential(os.getenv("OPENAI_API_KEY")):
        return (
            "OpenAI DALL·E 3",
            openai["DalleProvider"](output_dir=output_dir),
            "dall-e-3",
            Modality.IMAGE,
            {"size": size, "quality": "hd"},
            "png",
            "image/png",
            "image",
            width,
            height,
            None,
        )
    if "GMICloudImageProvider" in gmi and (_is_valid_credential(os.getenv("GMI_API_KEY")) or _is_valid_credential(custom_api_key)):
        return (
            "GMI Cloud FLUX",
            gmi["GMICloudImageProvider"](output_dir=output_dir, api_key=custom_api_key),
            "FLUX.1-schnell",
            Modality.IMAGE,
            {},
            "png",
            "image/png",
            "image",
            width,
            height,
            None,
        )
    if "ReplicateProvider" in replicate and (_is_valid_credential(os.getenv("REPLICATE_API_TOKEN")) or _is_valid_credential(custom_api_key)):
        return (
            "Replicate FLUX",
            replicate["ReplicateProvider"](output_dir=output_dir, api_token=custom_api_key),
            "black-forest-labs/flux-schnell",
            Modality.IMAGE,
            {},
            "png",
            "image/png",
            "image",
            width,
            height,
            None,
        )
    if "GoogleImageProvider" in google and _is_valid_credential(os.getenv("GEMINI_API_KEY")):
        return (
            "Google Imagen",
            google["GoogleImageProvider"](output_dir=output_dir),
            "imagen-3.0-generate-002",
            Modality.IMAGE,
            {},
            "png",
            "image/png",
            "image",
            width,
            height,
            None,
        )
    raise RuntimeError(
        "No image provider credentials found (set OPENAI_API_KEY, GMI_API_KEY, "
        "REPLICATE_API_TOKEN, or GEMINI_API_KEY)."
    )


def read_asset_bytes(asset_url: str) -> bytes:
    """Loads the generated asset bytes from a Genblaze ``asset.url``.

    Handles the three forms the URL can take: a local filesystem path, a ``file://`` URI (both used
    when a provider is given ``output_dir``), or an ``http(s)`` CDN/B2 URL.
    """
    parsed = urllib.parse.urlparse(asset_url)
    if parsed.scheme in ("", "file"):
        local_path = urllib.request.url2pathname(parsed.path) if parsed.scheme == "file" else asset_url
        with open(local_path, "rb") as handle:
            return handle.read()
    # Remote URL (provider CDN or durable B2 URL): stream it down.
    with urllib.request.urlopen(asset_url, timeout=120) as response:  # noqa: S310 (trusted provider URL)
        return response.read()


def main() -> None:
    """CLI entry point: parse args, run one Genblaze step, print the WorkerResult JSON."""
    parser = argparse.ArgumentParser(description="BZML Genblaze Multi-Provider Worker")
    parser.add_argument("--asset-id", required=True, help="Target parent asset ID")
    parser.add_argument("--transformation", required=True, help="Transformation type")
    parser.add_argument("--prompt", required=True, help="AI prompt or instructions")
    parser.add_argument("--custom-endpoint", required=False, help="Custom API endpoint URL")
    parser.add_argument("--custom-api-key", required=False, help="Custom API key/token")
    parser.add_argument("--model-name", required=False, help="Display name of the selected model")
    parser.add_argument("--model-repo", required=False, help="HF repo id of the selected local model")
    parser.add_argument("--bucket", required=False, help="Override B2 bucket name for the record")

    args = parser.parse_args()
    start_time = time.time()

    if not GENBLAZE_CORE_AVAILABLE:
        sys.stderr.write(
            "[genblaze_worker] Fatal: genblaze-core is not installed. "
            "Run `pip install genblaze` (or `genblaze[all]`) in the worker environment.\n"
        )
        sys.exit(2)

    child_asset_id = f"gen_{args.asset_id}_{int(start_time)}"
    bucket = args.bucket or os.getenv("B2_BUCKET_NAME") or os.getenv("B2_BUCKET") or "bzml-media-bucket-prod"
    output_dir = os.path.join("/tmp", f"genblaze_{child_asset_id}")
    os.makedirs(output_dir, exist_ok=True)

    try:
        (
            provider_name,
            provider,
            model,
            modality,
            extra_params,
            ext,
            mime_type,
            kind,
            width,
            height,
            duration,
        ) = build_step(args.transformation, output_dir, args.custom_api_key)

        # Build and run a single-step Genblaze pipeline. No sink is passed — the provider writes to
        # ``output_dir`` and the Rust engine performs the actual B2 upload.
        # ``raise_on_failure=True`` makes a failed provider step raise (caught below) rather than
        # returning a "failed" run — and is the behaviour genblaze-core 0.4.0 makes the default.
        run, manifest = (
            Pipeline(f"bzml-{child_asset_id}")
            .step(provider, model=model, prompt=args.prompt, modality=modality, **extra_params)
            .run(timeout=int(os.getenv("WORKER_TIMEOUT_SECS", "300")), raise_on_failure=True)
        )

        asset = run.steps[0].assets[0]
        file_bytes = read_asset_bytes(asset.url)

        execution_latency_ms = int((time.time() - start_time) * 1000)
        # Prefer the SHA-256 the SDK computed; recompute from bytes if absent.
        checksum = getattr(asset, "sha256", None) or hashlib.sha256(file_bytes).hexdigest()
        canonical_hash = getattr(manifest, "canonical_hash", None)
        provider_label = f"Genblaze ({provider_name})"
        if canonical_hash:
            provider_label = f"{provider_label} · manifest {canonical_hash[:12]}"

        b2_key = f"generated/{child_asset_id}.{ext}"
        result_payload = {
            "asset": {
                "id": child_asset_id,
                "b2_bucket": bucket,
                "b2_key": b2_key,
                "filename": f"{child_asset_id}.{ext}",
                "kind": kind,
                "metadata": {
                    "width": width,
                    "height": height,
                    "duration_secs": duration,
                    "mime_type": mime_type,
                    "content_length_bytes": len(file_bytes),
                    "sha256_checksum": checksum,
                },
                "created_at_unix_timestamp": int(start_time),
            },
            "lineage": {
                "asset_id": child_asset_id,
                "parent_asset_id": args.asset_id,
                "b2_bucket": bucket,
                "b2_key": b2_key,
                "transformation_type": args.transformation,
                "ai_provider": provider_label,
                "prompt": args.prompt,
                "generated_at_unix_timestamp": int(start_time),
                "execution_latency_ms": execution_latency_ms,
                "checksum_sha256": checksum,
            },
            "file_content_base64": base64.b64encode(file_bytes).decode("ascii"),
        }

        sys.stdout.write(json.dumps(result_payload))
        sys.stdout.flush()
        sys.exit(0)

    except Exception as exc:  # noqa: BLE001 (top-level worker boundary: report and exit non-zero)
        sys.stderr.write(f"[genblaze_worker] Pipeline execution failed: {exc}\n")
        sys.exit(1)


if __name__ == "__main__":
    main()
