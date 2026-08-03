# =========================================================
# BZML Runtime Image (Debian slim)
#
# Debian (glibc) is used instead of Alpine because the Genblaze SDK pulls in compiled
# dependencies (pydantic-core, Pillow, ...) that ship prebuilt *manylinux* wheels — those
# install cleanly on Debian but would need to be compiled from source on Alpine's musl,
# dragging in a full Rust/C toolchain and often failing. The Rust engine binary is built
# with the static `x86_64-unknown-linux-musl` target, so it runs fine here regardless.
# =========================================================
FROM python:3.11-slim-bookworm

WORKDIR /app

ENV PYTHONUNBUFFERED=1 \
    PYTHONDONTWRITEBYTECODE=1 \
    PIP_NO_CACHE_DIR=1 \
    PIP_DISABLE_PIP_VERSION_CHECK=1

# Minimal runtime OS deps: TLS roots + curl for the container HEALTHCHECK. ffmpeg is included
# because the Genblaze media pipeline (and some providers) can shell out to it.
RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        ca-certificates \
        curl \
        ffmpeg \
    && rm -rf /var/lib/apt/lists/*

# Isolated virtualenv on PATH so `python`/`pip` resolve to it.
RUN python -m venv /opt/venv
ENV PATH="/opt/venv/bin:$PATH"
RUN pip install --upgrade pip

# --- Python worker dependencies (Genblaze SDK) -----------------------------------------------
# Copy only requirements first so this layer is cached and re-run only when deps change.
COPY adapters/python/requirements.txt /app/adapters/python/requirements.txt
RUN pip install --no-cache-dir -r /app/adapters/python/requirements.txt

# Now copy the worker source itself.
COPY adapters /app/adapters

# --- Rust engine binary (prebuilt static musl binary from CI) --------------------------------
COPY bzml /app/bzml
RUN chmod +x /app/bzml

# Runtime configuration is supplied via the container environment (docker run -e / --env-file,
# or a compose `environment:` block). No .env is baked in. B2 credentials are optional at boot —
# the engine starts without them and a bucket can be connected from the UI.
ENV WORKER_PYTHON_BINARY=/opt/venv/bin/python \
    WORKER_SCRIPT_PATH=/app/adapters/python/genblaze_worker.py \
    SERVER_HOST=0.0.0.0 \
    SERVER_PORT=3000

# Persistent volume for the Fjall LSM DB and downloaded Hugging Face model weights.
VOLUME ["/app/data"]

EXPOSE 3000

# Liveness probe against the engine's /health endpoint.
HEALTHCHECK --interval=30s --timeout=5s --start-period=20s --retries=3 \
    CMD curl -fsS "http://127.0.0.1:${SERVER_PORT}/health" || exit 1

CMD ["/app/bzml"]
