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
