terraform {
  # Mirrors infra/.terraform-version exactly, so a Terraform from another version, including a
  # container image whose digest was not bumped with that file, refuses to run.
  required_version = "= 1.17.3"

  required_providers {
    # Exact pins; .terraform.lock.hcl carries the hashes (supply-chain decision #24).
    google = {
      source  = "hashicorp/google"
      version = "= 8.12.0"
    }
    aws = {
      source  = "hashicorp/aws"
      version = "= 6.75.0"
    }
  }

  # The bucket this root creates holds its own state under the `bootstrap` prefix (ADR 0004).
  # The bucket name depends on the project, so it is passed at init:
  #   terraform init -backend-config=bucket=<project id>-tfstate
  # The first apply runs before the bucket exists, from local state, through a git-ignored
  # `backend_override.tf` holding `terraform { backend "local" {} }`. Deleting that file and
  # running `terraform init -migrate-state -backend-config=bucket=...` then moves the state in.
  backend "gcs" {
    prefix = "bootstrap"
  }
}
