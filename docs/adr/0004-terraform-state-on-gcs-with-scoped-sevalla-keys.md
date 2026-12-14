# Terraform state on GCS, applied by CI with resource-scoped Sevalla keys

Infra is Terraform with the official `sevalla/sevalla` provider, and its state holds the database password and secret env values in plain text.
State lives in a Google Cloud Storage bucket, and GitHub Actions reaches it through Workload Identity Federation, so no long-lived cloud credential is stored anywhere.
CI runs `terraform plan` on pull requests and `terraform apply` on merge to `main`, using Sevalla API keys scoped with `id_resource` to this project's application and database only.
The Sevalla company is shared with another project, and scoped keys keep a leaked CI secret from reaching that project's apps or database.
App and database live in `us-ashburn-1`, the closest Sevalla location to Ecuador (about 90 ms, against about 175 ms for Santiago and 185 ms for Sao Paulo).

## Considered Options

- **HCP Terraform Free**: hosted state with a UI and run history, but CI needs a stored long-lived API token, and its free-tier terms already changed once (the legacy plan ended on 2026-03-31).
- **AWS S3 with `use_lockfile`**: equivalent to GCS, but a new AWS account with no advantage over GCP.
- **Sevalla object storage (Cloudflare R2)**: one vendor fewer, but locking and encryption at rest are unverified.
- **A separate Sevalla company**: full isolation, but resource-scoped keys give the same blast radius for CI without a second company and billing.
- **OpenTofu**: tried and reverted, because the `sevalla/sevalla` provider is not on the OpenTofu registry.

## Consequences

- Three flat root modules, each with its own state prefix in the bucket:
  `infra/bootstrap/` (GCP project resources: bucket, workload identity pool and provider, service accounts, IAM), applied once locally by a maintainer and then migrated into the bucket;
  `infra/production/` (Sevalla project, application, imported web process, migration job process, env vars, database, internal connection);
  `infra/access/` (the scoped CI keys), applied only by maintainers, never by CI.
- The bucket is in `us-east1` (free tier), with uniform bucket-level access, public access prevention, Google-managed encryption, and versioning that keeps the last 10 noncurrent versions.
- Two GCP service accounts with `storage.objectUser` on the bucket: `tf-plan`, impersonable only from this repo's `pull_request` runs, and `tf-apply`, impersonable only from the `production` environment.
  Fork PRs get no OIDC token and so no plan; anyone with write access can read state through a modified workflow, which is accepted while write access is maintainers only.
- Three Sevalla keys, each expiring after 12 months: `ci-plan` (read on app and database), `ci-apply` (read and update on app and database, no create and no delete), `ci-deploy` (read and update on the app).
  Creating or destroying resources is therefore a maintainer-local apply with a short-lived broad key, and no CI key can ever drop the database.
  Rotation is bumping `expires_at` in `infra/access/` and copying the new token into GitHub secrets.
  If the API turns out not to enforce `id_resource`, the fallback is the same three keys with company-wide minimal permissions.
- `ci-plan` is a repository secret; `ci-apply` and `ci-deploy` are secrets of the `production` environment, which only allows `main`.
- The database password is a Terraform `random_password` (40 alphanumeric characters) that no human sees; `DATABASE_URL` is built from the internal hostname and set as a secret Sevalla env var.
  Rotation is `terraform apply -replace=random_password.db`.
- The database cannot move location, so changing region means a new database and a data migration.
- The database has `prevent_destroy`, and its size is changed with care: resizing a DB1 database on OCI deletes its backups.
- Terraform does not manage deployments (CI pushes the image and triggers them), the domain (none yet), or GitHub repository settings.
- The Terraform CLI version is pinned in `infra/.terraform-version` and mirrored in `required_version`; the provider is `~> 1.2` with a committed `.terraform.lock.hcl` hashed for linux_amd64, darwin_arm64 and darwin_amd64; Renovate bumps them with no auto-merge.
- Amended 2026-12-09: production also uses AWS, for sending login codes through SES, with CI reaching it through GitHub OIDC roles that read and update but never create or delete, and state still on GCS; see [ADR 0016](0016-login-codes-sent-through-ses-from-a-dedicated-aws-account.md).
- Amended 2026-12-13: production also holds a Sevalla object storage bucket for the pictures **Members** upload ([ADR 0024](0024-images-are-served-by-the-api-from-a-private-bucket-and-only-a-cleaned-copy-is-kept.md)), and a bucket joins the database among the resources no CI key can create or delete.
  `infra/production/` declares it private, in `enam` beside the application, with `prevent_destroy`, and a maintainer-local apply with a short-lived broad key creates it; `infra/access/` is applied after it, so the CI keys can read it.
  `ci-plan` and `ci-apply` each get `OBJECT_STORAGE:READ` scoped with `id_resource` to that bucket alone, which a plan needs to refresh it, and `ci-deploy` gets nothing on it.
  Neither gets `OBJECT_STORAGE:UPDATE`, which would also delete objects, roll the bucket's S3 keys and make it public, so an in-place change to the bucket is a maintainer-local apply too.
  Sevalla returns the bucket's S3 keys only when it creates the bucket, so Terraform must create it rather than import it; they live in state beside the database password, and Terraform sets them on the application as `IMAGE_STORE_ACCESS_KEY_ID` and the secret `IMAGE_STORE_SECRET_ACCESS_KEY`.
  The provider has no way to roll them.
