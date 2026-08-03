# ============================================================================
# BZML Engine — Makefile
#
# Common developer tasks: build the server, run tests, build the Tauri desktop
# app, build/run the Docker image, lint/format, and release helpers.
#
# Run `make help` for the full list.
# ============================================================================

# --- Configuration ----------------------------------------------------------
CARGO         ?= cargo
DOCKER        ?= docker
IMAGE         ?= bzml
TAG           ?= latest
TARGET_MUSL   ?= x86_64-unknown-linux-musl
PYTHON        ?= python3
WORKER_REQS   := adapters/python/requirements.txt
TAURI_DIR     := src-tauri

.DEFAULT_GOAL := help

# --- Meta -------------------------------------------------------------------
.PHONY: help
help: ## Show this help.
	@echo "BZML Makefile targets:"
	@grep -E '^[a-zA-Z0-9_-]+:.*?## .*$$' $(MAKEFILE_LIST) \
		| awk 'BEGIN {FS = ":.*?## "}; {printf "  \033[36m%-22s\033[0m %s\n", $$1, $$2}'

# --- Build ------------------------------------------------------------------
.PHONY: build
build: ## Build the server (debug).
	$(CARGO) build

.PHONY: release
release: ## Build the server (release, optimized).
	$(CARGO) build --release

.PHONY: build-musl
build-musl: ## Build the static musl binary (used by the Docker image).
	rustup target add $(TARGET_MUSL) 2>/dev/null || true
	$(CARGO) build --release --target $(TARGET_MUSL)

.PHONY: run
run: ## Run the server locally (reads .env if present).
	$(CARGO) run

# --- Tests ------------------------------------------------------------------
.PHONY: test
test: ## Run all tests (unit + integration). Live-B2 tests self-skip.
	$(CARGO) test --all

.PHONY: test-unit
test-unit: ## Run library unit tests only.
	$(CARGO) test --lib

.PHONY: test-integration
test-integration: ## Run the HTTP integration test suite only.
	$(CARGO) test --test integration

.PHONY: test-live
test-live: ## Run tests including live B2 (needs BZML_TEST_LIVE_B2=1 + B2_* env).
	BZML_TEST_LIVE_B2=1 $(CARGO) test --all -- --nocapture

.PHONY: test-verbose
test-verbose: ## Run all tests with output shown.
	$(CARGO) test --all -- --nocapture

# --- Benchmarks -------------------------------------------------------------
.PHONY: bench
bench: ## Run all Criterion benchmarks (HTML reports in target/criterion/).
	$(CARGO) bench --benches

.PHONY: bench-quick
bench-quick: ## Run benchmarks quickly (short measurement, fewer samples).
	$(CARGO) bench --benches -- --warm-up-time 1 --measurement-time 3 --sample-size 20

.PHONY: bench-gen
bench-gen: ## Benchmark image generation only.
	$(CARGO) bench --bench generation

.PHONY: bench-hash
bench-hash: ## Benchmark SHA-256 hashing only.
	$(CARGO) bench --bench hashing

.PHONY: bench-registry
bench-registry: ## Benchmark the multi-connection registry only.
	$(CARGO) bench --bench connection_registry

# --- Lint / format ----------------------------------------------------------
.PHONY: fmt
fmt: ## Format all Rust code.
	$(CARGO) fmt --all

.PHONY: fmt-check
fmt-check: ## Check formatting without modifying files.
	$(CARGO) fmt --all -- --check

.PHONY: clippy
clippy: ## Lint with clippy (warnings denied).
	$(CARGO) clippy --all-targets --all-features -- -D warnings

.PHONY: check
check: fmt-check clippy test ## Full local gate: format check + clippy + tests.

# --- Python worker ----------------------------------------------------------
.PHONY: worker-install
worker-install: ## Install the Genblaze worker Python dependencies.
	$(PYTHON) -m pip install -r $(WORKER_REQS)

.PHONY: worker-check
worker-check: ## Byte-compile the Python worker.
	$(PYTHON) -m py_compile adapters/python/genblaze_worker.py

# --- Tauri desktop ----------------------------------------------------------
# The Tauri CLI ships as the `cargo-tauri` binary from the `tauri-cli` crate (NOT `cargo-tauri`).
# `tauri-deps` installs it only if the `cargo tauri` subcommand isn't already available, and the
# build/dev targets depend on it so `make tauri-build` works from a clean toolchain.
.PHONY: tauri-deps
tauri-deps: ## Install the Tauri CLI (cargo-tauri) if not already present.
	@if cargo tauri --version >/dev/null 2>&1; then \
		echo "tauri CLI already installed: $$(cargo tauri --version)"; \
	else \
		echo "Installing tauri CLI (cargo install tauri-cli --locked)..."; \
		$(CARGO) install tauri-cli --version "^2" --locked; \
	fi

.PHONY: tauri-dev
tauri-dev: tauri-deps ## Run the Tauri desktop app in dev mode.
	cd $(TAURI_DIR) && $(CARGO) tauri dev

.PHONY: tauri-build
tauri-build: tauri-deps ## Build the Tauri desktop app + native installers for this platform.
	cd $(TAURI_DIR) && $(CARGO) tauri build

# AppImage bundling (linuxdeploy) frequently fails inside containers/CI due to FUSE and strip
# issues. `tauri-build-deb` builds only the .deb, sidestepping linuxdeploy entirely; if you do want
# the AppImage, `NO_STRIP=true` works around the most common "failed to run linuxdeploy" error.
.PHONY: tauri-build-deb
tauri-build-deb: tauri-deps ## Build the Tauri desktop app as a .deb only (skips flaky AppImage).
	cd $(TAURI_DIR) && $(CARGO) tauri build --bundles deb

.PHONY: tauri-build-appimage
tauri-build-appimage: tauri-deps ## Build the AppImage with the linuxdeploy strip workaround.
	cd $(TAURI_DIR) && NO_STRIP=true $(CARGO) tauri build --bundles appimage

.PHONY: tauri-build-debug
tauri-build-debug: tauri-deps ## Build the Tauri desktop app (debug, faster, no installers).
	cd $(TAURI_DIR) && $(CARGO) tauri build --debug

# --- Terraform Infrastructure ------------------------------------------------
.PHONY: terraform-fmt
terraform-fmt: ## Format Terraform configuration files.
	cd terraform && terraform fmt

.PHONY: terraform-init
terraform-init: ## Initialize Terraform providers and backend.
	cd terraform && terraform init

.PHONY: terraform-plan
terraform-plan: ## Run Terraform plan reading TF_VAR_* credentials from .env.
	@if [ -f .env ]; then \
		set -a; . ./.env; set +a; \
	fi; \
	KEY="$${TF_VAR_b2_master_key_id:-}"; \
	KEY_LOWER=$$(echo "$$KEY" | tr '[:upper:]' '[:lower:]'); \
	case "$$KEY_LOWER" in \
		""|your_*|your-*|\<*|*placeholder*|*change_me*) \
			echo "Notice: Real Backblaze B2 credentials (TF_VAR_b2_master_key_id) are not configured in .env or environment."; \
			echo "To run Terraform plan against live B2 infrastructure, set valid TF_VAR_b2_master_key_id and TF_VAR_b2_master_application_key credentials."; \
			;; \
		*) \
			cd terraform && terraform plan; \
			;; \
	esac

.PHONY: terraform-deploy
terraform-deploy: ## Deploy Backblaze B2 infrastructure automatically from .env.
	@if [ -f .env ]; then \
		set -a; . ./.env; set +a; \
	fi; \
	KEY="$${TF_VAR_b2_master_key_id:-}"; \
	KEY_LOWER=$$(echo "$$KEY" | tr '[:upper:]' '[:lower:]'); \
	case "$$KEY_LOWER" in \
		""|your_*|your-*|\<*|*placeholder*|*change_me*) \
			echo "Notice: Real Backblaze B2 credentials (TF_VAR_b2_master_key_id) are not configured in .env or environment."; \
			echo "To deploy infrastructure to Backblaze B2, set valid TF_VAR_b2_master_key_id and TF_VAR_b2_master_application_key credentials in .env."; \
			;; \
		*) \
			cd terraform && terraform init && terraform apply -auto-approve; \
			;; \
	esac

# --- Docker -----------------------------------------------------------------
.PHONY: docker-build
docker-build: build-musl ## Build the musl binary then the Docker image.
	cp target/$(TARGET_MUSL)/release/bzml ./bzml
	$(DOCKER) build -t $(IMAGE):$(TAG) .
	rm -f ./bzml

.PHONY: docker-run
docker-run: ## Run the Docker image (port 3000, mounts ./data, reads .env if present).
	$(DOCKER) run --rm -p 3000:3000 \
		$$( [ -f .env ] && echo --env-file .env ) \
		-v $$(pwd)/data:/app/data \
		$(IMAGE):$(TAG)

.PHONY: docker-sh
docker-sh: ## Open a shell in the Docker image.
	$(DOCKER) run --rm -it --entrypoint /bin/bash $(IMAGE):$(TAG)

# --- Release ----------------------------------------------------------------
.PHONY: release-tag
release-tag: ## Cut a release: make release-tag VERSION=1.2.3
	@test -n "$(VERSION)" || (echo "usage: make release-tag VERSION=X.Y.Z" && exit 1)
	./scripts/release.sh $(VERSION)

# --- Housekeeping -----------------------------------------------------------
.PHONY: clean
clean: ## Remove build artifacts (Rust + Tauri).
	$(CARGO) clean
	cd $(TAURI_DIR) && $(CARGO) clean 2>/dev/null || true
	rm -f ./bzml

.PHONY: clean-data
clean-data: ## Remove the local Fjall DB and cached data (DESTRUCTIVE).
	rm -rf data/fjall_db data/models
