# Maintainer notes

What maintainers need that contributors do not, kept out of [`CONTRIBUTING.md`](../CONTRIBUTING.md) on purpose.
The production setup, the deploy flow, rollbacks and the weekly checks are in the [README](../README.md#production-setup); the maintainer's agent setup is in [`docs/agents/`](agents/README.md).

## The domain

The site is served on `soluciones.redplanettribe.org`, a subdomain of the org's `redplanettribe.org`, whose apex keeps serving the org's own site (domain decision [#26](https://github.com/redplanettribe/problem_repo/issues/26)).
There is no `www` host, no apex involvement and no redirect rule.

### Ownership and recovery

- `redplanettribe.org` is registered in the org's existing Namecheap account; the zone's DNS is Namecheap's too, not Cloudflare's, since it mostly serves the org site and email outside this repository.
- Keep on: auto-renew, a backup payment method, and two-factor authentication on the account.
- Access is shared with @martinruizn, so a second org member can renew the domain and edit its DNS when the maintainer is unavailable.
  Keep that true whenever the account's owner, payment method or 2FA device changes, and share access with every new maintainer who should be able to recover it.
- If the domain lapses or its records are lost, renew it from the account (or the shared access), then restore the records below; nothing in the image or the Terraform needs to change, since the host lives in `infra/production/` and the `SITE_URL` env var.

### The records

Three records on the `redplanettribe.org` zone point the subdomain at Sevalla: the `_cf-custom-hostname.soluciones` TXT, the `_acme-challenge.soluciones` TXT and the `soluciones` A record.
Six more let Amazon SES send Login codes from `login.soluciones.redplanettribe.org` ([ADR 0016](adr/0016-login-codes-sent-through-ses-from-a-dedicated-aws-account.md)): three `<token>._domainkey.login.soluciones` CNAMEs for DKIM, the `bounce.login.soluciones` MX and SPF TXT of the custom MAIL FROM, and the `_dmarc.login.soluciones` TXT.
They are added by hand, never through Terraform: the Namecheap provider needs API eligibility and an IP allowlist that GitHub-hosted runners cannot meet.

- Take the type, host and value of each from `terraform output dns_records` in `infra/production/`; `just bootstrap-wizard` prints them at its `dns-records` step.
- The MX record's value in the output starts with its priority, `10`, which Namecheap's form takes in a field of its own.
- Never use Namecheap's `OVERWRITE` mode on this zone: it would wipe the org's other records.
- Never add a `CAA` record that excludes `pki.goog`: Sevalla's certificates come from it, and renewal would fail.
- The weekly drift job compares the live records with that output, so a deleted `_acme-challenge` record shows up before a certificate renewal fails; the [README](../README.md#weekly-checks) says how to restore one.

### Non-canonical hosts

Once the custom domain is `ACTIVE` in Sevalla, it is made primary and the `*.sevalla.app` domain is disabled, in the dashboard or the API, as a one-time step (the wizard's `domain-primary` step); Terraform cannot express either.
Redo it if the application or its domain is ever recreated.

### Moving to another domain

Only if the product gets its own brand name: add the new host as a second Sevalla domain, point `SITE_URL` at it in `infra/production/`, and redirect the old host with a 301.

## A Member who asks by email to leave the site

A **Member** who can log in leaves the site themselves, from their profile page.
One who cannot, because they lost their mailbox, writes to the Operator, who runs this in the production container, whose environment already has what the command needs:

```sh
backend member leave --username <name>
```

It runs the same erasure as the "Sí, dejar el sitio" button ([ADR 0017](adr/0017-leaving-the-site-erases-a-member-at-once-and-retires-their-username.md)), all of it or nothing, and logs the id the Member had.
The name is matched as the site matches one, so its capitals and accents do not matter.
When no Member has that Username it changes nothing and exits with a failure.

Record the request in the Operator's log with the date received, the right asked for, the date answered, the outcome and that id; never the email address or the Username.

## Adding a maintainer

The path is in [CONTRIBUTING](../CONTRIBUTING.md#the-path-to-maintainer).
Once agreed:

- Add the person to the `@redplanettribe/maintainers` team, which CODEOWNERS names for every path, so no CODEOWNERS change is needed.
- Merge the pull request that adds them to CONTRIBUTING's Maintainers list.
- Share the Namecheap access above if they should be able to recover the domain.

With a second maintainer, the review rules CONTRIBUTING describes take effect: split the `main` ruleset into the checks ruleset and a review ruleset requiring one code-owner approval with stale approvals dismissed, and give the Renovate App a bypass on the review ruleset so its automerges still land.
