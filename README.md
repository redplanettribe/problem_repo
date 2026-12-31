# Problem Repository

Un catálogo comunitario donde las personas de Quito publican los problemas que tienen y encuentran o piden proyectos de código abierto que los resuelvan, y donde conversan sobre unos y otros en comentarios.
Este repositorio contiene la plataforma: una API en Rust sobre Postgres y un sitio en Next.js en español.
Para contribuir, lee [CONTRIBUTING.md](CONTRIBUTING.md) (en inglés) o únete al [grupo de WhatsApp](https://chat.whatsapp.com/JgDXY8S0rKg0S3X5zkBv69).
El plan de lo que se construye y en qué orden está en [ROADMAP.md](ROADMAP.md) (en inglés).

A community catalogue where people in Quito post the **Problems** they have and find or request open-source **Solutions** to them, and talk about both in **Comments**.
This repository holds the platform: a Rust API over Postgres and a server-rendered Next.js site in Spanish.
`GLOSSARY.md` defines the domain language and `docs/adr/` records the decisions behind the code.
[`ROADMAP.md`](ROADMAP.md) says what the site does today, what is being built and what comes after.

## Contributing

Contributions from people and their AI agents are welcome: [CONTRIBUTING.md](CONTRIBUTING.md) explains roles, how to claim work, how to run and check the project, and how pull requests are reviewed, merged and deployed.
An agent reads [`AGENTS.md`](AGENTS.md), which `CLAUDE.md` links to.

- Propose a **Problem** or a **Solution**, or ask a question, in [GitHub Discussions](https://github.com/redplanettribe/problem_repo/discussions), not in issues.
- Report a bug or propose an improvement to the platform with the [issue forms](https://github.com/redplanettribe/problem_repo/issues/new/choose).
- Chat in real time in the [WhatsApp group](https://chat.whatsapp.com/JgDXY8S0rKg0S3X5zkBv69).
- Report a security vulnerability through [private vulnerability reporting](https://github.com/redplanettribe/problem_repo/security/advisories/new).

## Quickstart

Docker (with Compose) and [`just`](https://just.systems) are the only prerequisites; every toolchain runs in a container.
Linux, macOS and Windows via WSL2 are supported.

```sh
git clone https://github.com/redplanettribe/problem_repo.git
cd problem_repo
just dev
```

`just dev` copies `.env.example` to `.env`, builds and starts the stack, waits until it is ready, loads sample **Problems** and **Solutions**, some with a thread of **Comments**, and prints the URL to open.
The first run compiles the backend from scratch and takes several minutes.
Edit the ports in `.env` if they clash with something else on your machine.

| Command | What it does |
|---|---|
| `just wait-ready` | Block until every service answers its readiness check |
| `just check` | Run every check CI runs: formatting, lints, type checks, tests, the production build, dependency licenses, bans and sources, new migrations, the GitHub workflows, the Terraform roots and the docs |
| `just check-advisories` | Check `Cargo.lock` against the RustSec advisories; CI runs it when `Cargo.lock` changes and daily |
| `just check-infra` | Check every Terraform root under `infra/`: `fmt`, `validate` and `terraform test` against mocked providers, no credentials needed |
| `just check-docs` | Check that every relative link and anchor in the Markdown files resolves, and that every `just` command the README, CONTRIBUTING and `AGENTS.md` quote is a recipe; offline |
| `just lock-infra` | Rewrite each root's `.terraform.lock.hcl` for linux_amd64, darwin_arm64 and linux_arm64 after bumping a provider pin |
| `just logs` | Follow the logs of every service; `just logs backend` follows one |
| `just gen` | Write the generated files (the `.sqlx/` offline query data, `backend/openapi.json` and the TS API types) to the checkout |
| `just seed` | Load the sample **Problems** (one **Hidden**, one edited, three with **Images**, filed under **Categories** and carrying **Tags**), **Solutions** (one **Hidden**, one edited, one posted by nobody, one with **Images**, one with no **Category**, the rest filed under **Categories** of their own and some carrying **Tags**, one posted together with its **Problem**, more than a page of them), **Members** (`vecina` among them, with an **Avatar**), **Votes** on both kinds and threads of **Comments** in every state (one longer than a page, one with 100 **Replies** under a **Comment**, some with **Votes**) again; running it twice changes nothing |
| `just db-reset` | Erase the local database server, data volume included, and the pictures in the image store, and rebuild it in production's `C` locale from the migrations and the seed |
| `just prod-local` | Build the production image and run it on `PROD_WEB_PORT` (8080) against an empty database and an empty image store, migrating first as a deploy does; `--seed` loads the sample **Problems**, **Solutions**, **Members**, **Votes** and **Comments**, without the pictures |
| `just smoke <url>` | Check a running site: readiness, the home page's title and meta tags, and the version `/api/health/live` reports |
| `just e2e` | Press the forms of the site `just prod-local --seed` started, as a browser does, logged in as a fresh **Member**, and check where each `303` lands; run it twice on one stack and both pass |
| `just down` | Stop the stack, keeping its volumes, and the `prod-local` one |

`just` on its own lists every recipe.

## Production setup

This section, Deploys and Weekly checks are the maintainers' runbook; [`docs/maintainers.md`](docs/maintainers.md) holds the rest of their notes, such as the domain's ownership and recovery.

The one-time setup before the first deploy is `just bootstrap-wizard` (`infra/bootstrap-wizard.sh`).
It walks a maintainer through every step in order: the GCP project, `infra/bootstrap/` and its state migration into the bucket, a short-lived broad Sevalla key, `infra/production/` and `infra/access/`, the Namecheap records and the domain, the GitHub `production` environment with its variables and secrets, and deleting the broad key.
It runs what it can and prints a checklist where only a human can act, then waits for Enter.
It needs `terraform` at the version in `infra/.terraform-version`, `gcloud` and `gh` logged in as a maintainer, `curl` and `jq`.
`infra/bootstrap/` and `infra/production/` also reach the dedicated AWS account login mail is sent from ([ADR 0016](docs/adr/0016-login-codes-sent-through-ses-from-a-dedicated-aws-account.md)), so start it with that account's admin SSO session in the environment, for example `AWS_PROFILE` after `aws sso login`.

- `--dry-run` prints every command and checklist step and runs nothing.
- `--from <step>` resumes at a step after a stop; `--help` lists the steps.
  Values pass between steps through the Terraform outputs, so a resumed run asks only for the GCP project ID (or takes `--project <id>`) and, at `bootstrap-apply`, the AWS account ID (or takes `--aws-account <id>`).
- On a first setup, `production-apply` applies the application alone, imports the web process Sevalla created with it as `sevalla_application_process.web`, then applies the rest; once the process is in the state it runs the full apply only.
- No secret is written to disk: the broad key is read hidden into the process's environment, and each CI key's token goes from `terraform output` straight into `gh secret set`.

The images bucket, where the API keeps the pictures **Members** upload ([ADR 0024](docs/adr/0024-images-are-served-by-the-api-from-a-private-bucket-and-only-a-cleaned-copy-is-kept.md)), is created, and changed, only by a maintainer-local apply: no CI key may create, update or delete it ([ADR 0004](docs/adr/0004-terraform-state-on-gcs-with-scoped-sevalla-keys.md)).
On a production set up before it existed, every deploy's apply is refused from the merge that adds it until step 2 has run, so run these right after that merge, then re-run the failed deploy:

1. With a short-lived broad Sevalla key in `SEVALLA_API_KEY` and the AWS account's admin SSO session, run `terraform apply` in `infra/production/`.
   It creates the bucket and sets `IMAGE_STORE` (`bucket`), `IMAGE_STORE_ENDPOINT`, `IMAGE_STORE_BUCKET`, `IMAGE_STORE_ACCESS_KEY_ID` and the secret `IMAGE_STORE_SECRET_ACCESS_KEY` on the application from it.
2. Run `terraform apply` in `infra/access/`, which gives `ci-plan` and `ci-apply` `OBJECT_STORAGE:READ` on the bucket alone.
   Until it has run, every CI plan of `infra/production/` fails refreshing the bucket.
   If its plan replaces a key, copy the new token into the key's GitHub secret, as for a rotation.
3. Delete the broad key, and check that the next CI plan of `infra/production/` shows no changes.

The bucket's S3 keys live in state, and the provider has no way to roll them.

## Deploys

Every merge to `main` deploys the merged tree to `https://soluciones.redplanettribe.org` through `.github/workflows/deploy.yml` ([ADR 0008](docs/adr/0008-every-merge-to-main-deploys-the-tested-tree.md)).
On a merge, four of its jobs run in order, each only when the one before it passed:

1. **build-push** builds the production image, pushes it to `ghcr.io/redplanettribe/problem_repo` tagged `sha-<commit>` and `main`, and attaches a signed build provenance attestation and an SBOM.
2. **apply** runs `terraform apply` on `infra/production/` in the `production` environment, as the `tf-apply` service account and AWS role and with the `ci-apply` Sevalla key, so new env vars exist before the code that reads them ([ADR 0004](docs/adr/0004-terraform-state-on-gcs-with-scoped-sevalla-keys.md)).
   The plan it applied is in the job summary.
3. **deploy** first checks the image can be pulled anonymously, as Sevalla pulls it, then asks Sevalla to deploy it by digest with the `ci-deploy` key and waits for it to finish, for up to 40 minutes.
   Sevalla first runs the `migrate` job from the new image; if it fails, the deploy stops and the previous version keeps serving ([ADR 0007](docs/adr/0007-migrations-run-as-a-pre-deploy-job-with-expand-contract.md)).
4. **smoke** runs `just smoke` against the public URL and the merged commit: readiness, retried for about a minute, the home page's title and meta tags, and the version `/api/health/live` reports.

A running deploy is never cancelled; of the merges waiting behind it, only the newest deploys, and it carries every change before it.
Nothing retries or reverts on its own: a failed job turns `main` red until someone acts.

The workflow reads the repository variables `GCP_WORKLOAD_IDENTITY_PROVIDER`, `GCP_TF_APPLY_SERVICE_ACCOUNT`, `TF_STATE_BUCKET` and `AWS_TF_APPLY_ROLE` (from `infra/bootstrap/`'s outputs) and the `production` environment secrets `SEVALLA_CI_APPLY_KEY` and `SEVALLA_CI_DEPLOY_KEY` (from `infra/access/`'s outputs); `apply` names any that is missing.

### When a deploy fails

Open the failed run under **Actions** > **deploy** and start from the first red job.

| Failed job | What is live | What to do |
|---|---|---|
| build-push | The previous version; nothing changed. | Read the build log. A broken build is fixed in a pull request; a registry or network error is a **Re-run failed jobs**. |
| apply | The previous version, with any infra change the apply made before it stopped. | Read the plan and the error in the log. A refused permission means the change needs a maintainer-local apply (the CI keys and the AWS role cannot create or destroy resources, the CI keys cannot change the images bucket, and the role cannot touch the SES sending user, its policy or its key). If the state lock is left held by a cancelled run, a maintainer releases it with `terraform force-unlock <lock id>` in `infra/production/`. Then fix forward in a pull request, or re-run the failed jobs. |
| deploy | The previous version, unless Sevalla finished after the 40 minute timeout. | If **Check Sevalla can pull the image** failed, the GHCR package is private: make it public under the package's settings (when Public is disabled there, an organization owner first allows public packages under the organization's **Settings** > **Packages**), then **Re-run failed jobs**. Otherwise open the deployment in the Sevalla dashboard: the `migrate` job's logs show a failed migration, the web process's logs a failed start. Fix forward with a new migration or code change ([ADR 0007](docs/adr/0007-migrations-run-as-a-pre-deploy-job-with-expand-contract.md): applied migrations are never edited). A Sevalla outage is a **Re-run failed jobs**, which deploys the same digest again. |
| smoke | The new version, failing a check. | The log names the failing check. Read the Sevalla runtime logs, then fix forward in a pull request, or [roll back](#rolling-back) to the last good commit while the fix is reviewed. |

Once build-push has passed, re-running a run's failed jobs never rebuilds: the deploy ships the digest that run pushed.
Re-run only the newest run: re-running an older one after a newer merge went live would apply that older tree and deploy its image over the newer one.

### Rolling back

Under **Actions** > **deploy** > **Run workflow**, keep the branch `main` and enter the full 40-character SHA of an earlier commit on `main` whose deploy built its image.
The run skips build-push and apply: its **rollback** job resolves the `sha-<commit>` image to its digest and reads the application ID and site URL from the `infra/production/` state, then **deploy** ships that digest and **smoke** expects `/api/health/live` to report that commit.
A SHA that is not a full commit SHA, or has no image, fails the rollback job with a message naming it, before anything is deployed.

A rollback is safe only because every migration and env var change follows expand/contract ([ADR 0007](docs/adr/0007-migrations-run-as-a-pre-deploy-job-with-expand-contract.md)): the older image runs against the newer schema and env vars, and nothing reverts them.
Roll back no further than the last contract step: an image from before it may expect a column or env var that is gone.
The older image's `migrate` job still runs first.
`serve` tolerates migrations newer than its image, but `migrate` uses sqlx's default, which refuses a database holding a migration the image does not know: a rollback past a merged migration fails at that job and the current version keeps serving.
Until `migrate` tolerates them too, roll back only to a commit with the same migrations.
A rollback holds only until the next merge to `main`, which deploys `main` again, so fix forward in a pull request.
It waits behind a running deploy like any other run, and of the runs waiting, the newest wins: a rollback dispatched while a merge's run is pending replaces that run, so the merge ships with the next one, and a merge after a pending rollback replaces the rollback.

## Weekly checks

`.github/workflows/scheduled.yml` runs on Mondays at 07:17 Ecuador time; a failed run reaches the maintainer through GitHub's failed-workflow email.

- **drift** plans `infra/production/` as the `tf-plan` service account and AWS role with the `ci-plan` key (the repository secret `SEVALLA_CI_PLAN_KEY`) and fails on any change; the plan is in the job summary.
  Then it queries each record of the `dns_records` output with `dig` and fails when the live values differ from the output's, as when the `_acme-challenge` TXT record is deleted and Sevalla's next certificate renewal would fail.
  Last it reads `ses_sender_key_created_at` from the state and fails once the SES sending key is older than 365 days.
- **key-expiry** fails when a key's `expires_at` in `infra/access/main.tf` is 30 days away or less.
  `just check-key-expiry` runs the same check locally.

| Failed check | What to do |
|---|---|
| Terraform drift | Read the plan. A change made in the Sevalla dashboard is undone by the next merge's apply, or by a maintainer-local apply, the only one that can undo it on the images bucket; a change worth keeping goes into `infra/production/` in a pull request. |
| DNS records | Restore the record the log names on Namecheap, with the type, host and value from `terraform output dns_records` in `infra/production/`. |
| SES sending key | Rotate it with a maintainer-local apply in `infra/production/`, with the AWS account's admin SSO session and a short-lived broad Sevalla key: `terraform apply -replace=aws_iam_access_key.ses_sender`. The apply puts the new key in the app's env vars; redeploy from the Sevalla dashboard so the running version picks it up. |
| Key expiry | Rotate the key the log names as `infra/access/main.tf`'s header says: bump its `expires_at` 12 months out, apply `infra/access/` locally and copy the new token into its GitHub secret. |

**Run workflow** on the workflow runs only key-expiry: the `tf-plan` service account trusts scheduled runs, not dispatched ones.
To check drift again, re-run the latest scheduled run's drift job, but only when nothing has merged to `main` since: a re-run checks out that run's commit, so after a merge it would compare an older `infra/production/` with the newer state.
The DNS check fails while `dns_records` is empty, so drift is red until the domain is created and Sevalla lists its records; the bootstrap does that before the first deploy.

## License

[AGPL-3.0-only](LICENSE).
Contributions are accepted under the Developer Certificate of Origin; see [ADR 0002](docs/adr/0002-agpl-and-dco.md).
