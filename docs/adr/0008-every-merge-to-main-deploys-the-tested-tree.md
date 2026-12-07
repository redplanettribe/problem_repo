# Every merge to main deploys the tested tree, gated by one aggregate check

Pull requests must be up to date with `main` before they merge, so the squashed tree on `main` is exactly the tree CI tested, and CI does not run again on `main`.
Every push to `main` then runs the full pipeline, even for docs-only changes: build and push the image, `terraform apply`, deploy that image by digest with the official `sevalla/sevalla-deploy` action, and smoke-check the public URL.
Deploying every merge keeps "the latest `main` is what is live" always true.
Path-filtered deploys break that rule, because GitHub concurrency cancels pending runs: if a docs-only run supersedes a pending app-change run and then skips its own deploy, the app change never ships.
On pull requests, path filtering happens inside one workflow, and a single `ci-ok` job aggregates the results, so skipped jobs never leave a required check pending.

## Considered Options

- **Re-run CI on `main` before deploying**: protects against stale-base merges without strict up-to-date checks, but doubles CI time and delays every deploy.
- **GitHub merge queue**: the scalable form of strict checks, but overkill for one maintainer. Revisit when PR volume grows.
- **Deploy only when app paths change**: cheaper for docs merges, but loses changes to the concurrency trap above.
- **Workflow-level `paths:` filters with per-job required checks**: a skipped workflow leaves its required check pending forever, and every renamed job means a ruleset edit.
- **Deploy through Terraform's `sevalla_application_deployment`**: one step instead of two, but it couples deploys to the broader `ci-apply` key, and ADR 0004 keeps deployments out of Terraform.

## Consequences

- Required checks are `ci-ok`, `pr-title` and DCO. `ci-ok` `needs:` every job in `ci.yml`, runs `if: always()`, and fails on any failed or cancelled job. Skipped jobs pass.
- Renovate PRs must be rebased before they automerge, which Renovate does on its own.
- `deploy.yml` uses `concurrency: production` with `cancel-in-progress: false`: a running deploy is never interrupted, and the newest pending run wins.
- `terraform apply` runs before the deploy on every merge, so new env vars exist before the code that reads them, and any drift is corrected. Expand/contract (ADR 0007) applies to env vars too.
- The GHCR package is public, so Sevalla needs no registry credential. Images are tagged `sha-<full sha>` and `main` and are deployed by digest. Terraform saves the moving `:main` tag as the app's image, so a manual dashboard redeploy ships the latest `main`, not a stale image.
- Rollback is a manual `workflow_dispatch` with a `sha` input that skips build and apply and redeploys that image's digest. It is only safe because of expand/contract.
- A deploy that ends `failed`, including a failed migration job, turns `main` red. Nothing retries or reverts automatically.
- Amends ADR 0004: the `tf-plan` service account may also be impersonated from `schedule` runs on `main`, for weekly drift detection.
