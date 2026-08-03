variable "b2_master_key_id" {
  type        = string
  description = "Master Key ID / Account ID for Backblaze B2 account"
  sensitive   = true
}

variable "b2_master_application_key" {
  type        = string
  description = "Master Application Key for Backblaze B2 account"
  sensitive   = true
}

variable "bucket_name" {
  type        = string
  description = "Name of the target B2 Bucket to be created"
  default     = "bzml-media-bucket-prod"
}

variable "b2_region" {
  type        = string
  description = "Backblaze B2 Datacenter Region"
  default     = "eu-central-003"
}
