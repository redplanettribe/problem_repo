# The production side of ADR 0004: the Sevalla application with its web and migration job
# processes and env vars, the Postgres database and their internal connection, and the custom
# domain (decision #26). The API key comes from SEVALLA_API_KEY.
#
# It is also the sending side of ADR 0016: the SES domain identity Login codes are mailed from, its
# configuration set and the IAM user the API sends as, in the dedicated AWS account. AWS
# credentials come from the environment: CI's OIDC role, or a maintainer's SSO session.
#
# And it holds the private bucket of ADR 0024, where the API keeps the pictures Members upload.
#
# Terraform does not manage deployments: CI deploys each image by digest with
# sevalla/sevalla-deploy (ADR 0008). Creating or destroying any resource here is a
# maintainer-local apply with a short-lived broad key; CI's keys and roles can only read and update,
# and only read the images bucket.

provider "sevalla" {}

# SES reputation, quotas and suppression belong to an account and region (ADR 0016).
provider "aws" {
  region = local.aws_region
}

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

  # Sevalla's object storage names its locations as Cloudflare R2 does, not as its clusters; the
  # bucket goes where the application runs. A location missing here fails the plan rather than
  # putting the pictures far from the API.
  object_storage_locations = { "us-ashburn-1" = "enam" }

  # Alphanumeric, so the password needs no escaping in the URL.
  database_url = "postgres://${sevalla_database.main.db_user}:${random_password.db.result}@${sevalla_database.main.internal_hostname}:${sevalla_database.main.internal_port}/${sevalla_database.main.db_name}"

  # us-east-1 sits in the same metro as Sevalla's us-ashburn-1 (ADR 0016). infra/bootstrap/'s
  # roles name the region, the identity, the configuration set and the user's path too; change
  # both together.
  aws_region = "us-east-1"
  # Mail comes from a subdomain of its own, so the apex's DMARC and other mail stay untouched.
  mail_domain      = "login.${local.domain}"
  mail_from_domain = "bounce.${local.mail_domain}"
  login_email_from = "codigo@${local.mail_domain}"
  # Reports and warnings reach the Operator's mailbox from the same identity, under an address
  # of their own (spec #202).
  operator_email_to   = "privacy@${local.zone}"
  operator_email_from = "avisos@${local.mail_domain}"
  sending_addresses   = [local.login_email_from, local.operator_email_from]
  configuration_set   = "problem-repo-login"

  # The records SES and receivers need on the zone (ADR 0016): the three Easy DKIM CNAMEs, the
  # custom MAIL FROM's MX and SPF, and DMARC for the mail domain alone.
  mail_dns_records = concat(
    [
      for token in aws_sesv2_email_identity.login.dkim_signing_attributes[0].tokens : {
        type  = "CNAME"
        name  = "${token}._domainkey.${local.mail_domain}"
        value = "${token}.dkim.amazonses.com"
      }
    ],
    [
      # Namecheap's form takes the priority, 10, in a field of its own.
      { type = "MX", name = local.mail_from_domain, value = "10 feedback-smtp.${local.aws_region}.amazonses.com" },
      { type = "TXT", name = local.mail_from_domain, value = "v=spf1 include:amazonses.com ~all" },
      # No `rua`: nobody reads reports. Under `aspf=s` the MAIL FROM domain, a subdomain of the
      # From domain, does not align, so DMARC passes on DKIM, which aligns exactly.
      { type = "TXT", name = "_dmarc.${local.mail_domain}", value = "v=DMARC1; p=reject; adkim=s; aspf=s" },
    ],
  )

  # Plain configuration, visible in plans.
  env = {
    SITE_URL = local.site_url
    # The origin the API's CSRF check compares `Origin` with (ADR 0011).
    PUBLIC_ORIGIN = local.site_url
    # Login codes go out through SES (ADR 0016). The API reads the key from the AWS SDK's
    # standard names, though it signs its one request itself.
    LOGIN_CODE_SENDER     = "ses"
    AWS_REGION            = local.aws_region
    AWS_ACCESS_KEY_ID     = aws_iam_access_key.ses_sender.id
    LOGIN_EMAIL_FROM      = local.login_email_from
    SES_CONFIGURATION_SET = aws_sesv2_configuration_set.login.configuration_set_name
    # The Operator's email goes out the way LOGIN_CODE_SENDER says Login codes do (spec #202).
    OPERATOR_EMAIL_TO   = local.operator_email_to
    OPERATOR_EMAIL_FROM = local.operator_email_from
    # The API keeps pictures in the images bucket (ADR 0024), under names of their own: the AWS_*
    # ones belong to SES. The key ID is no secret, as AWS_ACCESS_KEY_ID is none, but the provider
    # marks it sensitive, so plans redact its value.
    IMAGE_STORE               = "bucket"
    IMAGE_STORE_ENDPOINT      = sevalla_object_storage.images.endpoint
    IMAGE_STORE_BUCKET        = sevalla_object_storage.images.bucket_name
    IMAGE_STORE_ACCESS_KEY_ID = sevalla_object_storage.images.access_key
    # The Rust API inside the same container (ADR 0003).
    API_INTERNAL_URL = "http://127.0.0.1:8081"
    RUST_LOG         = "info"
    LOG_FORMAT       = "json"
  }
  # Secrets: runtime only, and never printed by a plan. The keys stay outside the sensitive map,
  # because Terraform refuses sensitive `for_each` keys.
  secret_env_keys = toset(["DATABASE_URL", "AWS_SECRET_ACCESS_KEY", "BLOCK_LIST_KEY", "IMAGE_STORE_SECRET_ACCESS_KEY"])
  secret_env = sensitive({
    DATABASE_URL                  = local.database_url
    AWS_SECRET_ACCESS_KEY         = aws_iam_access_key.ses_sender.secret
    BLOCK_LIST_KEY                = random_password.block_list_key.result
    IMAGE_STORE_SECRET_ACCESS_KEY = sevalla_object_storage.images.secret_key
  })

  # Sevalla's dns_records is a JSON object: a list of `name`, `type` and `value` records per
  # group, plus a `status` object. Null until Sevalla needs records.
  dns_record_groups_json = jsondecode(coalesce(sevalla_application_domain.site.dns_records, "{}"))
  # The groups, in the order the domain needs them: the ownership TXT, the certificate's TXT,
  # then the A record pointing at Sevalla. outputs.tf refuses a group not named here.
  dns_record_groups = ["verification", "ssl", "origin"]
  # Each record with its full name whether the API gives it full, with a trailing dot, or
  # relative to the zone.
  site_dns_records = [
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

# Keys the hash that keeps a departed Blocked Login blocked (ADR 0020). No human ever sees it.
# Replacing it, with `terraform apply -replace=random_password.block_list_key`, voids the block
# list, which the ADR accepts.
resource "random_password" "block_list_key" {
  length  = 64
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

# The pictures Members upload, the only copy of each, with no backup (ADR 0024). Private, with no
# CORS policy: only the API talks to it, with the S3 keys Sevalla returns once, when it creates the
# bucket. They sit in state, and an imported bucket would have none, so Terraform creates it.
# No CI key may create, change or delete it (ADR 0004): any change here is a maintainer-local
# apply, and the provider has no way to roll its keys.
resource "sevalla_object_storage" "images" {
  display_name  = "problem_repo-images"
  location      = local.object_storage_locations[module.placement.location]
  public_access = false

  lifecycle {
    prevent_destroy = true
  }
}

# Sevalla serves it through Cloudflare for SaaS once the maintainer adds the `dns_records` output
# on Namecheap by hand. Making it primary and disabling the *.sevalla.app domain are dashboard
# steps Terraform cannot express (decision #26).
resource "sevalla_application_domain" "site" {
  application_id = sevalla_application.app.id
  name           = local.domain
}

# Suppresses addresses that bounce or complain, which keeps the account's rates down with no
# event destination to run (ADR 0016). A code to a suppressed address is silently not delivered.
resource "aws_sesv2_configuration_set" "login" {
  configuration_set_name = local.configuration_set

  suppression_options {
    suppressed_reasons = ["BOUNCE", "COMPLAINT"]
  }

  reputation_options {
    reputation_metrics_enabled = true
  }

  # A Login code expires 10 minutes after it is sent (ADR 0012), so SES stops retrying a slow
  # receiver then rather than after its default 14 hours. Declared in full because the provider
  # reads an unset block back as max_delivery_seconds = 0 and plans to remove it on every run.
  # OPTIONAL is SES's default: a receiver without TLS still gets its code.
  delivery_options {
    max_delivery_seconds = 600
    tls_policy           = "OPTIONAL"
  }
}

# The one identity Terraform manages. It verifies once the DKIM records of the `dns_records`
# output are on Namecheap; the SES production access request is filed by hand after that.
resource "aws_sesv2_email_identity" "login" {
  email_identity         = local.mail_domain
  configuration_set_name = aws_sesv2_configuration_set.login.configuration_set_name

  dkim_signing_attributes {
    next_signing_key_length = "RSA_2048_BIT"
  }
}

# behavior_on_mx_failure keeps its default, USE_DEFAULT_VALUE: were the MX record lost, mail
# would still go out, with amazonses.com as its MAIL FROM, rather than be rejected.
resource "aws_sesv2_email_identity_mail_from_attributes" "login" {
  email_identity   = aws_sesv2_email_identity.login.email_identity
  mail_from_domain = local.mail_from_domain
}

# Sevalla has no workload identity, so the API sends as this user with a static key, the one
# long-lived AWS credential (ADR 0016).
resource "aws_iam_user" "ses_sender" {
  name = "ses-sender"
  path = "/problem-repo/"
}

# Its name and Sid predate the Operator's address and stay, so widening it is an in-place update.
# Changing it is a maintainer-local apply: tf-apply has no IAM write (ADR 0016).
resource "aws_iam_user_policy" "ses_sender" {
  name = "send-login-codes"
  user = aws_iam_user.ses_sender.name

  policy = jsonencode({
    Version = "2012-10-17"
    Statement = [{
      Sid    = "SendLoginCodes"
      Effect = "Allow"
      Action = "ses:SendEmail"
      # SES checks a send against the identity and the configuration set it names.
      Resource = [
        aws_sesv2_email_identity.login.arn,
        aws_sesv2_configuration_set.login.arn,
      ]
      Condition = {
        # A list matches any of its values (IAM's condition evaluation logic).
        StringEquals = { "ses:FromAddress" = local.sending_addresses }
      }
    }]
  })
}

# Its secret sits in state beside the database password. Rotate yearly, in a maintainer-local
# apply, with `terraform apply -replace=aws_iam_access_key.ses_sender`; the weekly check fails
# once `ses_sender_key_created_at` is more than 365 days old.
resource "aws_iam_access_key" "ses_sender" {
  user = aws_iam_user.ses_sender.name
}
