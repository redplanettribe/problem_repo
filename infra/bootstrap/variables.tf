variable "project_id" {
  description = "The GCP project the maintainer created for Terraform state."
  type        = string
}

variable "aws_account_id" {
  description = "The dedicated AWS account login mail is sent from (ADR 0016); an apply with credentials for any other account is refused."
  type        = string

  validation {
    condition     = can(regex("^[0-9]{12}$", var.aws_account_id))
    error_message = "An AWS account ID is 12 digits."
  }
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

variable "github_owner_id" {
  description = "The numeric ID of the repository's owner, which the OIDC subject carries next to its name."
  type        = string
  default     = "199651296"
}
