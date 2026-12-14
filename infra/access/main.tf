# The three CI keys of ADR 0004, each scoped with id_resource to this project's application,
# database and images bucket, so a leaked CI secret cannot reach the other project in the shared
# Sevalla company. None can create or delete anything, nor change the images bucket: that stays a
# maintainer-local apply with a short-lived broad key. Only maintainers apply this root, never CI;
# the API key comes from SEVALLA_API_KEY.
#
# Rotation: bump a key's expires_at to 12 months out and apply. A new expires_at replaces the
# key, and its new token goes into the GitHub secret of the same name.
#
# Each expires_at stays a plain RFC 3339 literal on its own line, `expires_at = "..."`, because the
# weekly expiry check reads them from this file without running Terraform.

provider "sevalla" {}

# The application, database and images bucket infra/production/ manages, read from its state.
data "terraform_remote_state" "production" {
  backend = "gcs"
  config = {
    bucket = var.state_bucket
    prefix = "production"
  }
}

locals {
  application_id = data.terraform_remote_state.production.outputs.application_id
  database_id    = data.terraform_remote_state.production.outputs.database_id
  # Read only: OBJECT_STORAGE:UPDATE would also delete objects, roll the bucket's S3 keys and make
  # it public (ADR 0004, spec #281).
  images_bucket_id = data.terraform_remote_state.production.outputs.images_bucket_id
}

# Plans infra/production/ on pull requests and in the weekly drift check: a repository secret.
resource "sevalla_api_key" "ci_plan" {
  name       = "ci-plan"
  expires_at = "2027-12-07T00:00:00Z"

  capabilities = [
    { permission = "APP:READ", id_resource = local.application_id },
    { permission = "DATABASE:READ", id_resource = local.database_id },
    { permission = "OBJECT_STORAGE:READ", id_resource = local.images_bucket_id },
  ]
}

# Applies infra/production/ on merge to main: a `production` environment secret.
resource "sevalla_api_key" "ci_apply" {
  name       = "ci-apply"
  expires_at = "2027-12-07T00:00:00Z"

  capabilities = [
    { permission = "APP:READ", id_resource = local.application_id },
    { permission = "APP:UPDATE", id_resource = local.application_id },
    { permission = "DATABASE:READ", id_resource = local.database_id },
    { permission = "DATABASE:UPDATE", id_resource = local.database_id },
    { permission = "OBJECT_STORAGE:READ", id_resource = local.images_bucket_id },
  ]
}

# Deploys each image by digest with sevalla/sevalla-deploy (ADR 0008): a `production` environment
# secret.
resource "sevalla_api_key" "ci_deploy" {
  name       = "ci-deploy"
  expires_at = "2027-12-07T00:00:00Z"

  capabilities = [
    { permission = "APP:READ", id_resource = local.application_id },
    { permission = "APP:UPDATE", id_resource = local.application_id },
  ]
}
