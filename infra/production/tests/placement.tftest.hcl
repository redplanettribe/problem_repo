# How ./placement picks the location and sizes from Sevalla's catalogs, fed fake catalogs here
# because Terraform's mocks cannot fill the data sources' list-nested attributes.

variables {
  # Another location first, so taking the first cluster would fail.
  clusters = [
    { id = "cluster-iowa", location = "us-central1" },
    { id = "cluster-ashburn", location = "us-ashburn-1" },
  ]
  process_sizes = [
    { id = "size-s2", name = "s2", cpu_limit = 1000, memory_limit = 2048 },
    { id = "size-s1", name = "s1", cpu_limit = 500, memory_limit = 1024 },
    { id = "size-c1", name = "c1", cpu_limit = 1000, memory_limit = 512 },
    { id = "size-h1", name = "h1", cpu_limit = 250, memory_limit = 512 },
  ]
  database_sizes = [
    { id = "db-size-db2", name = "db2" },
    { id = "db-size-db1", name = "db1" },
  ]
}

run "region" {
  command = apply

  module {
    source = "./placement"
  }

  assert {
    condition     = output.location == "us-ashburn-1" && output.cluster_id == "cluster-ashburn"
    error_message = "Production must run on the us-ashburn-1 cluster."
  }
}

run "sizes" {
  command = apply

  module {
    source = "./placement"
  }

  assert {
    condition     = output.web_size_id == "size-s1"
    error_message = "The web process must run on S1, the smallest size that allows custom domains."
  }

  assert {
    condition     = output.job_size_id == "size-h1"
    error_message = "The migration job must run on the smallest process size: least memory, then least CPU."
  }

  assert {
    condition     = output.database_size_id == "db-size-db1"
    error_message = "The database must be DB1."
  }
}

run "no_cluster_in_the_location" {
  command = plan

  module {
    source = "./placement"
  }

  variables {
    clusters = [{ id = "cluster-iowa", location = "us-central1" }]
  }

  expect_failures = [output.cluster_id]
}
