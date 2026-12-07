# Migrations run as a pre-deploy job, forward-only, with expand/contract

Production migrations run in a Sevalla `beforeDeployment` job process that executes `exec /app/problem-repo migrate` from the same image tag being deployed, so a failed migration aborts the deploy and the previous version keeps serving.
Because Sevalla deploys are zero-downtime and rollback means redeploying an earlier image, old code always runs against the new schema for a while, so every migration must be compatible with the code currently in production (expand/contract).
A migration is immutable once it has applied in production; one that failed there and rolled back may be fixed in place.
Production gets no seed data: the walking skeleton shows an empty state until real **Problems** arrive with the posting feature.

## Considered Options

- **Migrate on `serve` startup**: no extra process, but a failed migration crashes the new container after the old one may already be draining, and every instance races to migrate.
- **A separate migration image running sqlx-cli**: a second artifact to build, pin and keep in sync with the binary's embedded migrations.
- **No compatibility rule**: simpler migrations, but a few seconds of errors on every deploy and rollbacks that may not work.
- **Strict immutability from merge**: a migration that failed in production would need a removal plus a replacement, which breaks every local database that already applied it, with no safety gain since it never applied in production.
- **A data migration seeding curated Problems**: the page would show content, but rows meant to demonstrate the pipeline would become permanent, SEO-indexed production data.

## Consequences

- The job runs on the smallest size with the default 10 minute timeout and the same secret `DATABASE_URL` as the web process; Sevalla allows one database user per server, so there is no separate migration role.
- A failed job fails CI's deploy step (`wait-for-finish`), so `main` goes red; there is no automatic retry or revert.
- sqlx wraps each migration in a transaction, so a failed one usually leaves no trace. `-- no-transaction` migrations hold a single statement per file and document their manual recovery.
- Fixing a failed migration in place gives local databases a checksum mismatch; `just db-reset` clears it.
- Destructive changes (drops, renames, type changes, `NOT NULL` without a default) are split across two deploys: expand, ship code that no longer needs the old shape, then contract.
- Enforcement: squawk lints new migrations in `just check` and CI, and the contract step uses `-- squawk-ignore <rule>` with a one-line justification. A PR template checkbox and a CODEOWNERS entry for `backend/migrations/` cover what a linter cannot see. A CI check fails when a PR modifies or deletes an existing migration, and only a maintainer-applied `migration-fix` label overrides it.
- `serve` exits non-zero at startup if any migration embedded in the binary is not applied, while tolerating newer unknown ones so rollbacks still start. The container never becomes ready and the old version keeps serving.
- `just prod-local` mirrors the flow: `migrate` runs in a throwaway `docker compose run --rm` container of the runtime image with the same command as the Terraform job, and the web container does not start if it fails. It seeds nothing by default; `just prod-local --seed` opts in to `backend/seeds/dev.sql`.
- The command string lives in both Terraform and the justfile, each with a comment pointing at the other, since there is no clean single source across HCL and `just`.
