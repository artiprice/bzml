# BZML Backblaze B2 Infrastructure Provisioning Manifest
# Uses official Backblaze B2 Terraform Provider

terraform {
  required_version = ">= 1.15.8"
  required_providers {
    b2 = {
      source  = "Backblaze/b2"
      version = "~> 0.8.0"
    }
  }
}

# Configure Backblaze B2 Provider Credentials
provider "b2" {
  application_key_id = var.b2_master_key_id
  application_key    = var.b2_master_application_key
}

# 1. Create Private Backblaze B2 Bucket for Media & Provenance Sidecars
resource "b2_bucket" "bzml_media_bucket" {
  bucket_name = var.bucket_name
  bucket_type = "allPrivate"

  # CORS Rules for BZML HTMX Web UI Direct Access
  cors_rules {
    cors_rule_name = "AllowBZMLWebAccess"
    allowed_origins = [
      "*"
    ]
    allowed_operations = [
      "b2_download_file_by_id",
      "b2_download_file_by_name",
      "s3_read",
      "s3_write",
      "s3_delete"
    ]
    allowed_headers = [
      "*"
    ]
    max_age_seconds = 3600
  }

  # Lifecycle Rules: keep the CURRENT version of every file forever, and automatically delete
  # superseded (older) versions 30 days after they are hidden. A file is hidden automatically when
  # a newer version is uploaded, so this cleans up version history without ever removing live media.
  #
  # NOTE: `days_from_upload_to_hiding = null` is essential. A value of 0 is invalid for the B2 API
  # (valid values are null or >= 1), and any positive value would hide — and later delete — the
  # CURRENT version of every object, which for a media bucket means silent data loss.
  lifecycle_rules {
    file_name_prefix             = ""
    days_from_upload_to_hiding   = null
    days_from_hiding_to_deleting = 30
  }
}

# 2. Create Scoped Application Key restricted strictly to BZML Media Bucket
resource "b2_application_key" "bzml_scoped_app_key" {
  key_name  = "bzml-engine-scoped-key"
  bucket_id = b2_bucket.bzml_media_bucket.bucket_id

  capabilities = [
    "listBuckets",
    "readFiles",
    "writeFiles",
    "deleteFiles",
    "listAllBucketNames"
  ]
}
