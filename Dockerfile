# =========================================================
# Ultra-Small Alpine 3.20 Runtime Dockerfile (~60MB Total)
# Expects 'bzml' binary compiled with x86_64-unknown-linux-musl
# =========================================================
FROM alpine:3.20
WORKDIR /app

# Install Python 3, SSL certificates, and C-runtime libraries
RUN apk add --no-cache \
    python3 \
    py3-pip \
    ca-certificates \
    libssl3 \
    libgcc \
    curl

# Create isolated Python virtual environment
RUN python3 -m venv /opt/venv
ENV PATH="/opt/venv/bin:$PATH"
ENV PYTHONUNBUFFERED=1

# Copy Python worker adapters & install SDK dependencies
COPY adapters ./adapters
RUN if [ -f ./adapters/python/requirements.txt ]; then \
        pip install --no-cache-dir -r ./adapters/python/requirements.txt; \
    fi

# Copy pre-compiled MUSL Rust engine binary from GitHub Actions
COPY bzml /app/bzml
COPY .env.example /app/.env
RUN chmod +x /app/bzml

# Configure Python worker environment paths
ENV WORKER_PYTHON_BINARY=/opt/venv/bin/python
ENV WORKER_SCRIPT_PATH=/app/adapters/python/genblaze_worker.py

# Volume mount point for Fjall LSM DB and downloaded Hugging Face model weights
VOLUME ["/app/data"]

CMD ["/app/bzml"]
