# The decisions ADR 0004 and ADR 0008 encode in this root, checked against a mocked apply: no
# credentials and no GCP project are needed.

mock_provider "google" {
  # The full name GCP gives the pool, so the principals built from it can be compared verbatim.
  mock_resource "google_iam_workload_identity_pool" {
    defaults = {
      name = "projects/123456789/locations/global/workloadIdentityPools/github"
    }
  }
}

# The service accounts' identities as GCP derives them from the account IDs.
override_resource {
  target = google_service_account.tf_plan
  values = {
    email  = "tf-plan@problem-repo-test.iam.gserviceaccount.com"
    member = "serviceAccount:tf-plan@problem-repo-test.iam.gserviceaccount.com"
    name   = "projects/problem-repo-test/serviceAccounts/tf-plan@problem-repo-test.iam.gserviceaccount.com"
  }
}

override_resource {
  target = google_service_account.tf_apply
  values = {
    email  = "tf-apply@problem-repo-test.iam.gserviceaccount.com"
    member = "serviceAccount:tf-apply@problem-repo-test.iam.gserviceaccount.com"
    name   = "projects/problem-repo-test/serviceAccounts/tf-apply@problem-repo-test.iam.gserviceaccount.com"
  }
}

variables {
  project_id = "problem-repo-test"
}

run "state_bucket" {
  command = apply

  assert {
    condition     = google_storage_bucket.state.location == "US-EAST1"
    error_message = "The state bucket must be in us-east1, the Cloud Storage free tier."
  }

  assert {
    condition     = google_storage_bucket.state.uniform_bucket_level_access
    error_message = "The state bucket must use uniform bucket-level access."
  }

  assert {
    condition     = google_storage_bucket.state.public_access_prevention == "enforced"
    error_message = "The state bucket must enforce public access prevention."
  }

  assert {
    condition     = length(google_storage_bucket.state.encryption) == 0
    error_message = "The state bucket must keep Google-managed encryption."
  }

  assert {
    condition     = google_storage_bucket.state.versioning[0].enabled
    error_message = "The state bucket must be versioned."
  }

  # GCS counts the live version among the newer ones: deleting at 11 newer keeps 10 noncurrent.
  assert {
    condition = [
      for rule in google_storage_bucket.state.lifecycle_rule : {
        action             = one(rule.action).type
        with_state         = one(rule.condition).with_state
        num_newer_versions = one(rule.condition).num_newer_versions
      }
      ] == [{
        action             = "Delete"
        with_state         = "ARCHIVED"
        num_newer_versions = 11
    }]
    error_message = "The state bucket must keep exactly the last 10 noncurrent versions."
  }

  assert {
    condition     = output.state_bucket == "problem-repo-test-tfstate"
    error_message = "The state bucket is named after the project."
  }

  assert {
    condition = {
      for name, binding in google_storage_bucket_iam_member.state_object_user :
      name => [binding.bucket, binding.role, binding.member]
      } == {
      tf-plan  = ["problem-repo-test-tfstate", "roles/storage.objectUser", "serviceAccount:tf-plan@problem-repo-test.iam.gserviceaccount.com"]
      tf-apply = ["problem-repo-test-tfstate", "roles/storage.objectUser", "serviceAccount:tf-apply@problem-repo-test.iam.gserviceaccount.com"]
    }
    error_message = "tf-plan and tf-apply, and no one else, must be object users of the state bucket."
  }
}

run "workload_identity_provider_trusts_only_this_repo" {
  command = apply

  assert {
    condition     = google_iam_workload_identity_pool_provider.github.oidc[0].issuer_uri == "https://token.actions.githubusercontent.com"
    error_message = "The provider must trust GitHub Actions' OIDC issuer."
  }

  assert {
    condition     = google_iam_workload_identity_pool_provider.github.attribute_condition == "assertion.repository_id == \"1487281127\" && assertion.repository == \"redplanettribe/problem_repo\" && assertion.event_name != \"pull_request_target\""
    error_message = "The provider must accept tokens from redplanettribe/problem_repo, by ID and name, only, and none from pull_request_target jobs."
  }

  assert {
    condition     = google_iam_workload_identity_pool_provider.github.attribute_mapping["google.subject"] == "assertion.sub"
    error_message = "The principal's subject must be the token's sub claim."
  }
}

run "who_may_impersonate_the_service_accounts" {
  command = apply

  assert {
    condition = toset([
      for binding in google_service_account_iam_member.tf_plan_workload_identity : binding.member
      if binding.role == "roles/iam.workloadIdentityUser" && endswith(binding.service_account_id, "/tf-plan@problem-repo-test.iam.gserviceaccount.com")
      ]) == toset([
      "principal://iam.googleapis.com/projects/123456789/locations/global/workloadIdentityPools/github/subject/repo:redplanettribe@199651296/problem_repo@1487281127:pull_request",
      "principalSet://iam.googleapis.com/projects/123456789/locations/global/workloadIdentityPools/github/attribute.event_ref/schedule:refs/heads/main",
    ]) && length(google_service_account_iam_member.tf_plan_workload_identity) == 2
    error_message = "Only this repo's pull requests and scheduled runs on main may impersonate tf-plan."
  }

  assert {
    condition = toset([
      for binding in google_service_account_iam_member.tf_apply_workload_identity : binding.member
      if binding.role == "roles/iam.workloadIdentityUser" && endswith(binding.service_account_id, "/tf-apply@problem-repo-test.iam.gserviceaccount.com")
      ]) == toset([
      "principal://iam.googleapis.com/projects/123456789/locations/global/workloadIdentityPools/github/subject/repo:redplanettribe@199651296/problem_repo@1487281127:environment:production",
    ]) && length(google_service_account_iam_member.tf_apply_workload_identity) == 1
    error_message = "Only this repo's production environment may impersonate tf-apply."
  }

  # The schedule principal set relies on this attribute: a push or dispatch on main maps to
  # `push:refs/heads/main` or `workflow_dispatch:refs/heads/main` and so is not in it.
  assert {
    condition     = google_iam_workload_identity_pool_provider.github.attribute_mapping["attribute.event_ref"] == "assertion.event_name + \":\" + assertion.ref"
    error_message = "attribute.event_ref must join the trigger and the ref."
  }
}
