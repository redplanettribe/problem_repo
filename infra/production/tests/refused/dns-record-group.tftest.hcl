# refused-with: Sevalla's dns_records has a group main.tf's dns_record_groups does not name
#
# Must fail: `just check-infra` runs it apart from the other tests and passes only when Terraform
# refuses the apply with the message above. A group Sevalla adds must not drop its records from
# the Namecheap checklist and the drift check unnoticed.

mock_provider "sevalla" {
  mock_resource "sevalla_application_domain" {
    defaults = {
      dns_records = "{\"verification\":[{\"name\":\"_cf-custom-hostname.soluciones.redplanettribe.org\",\"type\":\"TXT\",\"value\":\"ownership-token\"}],\"www\":[{\"name\":\"www.soluciones.redplanettribe.org\",\"type\":\"CNAME\",\"value\":\"soluciones.redplanettribe.org\"}]}"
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

run "an_unknown_group" {
  command = apply
}
