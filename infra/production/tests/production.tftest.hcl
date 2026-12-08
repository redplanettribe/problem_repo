# The decisions ADR 0004, ADR 0007, ADR 0008 and decision #26 encode in this root, checked against
# a mocked apply: no Sevalla key and no state bucket are needed. random_password runs for real.

mock_provider "sevalla" {
  # The records Sevalla asks for on DNS other than Cloudflare, as full names, grouped and in the
  # key order its API returns them.
  mock_resource "sevalla_application_domain" {
    defaults = {
      dns_records = "{\"ssl\":[{\"name\":\"_acme-challenge.soluciones.redplanettribe.org\",\"type\":\"TXT\",\"value\":\"acme-token\"}],\"origin\":[{\"name\":\"soluciones.redplanettribe.org\",\"type\":\"A\",\"value\":\"203.0.113.10\"}],\"status\":{\"ssl\":\"pending_validation\",\"verification\":\"pending\"},\"verification\":[{\"name\":\"_cf-custom-hostname.soluciones.redplanettribe.org\",\"type\":\"TXT\",\"value\":\"ownership-token\"}]}"
    }
  }
}

# Sevalla's catalog IDs for the location and sizes; tests/placement.tftest.hcl checks how they
# are picked.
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

override_resource {
  target = sevalla_application.app
  values = {
    id = "app-id"
  }
}

override_resource {
  target = sevalla_database.main
  values = {
    id                = "database-id"
    internal_hostname = "problem-repo-db.svc.cluster.local"
    internal_port     = "5432"
  }
}

run "region" {
  command = apply

  assert {
    condition     = sevalla_application.app.cluster_id == "cluster-ashburn"
    error_message = "The application must run in us-ashburn-1."
  }

  assert {
    condition     = sevalla_database.main.cluster_id == "cluster-ashburn"
    error_message = "The database must live in us-ashburn-1."
  }
}

run "application_image" {
  command = apply

  assert {
    condition     = sevalla_application.app.source == "dockerImage" && sevalla_application.app.docker_image == "ghcr.io/redplanettribe/problem_repo:main"
    error_message = "The application's image must be the moving :main tag, so a dashboard redeploy ships the latest main."
  }
}

run "web_process" {
  command = apply

  assert {
    condition = (
      sevalla_application_process.web.application_id == "app-id"
      && sevalla_application_process.web.type == "web"
      && sevalla_application_process.web.port == 8080
      && sevalla_application_process.web.resource_type_id == "size-s1"
    )
    error_message = "The web process must serve the image's port 8080 on S1, which allows custom domains."
  }

  assert {
    condition = (
      sevalla_application_process.web.readiness_probe.http_get.path == "/api/health/ready"
      && sevalla_application_process.web.readiness_probe.http_get.port == 8080
      && sevalla_application_process.web.readiness_probe.http_get.scheme == "HTTP"
      && sevalla_application_process.web.readiness_probe.timeout_seconds == 120
    )
    error_message = "The readiness probe must set every field the API defaults, or the provider fails the apply."
  }
}

run "migration_job" {
  command = apply

  assert {
    condition = (
      sevalla_application_process.migrate.application_id == "app-id"
      && sevalla_application_process.migrate.type == "job"
      && sevalla_application_process.migrate.job_start_policy == "beforeDeployment"
    )
    error_message = "Migrations must run as a job before each deployment (ADR 0007)."
  }

  assert {
    condition     = sevalla_application_process.migrate.entrypoint == "backend migrate"
    error_message = "The migration job must run `backend migrate`, the command `just prod-local` runs."
  }

  assert {
    condition     = sevalla_application_process.migrate.active_deadline_seconds == 600
    error_message = "The migration job must time out after 10 minutes."
  }

  assert {
    condition     = sevalla_application_process.migrate.resource_type_id == "size-h1"
    error_message = "The migration job must run on the smallest process size placement picks."
  }
}

run "env_vars" {
  command = apply

  assert {
    condition = {
      for key, env_var in sevalla_application_environment_variable.config : key => nonsensitive(env_var.value)
      } == {
      SITE_URL         = "https://soluciones.redplanettribe.org"
      API_INTERNAL_URL = "http://127.0.0.1:8081"
      RUST_LOG         = "info"
      LOG_FORMAT       = "json"
    }
    error_message = "The plain env vars must be exactly SITE_URL, API_INTERNAL_URL, RUST_LOG=info and LOG_FORMAT=json."
  }

  assert {
    condition     = keys(sevalla_application_environment_variable.secret) == ["DATABASE_URL"]
    error_message = "DATABASE_URL, and nothing else, must be a secret env var."
  }

  assert {
    condition = alltrue(concat(
      [for env_var in sevalla_application_environment_variable.config : env_var.application_id == "app-id"],
      [for env_var in sevalla_application_environment_variable.secret : env_var.application_id == "app-id" && !env_var.is_buildtime && env_var.is_runtime],
    ))
    error_message = "Every env var must belong to the application, and secrets must be runtime only."
  }

  assert {
    condition     = issensitive(local.secret_env) && !issensitive(local.env)
    error_message = "Secret env values must be sensitive in plans, and only those."
  }
}

run "database_url" {
  command = apply

  assert {
    condition     = nonsensitive(sevalla_application_environment_variable.secret["DATABASE_URL"].value == "postgres://problem_repo:${random_password.db.result}@problem-repo-db.svc.cluster.local:5432/problem_repo")
    error_message = "DATABASE_URL must reach the database on its internal hostname with the generated password."
  }

  assert {
    condition     = nonsensitive(sevalla_database.main.db_password == random_password.db.result)
    error_message = "The database must use the generated password."
  }

  assert {
    condition     = random_password.db.length == 40 && !random_password.db.special && random_password.db.upper && random_password.db.lower && random_password.db.numeric
    error_message = "The password must be 40 alphanumeric characters."
  }

  assert {
    condition     = length(nonsensitive(random_password.db.result)) == 40 && can(regex("^[A-Za-z0-9]+$", nonsensitive(random_password.db.result)))
    error_message = "The generated password must be 40 alphanumeric characters."
  }
}

run "database" {
  command = apply

  assert {
    condition = (
      sevalla_database.main.type == "postgresql"
      && sevalla_database.main.version == "18"
      && sevalla_database.main.resource_type_id == "db-size-db1"
    )
    error_message = "The database must be Postgres 18 on DB1."
  }

  assert {
    condition = (
      sevalla_database_internal_connection.app.database_id == "database-id"
      && sevalla_database_internal_connection.app.target_id == "app-id"
      && sevalla_database_internal_connection.app.target_type == "app"
    )
    error_message = "The application must reach the database through an internal connection."
  }
}

run "domain" {
  command = apply

  assert {
    condition     = sevalla_application_domain.site.application_id == "app-id" && sevalla_application_domain.site.name == "soluciones.redplanettribe.org"
    error_message = "The application must serve soluciones.redplanettribe.org (decision #26)."
  }

  assert {
    condition     = output.site_url == "https://soluciones.redplanettribe.org"
    error_message = "SITE_URL must be the custom domain over HTTPS."
  }

  assert {
    condition = output.dns_records == [
      { type = "TXT", name = "_cf-custom-hostname.soluciones.redplanettribe.org", host = "_cf-custom-hostname.soluciones", value = "ownership-token" },
      { type = "TXT", name = "_acme-challenge.soluciones.redplanettribe.org", host = "_acme-challenge.soluciones", value = "acme-token" },
      { type = "A", name = "soluciones.redplanettribe.org", host = "soluciones", value = "203.0.113.10" },
    ]
    error_message = "dns_records must list each record's type, full name, Namecheap host and value."
  }
}

# Names relative to the zone, or with a trailing dot, come out the same.
run "dns_records_with_relative_names" {
  command = apply

  override_resource {
    target = sevalla_application_domain.site
    values = {
      dns_records = "{\"ssl\":[{\"name\":\"_acme-challenge.soluciones.redplanettribe.org.\",\"type\":\"TXT\",\"value\":\"acme-token\"}],\"origin\":[{\"name\":\"soluciones\",\"type\":\"A\",\"value\":\"203.0.113.10\"}],\"status\":{\"ssl\":\"pending_validation\",\"verification\":\"pending\"},\"verification\":[{\"name\":\"_cf-custom-hostname.soluciones\",\"type\":\"TXT\",\"value\":\"ownership-token\"}]}"
    }
  }

  assert {
    condition = output.dns_records == [
      { type = "TXT", name = "_cf-custom-hostname.soluciones.redplanettribe.org", host = "_cf-custom-hostname.soluciones", value = "ownership-token" },
      { type = "TXT", name = "_acme-challenge.soluciones.redplanettribe.org", host = "_acme-challenge.soluciones", value = "acme-token" },
      { type = "A", name = "soluciones.redplanettribe.org", host = "soluciones", value = "203.0.113.10" },
    ]
    error_message = "dns_records must give full names whatever form Sevalla returns them in."
  }
}
