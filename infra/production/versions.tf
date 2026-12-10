terraform {
  # Mirrors infra/.terraform-version exactly, like every root.
  required_version = "= 1.17.3"

  required_providers {
    # Exact pins; .terraform.lock.hcl carries the hashes (supply-chain decision #24).
    sevalla = {
      source  = "sevalla/sevalla"
      version = "= 1.2.1"
    }
    aws = {
      source  = "hashicorp/aws"
      version = "= 6.75.0"
    }
    random = {
      source  = "hashicorp/random"
      version = "= 3.9.1"
    }
  }

  # This root's state, which holds the database password, lives in the bucket infra/bootstrap/
  # creates, under its own prefix (ADR 0004). The bucket is passed at init:
  #   terraform init -backend-config=bucket=<project id>-tfstate
  backend "gcs" {
    prefix = "production"
  }
}
