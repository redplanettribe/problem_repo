variable "project_id" {
  description = "The GCP project the maintainer created for Terraform state."
  type        = string
}

variable "github_repository" {
  description = "The GitHub repository, as owner/name, whose workflows may reach the state."
  type        = string
  default     = "redplanettribe/problem_repo"
}

variable "github_repository_id" {
  description = "The repository's numeric ID, which survives renames and is never reused, unlike its name."
  type        = string
  default     = "1487281127"
}
