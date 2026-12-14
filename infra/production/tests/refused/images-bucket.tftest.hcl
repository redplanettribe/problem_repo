# refused-with: Resource sevalla_object_storage.images has lifecycle.prevent_destroy set
#
# Must fail: `just check-infra` runs it apart from the other tests and passes only when Terraform
# refuses the plan with the message above. The bucket holds the only copy of every picture, with
# no backup (ADR 0024), so this is how its guard is tested.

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

run "replace_the_images_bucket" {
  command = plan

  plan_options {
    replace = [sevalla_object_storage.images]
  }
}
