# Login codes are sent through SES from a dedicated AWS account, applied like Sevalla

The Rust API emails each login code through Amazon SES (ADR 0012) from an AWS account that holds nothing else, a member of an AWS Organization the maintainers control, in `us-east-1`.
SES sending reputation, sandbox status, quotas and the suppression list belong to an account and region, and the send-code endpoint is open to anyone, so its abuse must not be able to pause or tarnish another project's mail.
Terraform manages the SES identity and the sending credential the same way [ADR 0004](0004-terraform-state-on-gcs-with-scoped-sevalla-keys.md) manages Sevalla: CI reaches AWS through GitHub's OIDC tokens with no stored credential, can read and update but never create or delete, and state stays on GCS.
This amends ADR 0004, which knew only GCP and Sevalla.

## Considered Options

- **Share the AWS account that already sends other projects' mail**: already out of the SES sandbox, but abuse of an open endpoint would spend that account's reputation, and keeping Terraform off its other identities would rest on IAM alone.
- **A standalone AWS account**: the same isolation as a member account, with its own billing and root user to look after.
- **Sending from the apex `redplanettribe.org`**: its DMARC record and any other mail it sends would become ours to manage.
- **Terraform creating the member account**: needs management-account credentials in this repo, and destroying an `aws_organizations_account` closes the account.
- **An SNS event destination for bounces and complaints**: a webhook into the Rust API that nothing in v1 needs; configuration-set suppression keeps the rates down without it.

## Consequences

- The member account is created by hand, once: the account, a maintainer's IAM Identity Center admin permission set on it, a budget alarm, and the SES production access request in `us-east-1`, which can take days.
  Amended 2026-12-09: the production access request is filed by hand after the maintainer-local apply, once SES shows the domain identity verified, because the SES console refuses the request until a verified identity exists; the account itself is still created first.
- `us-east-1` sits in the same metro as Sevalla's `us-ashburn-1`.
- Mail comes from `codigo@login.soluciones.redplanettribe.org`, a domain identity with Easy DKIM and the custom MAIL FROM `bounce.login.soluciones.redplanettribe.org`, so both SPF and DKIM align.
  Its DMARC record is `_dmarc.login.soluciones.redplanettribe.org` with `v=DMARC1; p=reject; adkim=s; aspf=s` and no reports; the apex's DMARC is untouched.
  These records go on Namecheap by hand through `infra/production/`'s `dns_records` output, so the weekly drift check covers them.
- One configuration set, the identity's default, suppresses addresses that bounce or complain and records reputation metrics; it has no event destination.
  A code sent to a suppressed address is silently not delivered, which the response to "send me a code" already hides.
- `infra/bootstrap/` gains the `aws` provider: the GitHub OIDC identity provider and two IAM roles, `tf-plan`, assumable only from this repo's `pull_request` runs, and `tf-apply`, assumable only from the `production` environment, with the same immutable subjects as the GCP pool and `pull_request_target` refused.
  Their ARNs are GitHub variables beside `GCP_TF_*`, not secrets.
  Amended 2026-12-09: IAM has no condition key for the token's `event_name`, so `tf-plan` refuses `pull_request_target` by also requiring the token's `ref` to be a pull request's merge ref.
  `tf-plan` also trusts `scheduled.yml` as it is on `main`, pinned by `job_workflow_ref`, because the weekly drift check plans `infra/production/` ([ADR 0008](0008-every-merge-to-main-deploys-the-tested-tree.md)); unlike the GCP pool, that cannot tell a scheduled run of that file from a dispatched one.
- `infra/production/` gains the `aws` provider: the identity, MAIL FROM, configuration set, the sending IAM user and its access key, and the env vars that carry them, so the key reaches Sevalla without anyone copying it.
- `tf-plan` reads; `tf-apply` may only `ses:Put*`, `ses:Update*` and `ses:Tag*` on our identity and configuration set and update the policies under our IAM user path.
  Creating, destroying or replacing anything, including rotating the key, is a maintainer-local apply with their SSO admin session.
  Amended 2026-12-09: `tf-apply` gets no IAM write at all. Whoever can rewrite the sending user's policy can widen the one static credential, whose secret `tf-apply` reads from state, so a change to that policy is a maintainer-local apply too.
- Terraform never manages any `aws_sesv2_account_*` setting, the production access request, the account-level suppression list, dedicated IPs, receipt rules, any other identity, Organizations, the budget, IAM Identity Center or the account alias.
- The app sends as the IAM user `/problem-repo/ses-sender`, whose one access key may only `ses:SendEmail` on our identity and configuration set, conditioned on `ses:FromAddress` being `codigo@login.soluciones.redplanettribe.org`.
  Sevalla has no workload identity, so this static key is the one long-lived AWS credential; its secret sits in state beside the database password.
  It is rotated yearly with `terraform apply -replace=aws_iam_access_key.ses_sender`, and the weekly scheduled check fails once it is older than 365 days.
  Amended 2026-12-11: the condition also allows `avisos@login.soluciones.redplanettribe.org`, the address **Reports** and warnings reach the **Operator** from (spec #202), as a second value of the same `StringEquals` list, which IAM matches as either; nothing else in the policy changes.
- The app reads `AWS_REGION`, `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY` (secret), `LOGIN_EMAIL_FROM` and `SES_CONFIGURATION_SET`; the SDK's standard names let its default credential chain find the key.
  Amended 2026-12-10: the app does not use the AWS SDK. It makes one request, SES API v2's `SendEmail`, and signs it itself with Signature Version 4, over the HTTP client and TLS stack already under axum; the SDK would add some hundred crates for that one call.
  It reads the same five variables, under the same names, itself, so nothing changes in Terraform; there is no credential chain, so nothing but those variables can supply the key.
  Terraform sets them before any code reads them ([ADR 0007](0007-migrations-run-as-a-pre-deploy-job-with-expand-contract.md)).
  Amended 2026-12-13: the same handwritten signer also signs the S3 requests to the bucket that holds pictures (spec #281, [ADR 0024](0024-images-are-served-by-the-api-from-a-private-bucket-and-only-a-cleaned-copy-is-kept.md)), with a query string and `x-amz-content-sha256`, so it lives outside the Members feature, in `crates/api/src/sigv4.rs`; still no AWS SDK.
  Amended 2026-12-11: Terraform also sets `OPERATOR_EMAIL_FROM` (`avisos@`) and `OPERATOR_EMAIL_TO`, both plain, for the **Operator's** email, and the secret `BLOCK_LIST_KEY` of [ADR 0020](0020-a-block-follows-the-login-and-outlives-leaving-the-site.md), before any code reads them.
