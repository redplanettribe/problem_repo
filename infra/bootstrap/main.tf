# The GCP side of ADR 0004: the state bucket, the workload identity federation that lets GitHub
# Actions reach it without a stored credential, and the two service accounts CI impersonates.
# The AWS side of ADR 0016 is in aws.tf.

provider "google" {
  project = var.project_id
  region  = local.region
}

locals {
  # us-east1 is in the Cloud Storage free tier.
  region = "us-east1"

  # GCS counts the live version among an object's newer versions, so deleting a noncurrent
  # version once it has 11 newer ones keeps the last 10 noncurrent versions.
  noncurrent_versions_kept = 10

  oidc_issuer = "https://token.actions.githubusercontent.com"
  pool        = google_iam_workload_identity_pool.github.name

  # The repository uses GitHub's immutable OIDC subjects, which carry the owner's and the
  # repository's IDs next to their names: `repo:<owner>@<owner id>/<name>@<repository id>`.
  # A subject without the IDs matches no token.
  subject_repo = "repo:${split("/", var.github_repository)[0]}@${var.github_owner_id}/${split("/", var.github_repository)[1]}@${var.github_repository_id}"

  # Who may impersonate each service account. A job's OIDC subject is
  # `<subject_repo>:environment:<name>` when it runs in an environment, and
  # `<subject_repo>:pull_request` for a pull request job outside one.
  # The keys are static so `for_each` knows them before the pool exists.
  # tf-plan: this repo's pull requests, and `schedule` runs on main for drift detection (ADR 0008).
  tf_plan_members = {
    pull-requests     = "principal://iam.googleapis.com/${local.pool}/subject/${local.subject_repo}:pull_request"
    scheduled-on-main = "principalSet://iam.googleapis.com/${local.pool}/attribute.event_ref/schedule:refs/heads/main"
  }
  # tf-apply: only jobs in the `production` environment, which allows only main.
  tf_apply_members = {
    production = "principal://iam.googleapis.com/${local.pool}/subject/${local.subject_repo}:environment:production"
  }
}

resource "google_project_service" "this" {
  for_each = toset([
    "iam.googleapis.com",
    "iamcredentials.googleapis.com",
    "sts.googleapis.com",
    "storage.googleapis.com",
  ])

  service = each.value
  # Turning an API off would break whatever else in the project still uses it.
  disable_on_destroy = false
}

resource "google_storage_bucket" "state" {
  name     = "${var.project_id}-tfstate"
  location = upper(local.region)

  uniform_bucket_level_access = true
  public_access_prevention    = "enforced"
  # Encryption stays Google-managed: no `encryption` block.

  versioning {
    enabled = true
  }

  lifecycle_rule {
    condition {
      with_state         = "ARCHIVED"
      num_newer_versions = local.noncurrent_versions_kept + 1
    }
    action {
      type = "Delete"
    }
  }

  # Every root's state, this one's included, lives here.
  lifecycle {
    prevent_destroy = true
  }

  depends_on = [google_project_service.this]
}

resource "google_iam_workload_identity_pool" "github" {
  workload_identity_pool_id = "github"
  display_name              = "GitHub Actions"

  depends_on = [google_project_service.this]
}

resource "google_iam_workload_identity_pool_provider" "github" {
  workload_identity_pool_id          = google_iam_workload_identity_pool.github.workload_identity_pool_id
  workload_identity_pool_provider_id = "problem-repo"
  display_name                       = "problem_repo"

  oidc {
    issuer_uri = local.oidc_issuer
  }

  attribute_mapping = {
    "google.subject"       = "assertion.sub"
    "attribute.repository" = "assertion.repository"
    # The trigger and ref together, so a binding can name scheduled runs on main alone.
    "attribute.event_ref" = "assertion.event_name + \":\" + assertion.ref"
  }

  # Only this repository's tokens are exchanged at all; its ID guards against a recreated or
  # renamed repository taking over the name. `pull_request_target` jobs share the
  # `:pull_request` subject but run with fork pull requests' input, so their tokens are refused
  # and fork pull requests never reach the state (ADR 0004).
  attribute_condition = "assertion.repository_id == \"${var.github_repository_id}\" && assertion.repository == \"${var.github_repository}\" && assertion.event_name != \"pull_request_target\""
}

resource "google_service_account" "tf_plan" {
  account_id   = "tf-plan"
  display_name = "Terraform plan from GitHub Actions"

  depends_on = [google_project_service.this]
}

resource "google_service_account" "tf_apply" {
  account_id   = "tf-apply"
  display_name = "Terraform apply from GitHub Actions"

  depends_on = [google_project_service.this]
}

resource "google_service_account_iam_member" "tf_plan_workload_identity" {
  for_each = local.tf_plan_members

  service_account_id = google_service_account.tf_plan.name
  role               = "roles/iam.workloadIdentityUser"
  member             = each.value
}

resource "google_service_account_iam_member" "tf_apply_workload_identity" {
  for_each = local.tf_apply_members

  service_account_id = google_service_account.tf_apply.name
  role               = "roles/iam.workloadIdentityUser"
  member             = each.value
}

# Both read and write state: Terraform takes the state lock, an object in the bucket, unless run
# with -lock=false, as ci.yml's pull request plan is.
resource "google_storage_bucket_iam_member" "state_object_user" {
  for_each = {
    tf-plan  = google_service_account.tf_plan.member
    tf-apply = google_service_account.tf_apply.member
  }

  bucket = google_storage_bucket.state.name
  role   = "roles/storage.objectUser"
  member = each.value
}
