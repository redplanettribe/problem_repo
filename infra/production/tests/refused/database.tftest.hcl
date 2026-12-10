# refused-with: Resource sevalla_database.main has lifecycle.prevent_destroy set
#
# Must fail: `just check-infra` runs it apart from the other tests and passes only when Terraform
# refuses the plan with the message above. `terraform test` has no way to expect an error, and
# its cleanup ignores prevent_destroy, so this is how the guard on the database is tested.

mock_provider "sevalla" {
  mock_resource "sevalla_application_domain" {
    defaults = {
      dns_records = "{}"
    }
  }
}

mock_provider "aws" {}

override_module {
  target = module.placement
  outputs = {
    location         = "us-ashburn-1"
    cluster_id       = "cluster-ashburn"
    web_size_id      = "size-s1"
    job_size_id      = "size-h1"
    database_size_id = "db-size-db1"
  }
}

run "create" {
  command = apply
}

run "replace_the_database" {
  command = plan

  plan_options {
    replace = [sevalla_database.main]
  }
}
