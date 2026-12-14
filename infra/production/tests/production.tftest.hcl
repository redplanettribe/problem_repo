# The decisions ADR 0004, ADR 0007, ADR 0008 and decision #26 encode in this root, checked against
# a mocked apply, those of ADR 0016 for login mail and those of ADR 0024 for the images bucket: no
# Sevalla key, no AWS credentials and no state bucket are needed. random_password runs for real.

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

mock_provider "aws" {}

# The ARNs and the three Easy DKIM tokens as AWS gives them.
override_resource {
  target = aws_sesv2_email_identity.login
  values = {
    arn = "arn:aws:ses:us-east-1:123456789012:identity/login.soluciones.redplanettribe.org"
    dkim_signing_attributes = {
      tokens = ["dkimtoken1", "dkimtoken2", "dkimtoken3"]
    }
  }
}

override_resource {
  target = aws_sesv2_configuration_set.login
  values = {
    arn = "arn:aws:ses:us-east-1:123456789012:configuration-set/problem-repo-login"
  }
}

override_resource {
  target = aws_iam_access_key.ses_sender
  values = {
    id          = "AKIAEXAMPLEKEYID"
    secret      = "example-secret-access-key"
    create_date = "2026-12-09T12:00:00Z"
  }
}

override_resource {
  target = sevalla_application.app
  values = {
    id = "app-id"
  }
}

override_resource {
  target = sevalla_object_storage.images
  values = {
    id          = "images-bucket-id"
    endpoint    = "https://0123456789abcdef.r2.cloudflarestorage.com"
    bucket_name = "problem-repo-images-1a2b3c"
    access_key  = "example-image-store-key-id"
    secret_key  = "example-image-store-secret"
    # Public unless the configuration says otherwise, so images_bucket proves main.tf makes it
    # private.
    public_access = true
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
      SITE_URL                  = "https://soluciones.redplanettribe.org"
      API_INTERNAL_URL          = "http://127.0.0.1:8081"
      RUST_LOG                  = "info"
      LOG_FORMAT                = "json"
      PUBLIC_ORIGIN             = "https://soluciones.redplanettribe.org"
      LOGIN_CODE_SENDER         = "ses"
      AWS_REGION                = "us-east-1"
      AWS_ACCESS_KEY_ID         = "AKIAEXAMPLEKEYID"
      LOGIN_EMAIL_FROM          = "codigo@login.soluciones.redplanettribe.org"
      SES_CONFIGURATION_SET     = "problem-repo-login"
      OPERATOR_EMAIL_TO         = "privacy@redplanettribe.org"
      OPERATOR_EMAIL_FROM       = "avisos@login.soluciones.redplanettribe.org"
      IMAGE_STORE               = "bucket"
      IMAGE_STORE_ENDPOINT      = "https://0123456789abcdef.r2.cloudflarestorage.com"
      IMAGE_STORE_BUCKET        = "problem-repo-images-1a2b3c"
      IMAGE_STORE_ACCESS_KEY_ID = "example-image-store-key-id"
    }
    error_message = "The plain env vars must be exactly SITE_URL, API_INTERNAL_URL, RUST_LOG=info, LOG_FORMAT=json, the six plain login variables of spec #120, the two Operator email addresses of spec #202 and the four plain image store variables of spec #281."
  }

  assert {
    condition     = sevalla_application_environment_variable.config["PUBLIC_ORIGIN"].value == sevalla_application_environment_variable.config["SITE_URL"].value
    error_message = "PUBLIC_ORIGIN must come from the same source as SITE_URL."
  }

  assert {
    condition     = keys(sevalla_application_environment_variable.secret) == ["AWS_SECRET_ACCESS_KEY", "BLOCK_LIST_KEY", "DATABASE_URL", "IMAGE_STORE_SECRET_ACCESS_KEY"]
    error_message = "DATABASE_URL, AWS_SECRET_ACCESS_KEY, BLOCK_LIST_KEY and IMAGE_STORE_SECRET_ACCESS_KEY, and nothing else, must be secret env vars."
  }

  assert {
    condition     = nonsensitive(sevalla_application_environment_variable.secret["AWS_SECRET_ACCESS_KEY"].value) == "example-secret-access-key"
    error_message = "AWS_SECRET_ACCESS_KEY must be the sending key's secret."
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

# The key of the Blocked Login hash (ADR 0020): generated, so no human sees it. Replacing it
# voids the block list, which the ADR accepts.
run "block_list_key" {
  command = apply

  assert {
    condition     = nonsensitive(sevalla_application_environment_variable.secret["BLOCK_LIST_KEY"].value == random_password.block_list_key.result)
    error_message = "BLOCK_LIST_KEY must be the generated key."
  }

  assert {
    condition     = issensitive(random_password.block_list_key.result) && issensitive(sevalla_application_environment_variable.secret["BLOCK_LIST_KEY"].value)
    error_message = "BLOCK_LIST_KEY must never appear in a plan."
  }

  assert {
    condition     = length(nonsensitive(random_password.block_list_key.result)) == 64 && can(regex("^[A-Za-z0-9]+$", nonsensitive(random_password.block_list_key.result)))
    error_message = "The generated block list key must be 64 alphanumeric characters."
  }

  assert {
    condition     = random_password.block_list_key.length == 64 && !random_password.block_list_key.special && random_password.block_list_key.upper && random_password.block_list_key.lower && random_password.block_list_key.numeric
    error_message = "The block list key must be 64 alphanumeric characters."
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
      { type = "CNAME", name = "dkimtoken1._domainkey.login.soluciones.redplanettribe.org", host = "dkimtoken1._domainkey.login.soluciones", value = "dkimtoken1.dkim.amazonses.com" },
      { type = "CNAME", name = "dkimtoken2._domainkey.login.soluciones.redplanettribe.org", host = "dkimtoken2._domainkey.login.soluciones", value = "dkimtoken2.dkim.amazonses.com" },
      { type = "CNAME", name = "dkimtoken3._domainkey.login.soluciones.redplanettribe.org", host = "dkimtoken3._domainkey.login.soluciones", value = "dkimtoken3.dkim.amazonses.com" },
      { type = "MX", name = "bounce.login.soluciones.redplanettribe.org", host = "bounce.login.soluciones", value = "10 feedback-smtp.us-east-1.amazonses.com" },
      { type = "TXT", name = "bounce.login.soluciones.redplanettribe.org", host = "bounce.login.soluciones", value = "v=spf1 include:amazonses.com ~all" },
      { type = "TXT", name = "_dmarc.login.soluciones.redplanettribe.org", host = "_dmarc.login.soluciones", value = "v=DMARC1; p=reject; adkim=s; aspf=s" },
    ]
    error_message = "dns_records must list each record's type, full name, Namecheap host and value: the site's, then login mail's."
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
    condition = slice(output.dns_records, 0, 3) == [
      { type = "TXT", name = "_cf-custom-hostname.soluciones.redplanettribe.org", host = "_cf-custom-hostname.soluciones", value = "ownership-token" },
      { type = "TXT", name = "_acme-challenge.soluciones.redplanettribe.org", host = "_acme-challenge.soluciones", value = "acme-token" },
      { type = "A", name = "soluciones.redplanettribe.org", host = "soluciones", value = "203.0.113.10" },
    ]
    error_message = "dns_records must give full names whatever form Sevalla returns them in."
  }
}

run "login_mail_identity" {
  command = apply

  assert {
    condition     = aws_sesv2_email_identity.login.email_identity == "login.soluciones.redplanettribe.org"
    error_message = "Login mail must come from the domain identity login.soluciones.redplanettribe.org (ADR 0016)."
  }

  assert {
    condition     = aws_sesv2_email_identity.login.dkim_signing_attributes[0].next_signing_key_length == "RSA_2048_BIT"
    error_message = "The identity must sign with Easy DKIM."
  }

  assert {
    condition     = aws_sesv2_email_identity.login.configuration_set_name == "problem-repo-login"
    error_message = "The configuration set must be the identity's default."
  }

  assert {
    condition = (
      aws_sesv2_email_identity_mail_from_attributes.login.email_identity == "login.soluciones.redplanettribe.org"
      && aws_sesv2_email_identity_mail_from_attributes.login.mail_from_domain == "bounce.login.soluciones.redplanettribe.org"
    )
    error_message = "The identity's custom MAIL FROM must be bounce.login.soluciones.redplanettribe.org (ADR 0016)."
  }
}

run "configuration_set" {
  command = apply

  assert {
    condition     = toset(aws_sesv2_configuration_set.login.suppression_options[0].suppressed_reasons) == toset(["BOUNCE", "COMPLAINT"])
    error_message = "The configuration set must suppress addresses that bounce or complain."
  }

  assert {
    condition     = aws_sesv2_configuration_set.login.reputation_options[0].reputation_metrics_enabled
    error_message = "The configuration set must record reputation metrics."
  }

  assert {
    condition     = aws_sesv2_configuration_set.login.delivery_options[0].max_delivery_seconds == 600
    error_message = "SES must stop retrying a Login code once it has expired, 10 minutes after sending (ADR 0012)."
  }
}

run "sending_key" {
  command = apply

  assert {
    condition     = aws_iam_user.ses_sender.path == "/problem-repo/" && aws_iam_user.ses_sender.name == "ses-sender"
    error_message = "The API must send as the IAM user /problem-repo/ses-sender."
  }

  assert {
    condition     = aws_iam_user_policy.ses_sender.user == "ses-sender" && aws_iam_access_key.ses_sender.user == "ses-sender"
    error_message = "The policy and the one access key must belong to ses-sender."
  }

  # The whole policy, so a second statement, action or resource fails here.
  assert {
    condition = jsondecode(aws_iam_user_policy.ses_sender.policy) == {
      Version = "2012-10-17"
      Statement = [{
        Sid    = "SendLoginCodes"
        Effect = "Allow"
        Action = "ses:SendEmail"
        Resource = [
          "arn:aws:ses:us-east-1:123456789012:identity/login.soluciones.redplanettribe.org",
          "arn:aws:ses:us-east-1:123456789012:configuration-set/problem-repo-login",
        ]
        Condition = {
          StringEquals = {
            "ses:FromAddress" = [
              "codigo@login.soluciones.redplanettribe.org",
              "avisos@login.soluciones.redplanettribe.org",
            ]
          }
        }
      }]
    }
    error_message = "The sending key may only ses:SendEmail, on our identity and configuration set, from codigo@ or avisos@login.soluciones.redplanettribe.org."
  }

  assert {
    condition     = output.ses_sender_key_created_at == "2026-12-09T12:00:00Z"
    error_message = "ses_sender_key_created_at must be the access key's creation time, for the weekly key-age check."
  }
}

# The private bucket the API alone reads and writes (ADR 0024). Its guard against a plan that
# destroys it is tests/refused/images-bucket.tftest.hcl.
run "images_bucket" {
  command = apply

  assert {
    condition     = sevalla_object_storage.images.public_access == false
    error_message = "The images bucket must be private: no browser reaches it, the API serves every picture (ADR 0024)."
  }

  assert {
    condition     = sevalla_object_storage.images.location == "enam"
    error_message = "The images bucket must sit in enam, the location that matches the application's us-ashburn-1."
  }
}

# Set from the bucket's attributes, apart from the AWS_* names SES owns (spec #281).
run "image_store_env_vars" {
  command = apply

  assert {
    condition = (
      sevalla_application_environment_variable.config["IMAGE_STORE"].value == "bucket"
      && sevalla_application_environment_variable.config["IMAGE_STORE_ENDPOINT"].value == sevalla_object_storage.images.endpoint
      && sevalla_application_environment_variable.config["IMAGE_STORE_BUCKET"].value == sevalla_object_storage.images.bucket_name
      && nonsensitive(sevalla_application_environment_variable.config["IMAGE_STORE_ACCESS_KEY_ID"].value == sevalla_object_storage.images.access_key)
    )
    error_message = "IMAGE_STORE must be bucket, and its endpoint, bucket and access key ID must come from the images bucket."
  }

  assert {
    condition     = nonsensitive(sevalla_application_environment_variable.secret["IMAGE_STORE_SECRET_ACCESS_KEY"].value == sevalla_object_storage.images.secret_key)
    error_message = "IMAGE_STORE_SECRET_ACCESS_KEY must be the images bucket's secret key."
  }

  assert {
    condition     = issensitive(sevalla_application_environment_variable.secret["IMAGE_STORE_SECRET_ACCESS_KEY"].value)
    error_message = "IMAGE_STORE_SECRET_ACCESS_KEY must never appear in a plan."
  }
}
