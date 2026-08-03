output "bucket_id" {
  value       = b2_bucket.bzml_media_bucket.bucket_id
  description = "ID of the created Backblaze B2 Bucket"
}

output "bucket_name" {
  value       = b2_bucket.bzml_media_bucket.bucket_name
  description = "Canonical Name of the Backblaze B2 Bucket"
}

output "scoped_app_key_id" {
  value       = b2_application_key.bzml_scoped_app_key.application_key_id
  description = "Scoped B2 Key ID for .env configuration"
}

output "scoped_application_key" {
  value       = b2_application_key.bzml_scoped_app_key.application_key
  description = "Scoped B2 Application Key Secret"
  sensitive   = true
}

output "b2_region" {
  value       = var.b2_region
  description = "Backblaze B2 datacenter region (for B2_REGION in .env)"
}

output "s3_endpoint_url" {
  value       = "s3.${var.b2_region}.backblazeb2.com"
  description = "S3-compatible endpoint host for the bucket (for B2_ENDPOINT_URL in .env)"
}

# Convenience: a ready-to-paste .env fragment for the BZML engine. Marked sensitive because it
# embeds the scoped application key. Retrieve with: terraform output -raw env_file_fragment
output "env_file_fragment" {
  value       = <<-EOT
    B2_KEY_ID=${b2_application_key.bzml_scoped_app_key.application_key_id}
    B2_APP_KEY=${b2_application_key.bzml_scoped_app_key.application_key}
    B2_BUCKET_NAME=${b2_bucket.bzml_media_bucket.bucket_name}
    B2_ENDPOINT_URL=s3.${var.b2_region}.backblazeb2.com
    B2_REGION=${var.b2_region}
  EOT
  description = "Ready-to-paste .env credentials block for the BZML engine"
  sensitive   = true
}
