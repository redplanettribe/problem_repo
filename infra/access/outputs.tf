# The tokens the maintainer copies into GitHub secrets of the same name, with
# `terraform output -raw <name>`. Sevalla returns a token only when it creates the key.

output "ci_plan_token" {
  description = "The ci-plan key's token, for the repository secret."
  value       = sevalla_api_key.ci_plan.token
  sensitive   = true
}

output "ci_apply_token" {
  description = "The ci-apply key's token, for the `production` environment secret."
  value       = sevalla_api_key.ci_apply.token
  sensitive   = true
}

output "ci_deploy_token" {
  description = "The ci-deploy key's token, for the `production` environment secret."
  value       = sevalla_api_key.ci_deploy.token
  sensitive   = true
}
