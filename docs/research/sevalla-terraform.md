# Research: Sevalla capabilities and Terraform support

Question: [#2](https://github.com/redplanettribe/problem_repo/issues/2), part of the repository-base map [#1](https://github.com/redplanettribe/problem_repo/issues/1).
Researched on 2026-12-07 against primary sources only (docs.sevalla.com, the Terraform Registry, the provider repository, HashiCorp docs).
Sevalla's docs change often, so re-check prices and limits before committing to them.

Items marked **Unverified** could not be confirmed from a primary source and should be tested or asked to Sevalla support.

## 1. Terraform provider

### Status

There is an official, vendor-maintained provider with the registry address `sevalla/sevalla`.
Source: [Sevalla docs, Terraform provider](https://docs.sevalla.com/developer-tools/terraform.md), [Terraform Registry](https://registry.terraform.io/providers/sevalla/sevalla/latest).

- Repository: [github.com/sevalla/terraform-provider-sevalla](https://github.com/sevalla/terraform-provider-sevalla), MIT licensed, created 2026-03-06, last pushed 2026-12-07 (GitHub API, `repos/sevalla/terraform-provider-sevalla`).
- Latest release is v1.2.1 (2026-10-28), and the docs pin `version = "~> 1.2"` with Terraform 1.0 or later ([releases](https://github.com/sevalla/terraform-provider-sevalla/releases)).
- The old address `sevalla-hosting/sevalla` stops at 1.1.0 and needs `terraform state replace-provider` to migrate ([docs](https://docs.sevalla.com/developer-tools/terraform.md)).
- Authentication is an API key in the `api_key` argument or the `SEVALLA_API_KEY` environment variable ([docs](https://docs.sevalla.com/developer-tools/terraform.md)).
- The provider is young (about 9 months old, 1 star, 2 open issues at the time of writing), so expect rough edges.

### Coverage

The provider has 29 resources and 20 data sources ([docs](https://docs.sevalla.com/developer-tools/terraform.md), [resource docs folder](https://github.com/sevalla/terraform-provider-sevalla/tree/main/docs/resources)).
Everything the walking skeleton needs is covered:

| Need | Resource |
|---|---|
| Application (Git or Docker image source, Dockerfile build, auto-deploy, deploy paths) | `sevalla_application` ([doc](https://github.com/sevalla/terraform-provider-sevalla/blob/main/docs/resources/application.md)) |
| Processes (web, worker, cron, job), size, scaling, start command, port, HTTP probes, job start policy | `sevalla_application_process` ([doc](https://github.com/sevalla/terraform-provider-sevalla/blob/main/docs/resources/application_process.md)) |
| Environment variables, including secret ones | `sevalla_application_environment_variable`, `sevalla_global_environment_variable` |
| Custom domains | `sevalla_application_domain` |
| Deploy hook URL for CI | `sevalla_application_deployment_hook` |
| Triggering a deployment | `sevalla_application_deployment` |
| Managed database | `sevalla_database` ([doc](https://github.com/sevalla/terraform-provider-sevalla/blob/main/docs/resources/database.md)) |
| App to DB private networking | `sevalla_database_internal_connection` ([doc](https://github.com/sevalla/terraform-provider-sevalla/blob/main/docs/resources/database_internal_connection.md)) |
| Registry credential for private images | `sevalla_docker_registry` |
| Object storage bucket | `sevalla_object_storage` |
| Lookups (locations, sizes) | `sevalla_clusters`, `sevalla_process_resource_types`, `sevalla_database_resource_types` data sources |

### Gaps and gotchas

- Creating an application does not deploy it, and `sevalla_application_deployment` defaults to `is_restart = true`, which redeploys the existing build ([docs](https://docs.sevalla.com/developer-tools/terraform.md)).
- Destroying a `sevalla_application_deployment` does not cancel or undo the deployment, and the resource cannot be imported ([docs](https://docs.sevalla.com/developer-tools/terraform.md)).
  Conclusion: Terraform should own infrastructure, and CI should own deployments.
- Changing `cluster_id` replaces an application or database, and changing a database's `type`, `version`, `db_name` or `db_user` replaces it, which deletes its data ([docs](https://docs.sevalla.com/developer-tools/terraform.md)).
  Use `lifecycle { prevent_destroy = true }` on the database.
- Resizing a DB1 database on OCI clusters deletes its backups ([database resource doc](https://github.com/sevalla/terraform-provider-sevalla/blob/main/docs/resources/database.md)).
- The state stores database passwords and environment variable values in plain text, including secret ones, so the backend must be encrypted with restricted access ([docs](https://docs.sevalla.com/developer-tools/terraform.md)).
- The API never returns secret variable values, so Terraform cannot detect drift on them ([docs](https://docs.sevalla.com/developer-tools/terraform.md)).
- The Terraform internal connection resource has only `database_id`, `target_id` and `target_type`, with no switch for the dashboard's "add environment variables" option ([resource doc](https://github.com/sevalla/terraform-provider-sevalla/blob/main/docs/resources/database_internal_connection.md)).
  The official example therefore builds `DATABASE_URL` itself from `internal_hostname`, `internal_port` and the password variable ([docs](https://docs.sevalla.com/developer-tools/terraform.md)).
- The docs' own example uses `application_id` on `sevalla_database_internal_connection`, while the resource doc says `target_id`; follow the resource doc.
- **Unverified:** how the web process that Sevalla creates automatically with an application should be brought under Terraform.
  An application allows exactly one web process ("App cannot have multiple web processes", [limits](https://docs.sevalla.com/platform/limits.md)), and processes import with `<application_id>/<process_id>` ([docs](https://docs.sevalla.com/developer-tools/terraform.md)).
  The likely path is an `import` block for the default web process, but neither the docs nor the provider docs say so.
- **Unverified:** whether database backup targets (external backups) can be configured through Terraform; no backup attribute appears in the database resource doc.

### Fallbacks

- REST API v3 with an OpenAPI spec ([API docs](https://docs.sevalla.com/developer-tools/api.md), [reference](https://api-docs.sevalla.com), [OpenAPI](https://api.sevalla.com/v3/openapi.json)).
- The `@sevalla/cli` CLI, for example `sevalla apps deployments trigger <app-id> --branch main` ([deployments](https://docs.sevalla.com/applications/deployments.md), [CLI](https://docs.sevalla.com/developer-tools/cli.md)).
- The `sevalla/sevalla-deploy` GitHub Action ([GitHub Actions](https://docs.sevalla.com/developer-tools/github-actions.md)).

## 2. Two processes (Node SSR + Rust) behind one public port

### What Sevalla documents

- An application has exactly one web process, which serves HTTP on the application's domains ([processes](https://docs.sevalla.com/applications/processes.md), [limits](https://docs.sevalla.com/platform/limits.md)).
- The web process listens on `8080` by default, Sevalla passes the port in `PORT`, and the server must bind `0.0.0.0` ([processes](https://docs.sevalla.com/applications/processes.md), [networking](https://docs.sevalla.com/applications/networking.md)).
- Ports 15000, 15001, 15004, 15006, 15008, 15009, 15020, 15021, 15053 and 15090 are reserved ([networking](https://docs.sevalla.com/applications/networking.md)).
- The image's `ENTRYPOINT` and `CMD` start the web process unless a start command is set, which then runs with `/bin/sh -l -c` ([Dockerfile builds](https://docs.sevalla.com/applications/builds/dockerfile.md)).
- That shell does not forward `SIGTERM`, so long-running commands should use `exec` ([processes](https://docs.sevalla.com/applications/processes.md)).
- On stop, `SIGTERM` is sent and the instance is killed 30 s later; exceeding the memory limit kills it with exit code 137 ([limits](https://docs.sevalla.com/platform/limits.md)).
- Health checks are HTTP GET readiness and liveness probes on the web process only, off by default, defaulting to path `/`, port `8080`, period 10 s, timeout 1 s, failure threshold 3 ([processes](https://docs.sevalla.com/applications/processes.md)).
- Without a readiness probe, an instance receives traffic as soon as its container starts ([processes](https://docs.sevalla.com/applications/processes.md)).
- Each instance of each process is sized and billed separately ([scaling](https://docs.sevalla.com/applications/scaling.md)).
- Images must be `linux/amd64` ([limits](https://docs.sevalla.com/platform/limits.md)).

### What Sevalla does not document

- Running several processes inside one container, or process managers such as supervisord, s6 or PM2, is not mentioned anywhere I read ([processes](https://docs.sevalla.com/applications/processes.md), [Dockerfile builds](https://docs.sevalla.com/applications/builds/dockerfile.md)).
  Nothing forbids it either: the container runs whatever the image's entrypoint starts.
- **Unverified:** whether a web process can reach a background worker of the same application on its internal hostname without an internal connection.
  The docs only describe internal hostnames being reached by other services "through an internal connection" ([networking](https://docs.sevalla.com/applications/networking.md)).

### Options

- **A. One container, two processes (fits the "one instance" constraint).**
  Node SSR listens on `$PORT` (public), Rust listens on `127.0.0.1:<internal port>`, and Node proxies `/api` and calls Rust over localhost during SSR.
  A small init/supervisor (for example tini plus a script, or s6-overlay) must forward `SIGTERM` and must exit if either child dies, so Sevalla restarts the instance.
  A liveness probe on a Node endpoint that also checks Rust covers the case where one child hangs.
  Both share one instance's memory, so H1 (0.3 GB) is tight and S1 (1 GB) is the realistic floor.
- **B. Same application and image, Rust as a background worker with a private port.**
  This is the Sevalla-native shape, but it is a second billed instance and same-app reachability is unverified (see above).

## 3. Deploy model and GitHub Actions

Triggers documented by Sevalla ([deployments](https://docs.sevalla.com/applications/deployments.md)):

- Auto-deploy on every push to the default branch, for private GitHub, GitLab and Bitbucket repositories only, not public repositories or Docker images.
  Deploy paths can filter which changes deploy.
- Deploy hook: a secret URL that takes an empty `POST` and always deploys the latest commit of the default branch.
- API "Trigger deployment" from a branch, commit, image, or restart, plus the CLI equivalent.
- Docker image sources skip the build; Sevalla is not notified of pushes to a registry, so CI must call the deploy hook or API after pushing ([Docker images](https://docs.sevalla.com/applications/docker-images.md)).
- Private images need a registry credential for Docker Hub, GHCR or GitLab Registry; public images need none ([Docker images](https://docs.sevalla.com/applications/docker-images.md)).

Rollout behaviour ([deployments](https://docs.sevalla.com/applications/deployments.md)):

- Zero-downtime: new instances start, receive traffic once ready, then old ones stop (readiness depends on the readiness probe).
- Processes of type `job` can run before or after a deployment; if a before-deployment job fails, nothing changes and the previous version keeps running ([deployments](https://docs.sevalla.com/applications/deployments.md), [processes](https://docs.sevalla.com/applications/processes.md)).
  Jobs time out after 10 minutes by default, configurable up to 3,600 s ([limits](https://docs.sevalla.com/platform/limits.md)).
  This is the natural hook for database migrations.
- Rollback without rebuild exists for Git sources only; for images, redeploy an earlier deployment ([deployments](https://docs.sevalla.com/applications/deployments.md)).
- One deployment per application at a time, others queue, and a whole deployment has a 30 minute limit ([limits](https://docs.sevalla.com/platform/limits.md)).
- The build machine has 4 vCPU and 8 GB ([limits](https://docs.sevalla.com/platform/limits.md)).

GitHub Actions ([GitHub Actions](https://docs.sevalla.com/developer-tools/github-actions.md)):

- Sevalla recommends the `sevalla/sevalla-deploy@v2.0.0` action when a deploy should wait for tests, with `needs: test` and `wait-for-finish: true`.
- It needs an API key secret with `APP:UPDATE` and `APP:READ` scoped to that application.
- If auto-deploy is also on, turn it off to avoid double deploys.
- The docs also show building and pushing an image in the workflow (for example `ghcr.io/acme/storefront:${{ github.sha }}`) and then deploying that tag.
- **Unverified:** whether `sevalla-deploy@v2.0.0` can deploy a specific image tag; the documented example deploys a branch.
  The API and CLI can deploy an image ([deployments](https://docs.sevalla.com/applications/deployments.md)).

Two workable pipelines:

- **Git source, Dockerfile build on Sevalla:** auto-deploy off, CI runs checks then calls the action with `branch: main`.
  Rust release builds count as build minutes at $0.02/min and must fit the 30 minute deployment limit.
- **Image built in CI:** CI builds a `linux/amd64` image, pushes it to GHCR (public, so no credential), then triggers a deployment of that tag via API or CLI.
  No Sevalla build minutes, builds cache in GitHub, and what was tested is exactly what ships; rollback means redeploying an earlier deployment.

## 4. Managed Postgres

- Versions: PostgreSQL 18, 17 and 16, newest is the default; pgvector and PostGIS can be enabled only at creation, pg_cron via API only ([overview](https://docs.sevalla.com/databases/overview.md), [create](https://docs.sevalla.com/databases/create.md)).
- Smallest tier: DB1, 0.25 CPU, 0.25 GB RAM, 1 GB storage, $5/month; next is DB2, 0.5 CPU, 2 GB RAM, 5 GB storage, $34/month ([overview](https://docs.sevalla.com/databases/overview.md)).
- The dashboard marks DB1 "not recommended for production" ([pricing](https://docs.sevalla.com/billing/pricing.md)); the overview attaches that warning explicitly to MySQL and MariaDB ([overview](https://docs.sevalla.com/databases/overview.md)).
- Sizes only go up, storage is tied to the size, and storage cannot shrink ([overview](https://docs.sevalla.com/databases/overview.md)).
- One database and one user per server ([overview](https://docs.sevalla.com/databases/overview.md)).
- Connection limit: 100 for DB1 PostgreSQL; other sizes are not published ([limits](https://docs.sevalla.com/platform/limits.md)).
  No pooler is documented.
- High availability or failover is not documented ([overview](https://docs.sevalla.com/databases/overview.md)).
- Backups for newly created databases are "external backups": scheduled dumps to S3-compatible buckets.
  If left on at creation, there is one target, a Sevalla bucket with a daily dump kept 7 days ([backups](https://docs.sevalla.com/databases/backups.md)).
  Schedules can be hourly, daily or weekly, up to 5 targets, retention 1 to 365 days, and restores replace all data.
  There is no point-in-time recovery ([backups](https://docs.sevalla.com/databases/backups.md)).
  The bucket is billed as object storage at $0.02/GB-month ([pricing](https://docs.sevalla.com/billing/pricing.md)).
- Private networking: an internal connection opens the private network between app and database, same location only, and traffic stays in the data center ([connect](https://docs.sevalla.com/databases/connect.md), [networking](https://docs.sevalla.com/applications/networking.md)).
- External (public) access is off by default and can be IP-restricted ([connect](https://docs.sevalla.com/databases/connect.md)).
- Credentials: the dashboard can inject `DB_HOST`, `DB_PORT`, `DB_DATABASE`, `DB_USERNAME`, `DB_PASSWORD` and `DB_URL` as copies that update only on the next deploy ([connect](https://docs.sevalla.com/databases/connect.md)).
  With Terraform, set `DATABASE_URL` yourself from the database attributes, as the official example does ([docs](https://docs.sevalla.com/developer-tools/terraform.md)).
- TLS is on for new databases but not required, and the injected `DB_URL` does not use TLS ([connect](https://docs.sevalla.com/databases/connect.md)).
- Locations: applications and databases share 20 OCI locations, including Santiago (`sa-santiago-1`) and Sao Paulo (`sa-saopaulo-1`); a database cannot move location ([locations](https://docs.sevalla.com/service-information/data-center-locations.md), [create](https://docs.sevalla.com/databases/create.md)).

## 5. Pricing for the smallest viable setup

Prices in USD before tax ([pricing](https://docs.sevalla.com/billing/pricing.md)):

| Item | Size | Monthly |
|---|---|---|
| Web process | H1: 0.3 CPU, 0.3 GB, no custom domains | $5 |
| Web process | S1: 0.5 CPU, 1 GB | $10 |
| Postgres | DB1: 0.25 CPU, 0.25 GB, 1 GB | $5 |
| Postgres | DB2: 0.5 CPU, 2 GB, 5 GB | $34 |
| Build time (Git sources only) | per minute | $0.02 |
| App bandwidth | per GB outgoing | $0.10 |
| Object storage (backup dumps, state) | per GB-month | $0.02 |

- A web process on H1 cannot use custom domains ([limits](https://docs.sevalla.com/platform/limits.md)).
- Usage is metered by the second and billed monthly; there is no spending cap, but usage alerts exist ([billing](https://docs.sevalla.com/billing/overview.md)).
- A card is required before any resource can be created, and the first company gets $20 of credit; no open source discount is documented ([billing](https://docs.sevalla.com/billing/overview.md)).

Smallest viable setups:

- Bare minimum, no custom domain: H1 + DB1 = about $10/month plus bandwidth.
- Realistic minimum with a custom domain and room for Node + Rust in one container: S1 + DB1 = about $15/month plus bandwidth and backup storage (cents).
- If DB1 proves too small: S1 + DB2 = about $44/month.

## 6. Terraform state

Sevalla does not host state, and its docs only say to use an encrypted backend with restricted access because secrets are stored in plain text ([docs](https://docs.sevalla.com/developer-tools/terraform.md)).

- **HCP Terraform Free:** free organizations are limited to 500 managed resources and one concurrent remote run, with unlimited team members but no teams ([HCP Terraform overview](https://developer.hashicorp.com/terraform/cloud-docs/overview)).
  State is hosted, encrypted, and access-controlled, and it supports GitHub Actions via API tokens.
  The pricing page did not show the Free plan details when fetched, so confirm it is still offered at sign-up ([pricing](https://www.hashicorp.com/en/pricing)).
- **S3 backend on AWS S3:** native locking with `use_lockfile = true`, DynamoDB locking is deprecated, `encrypt` enables server-side encryption ([S3 backend](https://developer.hashicorp.com/terraform/language/backend/s3)).
  Costs cents per month but adds an AWS account to manage.
- **S3 backend on Sevalla object storage:** buckets are S3-compatible on Cloudflare R2, with per-bucket keys, at $0.02/GB-month ([object storage](https://docs.sevalla.com/object-storage/overview.md)).
  HashiCorp supports non-AWS S3 services only on a "best effort" basis, using `endpoints.s3`, `use_path_style` and the `skip_*` flags ([S3 backend](https://developer.hashicorp.com/terraform/language/backend/s3)).
  **Unverified:** that `use_lockfile` works against R2 through Sevalla buckets, and whether versioning or encryption at rest is documented for these buckets.
  A chicken-and-egg issue applies: the bucket cannot be managed by the same Terraform state that it stores.

## Implications for this project

- **Terraform provider:** Use the official `sevalla/sevalla` provider (~> 1.2), which covers application, processes, env vars, domain, deploy hook, Postgres and internal connection.
  Keep deployments out of Terraform; CI triggers them.
  Protect the database with `prevent_destroy`, build `DATABASE_URL` in Terraform, and plan to `import` the auto-created web process (verify in a spike).
  Fallbacks are the REST API v3, the CLI, and the `sevalla-deploy` action.
- **Two processes behind one port:** Not documented either way, but a single Dockerfile whose entrypoint runs a small supervisor (Node on `$PORT`, Rust on localhost) works within Sevalla's model of one web process per app.
  The supervisor must forward `SIGTERM` and exit when either child dies; add readiness and liveness probes; use S1 (1 GB), not H1.
  Splitting Rust into a worker process is the native alternative but costs a second instance and its same-app networking is unverified.
- **Deploys:** Auto-deploy does not work for public repositories, and this repo is public OSS, so deploys must come from GitHub Actions anyway.
  Preferred: CI builds and pushes a `linux/amd64` image to public GHCR after checks pass on `main`, then triggers a deployment of that tag (API or CLI; check the action's image support).
  Run migrations as a `job` process with the `beforeDeployment` start policy, so a failed migration leaves the old version running.
- **Managed Postgres:** Start on DB1 (PostgreSQL 18, $5, 100 connections, 0.25 GB RAM) in the same location as the app, with external backups left on (daily dump, 7 days) and TLS on.
  Avoid resizing DB1 casually since that deletes backups on OCI, and expect to move to DB2 ($34) if load appears.
  Pick Santiago or Sao Paulo as the location (closest to Quito; latency not measured here).
- **Pricing:** About $15/month (S1 + DB1) plus cents of bandwidth and backup storage; H1 + DB1 at about $10 is possible only until a custom domain is attached.
- **Terraform state:** Prefer HCP Terraform Free (hosted, encrypted, locking, free within 500 resources) if still offered; otherwise an S3 bucket on AWS with `use_lockfile` and `encrypt`.
  Never commit state to the public repo, since it holds the DB password in plain text.
