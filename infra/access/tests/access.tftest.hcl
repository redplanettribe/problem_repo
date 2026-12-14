# The three CI keys of ADR 0004, checked against a mocked apply: no Sevalla key and no state
# bucket are needed. The application, database and images bucket IDs stand in for
# infra/production/'s outputs.

mock_provider "sevalla" {}

variables {
  state_bucket = "problem-repo-tfstate"
}

override_data {
  target = data.terraform_remote_state.production
  values = {
    outputs = {
      application_id   = "app-id"
      database_id      = "database-id"
      images_bucket_id = "images-bucket-id"
    }
  }
}

run "ci_plan" {
  command = apply

  assert {
    condition = sevalla_api_key.ci_plan.name == "ci-plan" && toset(sevalla_api_key.ci_plan.capabilities) == toset([
      { permission = "APP:READ", id_resource = "app-id" },
      { permission = "DATABASE:READ", id_resource = "database-id" },
      { permission = "OBJECT_STORAGE:READ", id_resource = "images-bucket-id" },
    ])
    error_message = "ci-plan must only read this project's app, database and images bucket."
  }
}

run "ci_apply" {
  command = apply

  assert {
    condition = sevalla_api_key.ci_apply.name == "ci-apply" && toset(sevalla_api_key.ci_apply.capabilities) == toset([
      { permission = "APP:READ", id_resource = "app-id" },
      { permission = "APP:UPDATE", id_resource = "app-id" },
      { permission = "DATABASE:READ", id_resource = "database-id" },
      { permission = "DATABASE:UPDATE", id_resource = "database-id" },
      { permission = "OBJECT_STORAGE:READ", id_resource = "images-bucket-id" },
    ])
    error_message = "ci-apply must only read and update this project's app and database, and only read its images bucket."
  }
}

run "ci_deploy" {
  command = apply

  assert {
    condition = sevalla_api_key.ci_deploy.name == "ci-deploy" && toset(sevalla_api_key.ci_deploy.capabilities) == toset([
      { permission = "APP:READ", id_resource = "app-id" },
      { permission = "APP:UPDATE", id_resource = "app-id" },
    ])
    error_message = "ci-deploy must only read and update this project's app."
  }
}

run "no_key_creates_or_deletes" {
  command = apply

  assert {
    condition = alltrue([
      for key in [sevalla_api_key.ci_plan, sevalla_api_key.ci_apply, sevalla_api_key.ci_deploy] :
      alltrue([
        for capability in key.capabilities :
        !endswith(capability.permission, ":CREATE") && !endswith(capability.permission, ":DELETE")
      ])
    ])
    error_message = "No CI key may create or delete anything: that stays a maintainer-local apply."
  }
}

run "no_key_holds_a_role" {
  command = apply

  assert {
    condition = alltrue([
      for key in [sevalla_api_key.ci_plan, sevalla_api_key.ci_apply, sevalla_api_key.ci_deploy] :
      length(coalesce(key.role_ids, [])) == 0
    ])
    error_message = "No CI key may hold a role, which could grant more than its capabilities."
  }
}

run "every_capability_is_scoped" {
  command = apply

  assert {
    condition = alltrue([
      for key in [sevalla_api_key.ci_plan, sevalla_api_key.ci_apply, sevalla_api_key.ci_deploy] :
      alltrue([
        for capability in key.capabilities :
        contains(["app-id", "database-id", "images-bucket-id"], coalesce(capability.id_resource, "company-wide"))
      ])
    ])
    error_message = "Every capability must be scoped with id_resource to this project's app, database or images bucket, so a leaked key cannot reach the other project in the company."
  }
}

# OBJECT_STORAGE:UPDATE would also delete objects, roll the bucket's S3 keys and make it public, so
# no CI key gets it: any change to the bucket is a maintainer-local apply (ADR 0004, spec #281).
run "images_bucket_is_read_only" {
  command = apply

  assert {
    condition = alltrue([
      for key in [sevalla_api_key.ci_plan, sevalla_api_key.ci_apply] :
      [for capability in key.capabilities : capability.permission if capability.id_resource == "images-bucket-id"] == ["OBJECT_STORAGE:READ"]
    ])
    error_message = "ci-plan and ci-apply must hold OBJECT_STORAGE:READ on the images bucket and no other permission on it."
  }

  assert {
    condition     = length([for capability in sevalla_api_key.ci_deploy.capabilities : capability if capability.id_resource == "images-bucket-id"]) == 0
    error_message = "ci-deploy must hold no permission on the images bucket."
  }

  assert {
    condition = alltrue([
      for key in [sevalla_api_key.ci_plan, sevalla_api_key.ci_apply, sevalla_api_key.ci_deploy] :
      alltrue([
        for capability in key.capabilities :
        capability.id_resource == "images-bucket-id" if startswith(capability.permission, "OBJECT_STORAGE:")
      ])
    ])
    error_message = "A CI key's object storage permission must be scoped to the images bucket alone."
  }
}

run "expiry" {
  command = apply

  # At most 12 months out (366 days, for a leap year), and a valid RFC 3339 timestamp, which
  # timecmp refuses otherwise. There is no lower bound: the weekly expiry check flags a key that
  # is due, so `just check` never turns red on a date alone.
  assert {
    condition = alltrue([
      for key in [sevalla_api_key.ci_plan, sevalla_api_key.ci_apply, sevalla_api_key.ci_deploy] :
      key.expires_at != null && timecmp(key.expires_at, timeadd(plantimestamp(), "8784h")) <= 0
    ])
    error_message = "Every CI key must expire at most 12 months out."
  }
}

run "tokens" {
  command = apply

  assert {
    condition     = issensitive(output.ci_plan_token) && issensitive(output.ci_apply_token) && issensitive(output.ci_deploy_token)
    error_message = "The key tokens must be sensitive outputs."
  }

  assert {
    condition = (
      output.ci_plan_token == sevalla_api_key.ci_plan.token
      && output.ci_apply_token == sevalla_api_key.ci_apply.token
      && output.ci_deploy_token == sevalla_api_key.ci_deploy.token
    )
    error_message = "Each token output must carry its own key's token."
  }
}

# The weekly expiry check reads main.tf without running Terraform, so each key's expiry must be
# a literal on its own line, `expires_at = "<RFC 3339>"`, and those literals must be the keys'.
run "expiry_is_a_literal" {
  command = apply

  variables {
    # Every `expires_at =` line in main.tf, and those whose value is an RFC 3339 literal.
    assignments = "(?m)^\\s*expires_at\\s*=.*$"
    literals    = "(?m)^\\s*expires_at\\s*=\\s*\"([0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}Z)\"\\s*$"
  }

  assert {
    condition = (
      length(regexall(var.assignments, file("main.tf"))) == 3
      && length(regexall(var.literals, file("main.tf"))) == 3
      && toset(flatten(regexall(var.literals, file("main.tf")))) == toset([
        sevalla_api_key.ci_plan.expires_at,
        sevalla_api_key.ci_apply.expires_at,
        sevalla_api_key.ci_deploy.expires_at,
      ])
    )
    error_message = "Each key's expires_at must be an RFC 3339 literal on its own line in main.tf, which the weekly expiry check reads."
  }
}
