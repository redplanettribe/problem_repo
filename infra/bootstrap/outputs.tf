# The values the other roots' backends and the GitHub workflows need.

output "state_bucket" {
  description = "The bucket every root's state lives in, under its own prefix."
  value       = google_storage_bucket.state.name
}

output "workload_identity_provider" {
  description = "The provider's full name, for google-github-actions/auth's workload_identity_provider."
  value       = google_iam_workload_identity_pool_provider.github.name
}

output "tf_plan_service_account" {
  description = "The service account pull request plans and scheduled drift checks impersonate."
  value       = google_service_account.tf_plan.email
}

output "tf_apply_service_account" {
  description = "The service account the production environment's apply impersonates."
  value       = google_service_account.tf_apply.email
}
