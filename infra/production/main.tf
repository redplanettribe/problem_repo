# The production side of ADR 0004: the Sevalla application with its web and migration job
# processes and env vars, the Postgres database and their internal connection, and the custom
# domain (decision #26). The API key comes from SEVALLA_API_KEY.
#
# Terraform does not manage deployments: CI deploys each image by digest with
# sevalla/sevalla-deploy (ADR 0008). Creating or destroying any resource here is a
# maintainer-local apply with a short-lived broad key; CI's keys can only read and update.

provider "sevalla" {}

locals {
  # The canonical host (decision #26), on the redplanettribe.org zone at Namecheap.
  zone     = "redplanettribe.org"
  domain   = "soluciones.${local.zone}"
  site_url = "https://${local.domain}"

  # The moving tag CI pushes on every merge to main. Deploys go by digest; saving the tag as the
  # app's image makes a manual dashboard redeploy ship the latest main (ADR 0008).
  docker_image = "ghcr.io/redplanettribe/problem_repo:main"

  # The image's Next.js server listens on PORT 8080 and serves the Rust API's /api/* through its
  # rewrite (ADR 0003).
  web_port = 8080

  db_name = "problem_repo"
  db_user = "problem_repo"

  # Alphanumeric, so the password needs no escaping in the URL.
  database_url = "postgres://${sevalla_database.main.db_user}:${random_password.db.result}@${sevalla_database.main.internal_hostname}:${sevalla_database.main.internal_port}/${sevalla_database.main.db_name}"

  # Plain configuration, visible in plans.
  env = {
    SITE_URL = local.site_url
    # The Rust API inside the same container (ADR 0003).
    API_INTERNAL_URL = "http://127.0.0.1:8081"
    RUST_LOG         = "info"
    LOG_FORMAT       = "json"
  }
  # Secrets: runtime only, and never printed by a plan. The keys stay outside the sensitive map,
  # because Terraform refuses sensitive `for_each` keys.
  secret_env_keys = toset(["DATABASE_URL"])
  secret_env = sensitive({
    DATABASE_URL = local.database_url
  })

  # Sevalla's dns_records is a JSON object: a list of `name`, `type` and `value` records per
  # group, plus a `status` object. Null until Sevalla needs records.
  dns_record_groups_json = jsondecode(coalesce(sevalla_application_domain.site.dns_records, "{}"))
  # The groups, in the order the domain needs them: the ownership TXT, the certificate's TXT,
  # then the A record pointing at Sevalla. outputs.tf refuses a group not named here.
  dns_record_groups = ["verification", "ssl", "origin"]
  # Each record with its full name whether the API gives it full, with a trailing dot, or
  # relative to the zone.
  dns_records = [
    for record in flatten([
      for group in local.dns_record_groups : lookup(local.dns_record_groups_json, group, [])
      ]) : merge(record, {
      name = (
        trimsuffix(record.name, ".") == local.zone || endswith(trimsuffix(record.name, "."), ".${local.zone}")
        ? trimsuffix(record.name, ".")
        : "${trimsuffix(record.name, ".")}.${local.zone}"
      )
    })
  ]
}

data "sevalla_clusters" "all" {}

data "sevalla_process_resource_types" "all" {}

data "sevalla_database_resource_types" "all" {}

# The location (us-ashburn-1) and the sizes.
module "placement" {
  source = "./placement"

  clusters       = data.sevalla_clusters.all.clusters
  process_sizes  = data.sevalla_process_resource_types.all.process_resource_types
  database_sizes = data.sevalla_database_resource_types.all.database_resource_types
}

resource "sevalla_application" "app" {
  display_name = "problem_repo"
  cluster_id   = module.placement.cluster_id
  source       = "dockerImage"
  docker_image = local.docker_image
}

# Sevalla creates the web process with the application, so it is imported rather than created.
# The first maintainer-local apply creates the application alone, then imports the process
# (the bootstrap wizard's production-apply step does all three):
#   terraform apply -target=sevalla_application.app
#   terraform import sevalla_application_process.web <application id>/<web process id>
#   terraform apply
# An `import {}` block cannot do it: its ID needs the application's, unknown until it exists.
resource "sevalla_application_process" "web" {
  application_id   = sevalla_application.app.id
  display_name     = "web"
  type             = "web"
  port             = local.web_port
  resource_type_id = module.placement.web_size_id

  scaling_strategy = {
    type           = "manual"
    instance_count = 1
  }

  # A new version takes traffic only once it reaches the database, so a deploy whose image cannot
  # start never replaces the running one.
  # scheme and timeout_seconds hold the API's defaults: the provider plans an unset one as null,
  # then fails the apply when the API fills it in.
  readiness_probe = {
    http_get = {
      path   = "/api/health/ready"
      port   = local.web_port
      scheme = "HTTP"
    }
    timeout_seconds = 120
  }
}

# Migrations run from the image being deployed, before it rolls out: a failed migration fails the
# deployment and the previous version keeps serving (ADR 0007).
resource "sevalla_application_process" "migrate" {
  application_id   = sevalla_application.app.id
  display_name     = "migrate"
  type             = "job"
  job_start_policy = "beforeDeployment"
  # The same command `just prod-local` runs in the justfile; change both together (ADR 0007).
  entrypoint              = "backend migrate"
  active_deadline_seconds = 600
  resource_type_id        = module.placement.job_size_id

  scaling_strategy = {
    type           = "manual"
    instance_count = 1
  }
}

resource "sevalla_application_environment_variable" "config" {
  for_each = local.env

  application_id = sevalla_application.app.id
  key            = each.key
  value          = each.value
}

resource "sevalla_application_environment_variable" "secret" {
  for_each = local.secret_env_keys

  application_id = sevalla_application.app.id
  key            = each.key
  value          = local.secret_env[each.key]
  is_buildtime   = false
  is_runtime     = true
}

# No human ever sees it. Rotate with `terraform apply -replace=random_password.db`.
resource "random_password" "db" {
  length  = 40
  special = false
}

resource "sevalla_database" "main" {
  display_name = "problem_repo"
  type         = "postgresql"
  version      = "18"
  cluster_id   = module.placement.cluster_id
  # DB1; see ./placement before changing it.
  resource_type_id = module.placement.database_size_id
  db_name          = local.db_name
  db_user          = local.db_user
  db_password      = random_password.db.result

  lifecycle {
    prevent_destroy = true
  }
}

# Lets the application reach the database on its internal hostname.
resource "sevalla_database_internal_connection" "app" {
  database_id = sevalla_database.main.id
  target_id   = sevalla_application.app.id
  target_type = "app"
}

# Sevalla serves it through Cloudflare for SaaS once the maintainer adds the `dns_records` output
# on Namecheap by hand. Making it primary and disabling the *.sevalla.app domain are dashboard
# steps Terraform cannot express (decision #26).
resource "sevalla_application_domain" "site" {
  application_id = sevalla_application.app.id
  name           = local.domain
}
