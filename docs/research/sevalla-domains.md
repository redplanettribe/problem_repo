# Research: custom domains and DNS for a Sevalla app

Question: [#25](https://github.com/redplanettribe/problem_repo/issues/25).
Researched on 2026-12-07 against primary sources (docs.sevalla.com, the Sevalla API spec, the `sevalla/terraform-provider-sevalla`, `namecheap/terraform-provider-namecheap` and `cloudflare/terraform-provider-cloudflare` repositories, the Terraform Registry API, developers.cloudflare.com, Namecheap's knowledgebase and public price pages, nic.ec, docs.github.com).
Prices and limits change, so re-check them before buying.

Items marked **Unverified** could not be confirmed from a primary source and should be tested in a spike or asked to the vendor.

Already settled and not repeated here: H1 web processes cannot have custom domains and S1 can, the app runs in `us-ashburn-1`, and `redplanettribe.org` is on Namecheap DNS with Namecheap Private Email.

## 1. How a custom domain attaches to a Sevalla app

### Flow and statuses

Sevalla serves every domain through Cloudflare for SaaS custom hostnames, and a domain goes through **Add**, **Verify** and **Point** steps ([custom domains](https://docs.sevalla.com/domains/overview.md)).
The statuses are `VERIFICATION`, `POINTING`, `ACTIVE` and `TIMED_OUT` ([custom domains](https://docs.sevalla.com/domains/overview.md)).
Sevalla re-checks a pending domain every 30 minutes for 7 days, and a domain still in Verification after 7 days becomes Timed out, which is final: delete and re-add it, which issues new verification values ([custom domains](https://docs.sevalla.com/domains/overview.md), [troubleshooting](https://docs.sevalla.com/domains/troubleshooting.md)).
Adding a custom domain to an application also needs a payment method or credits on the company ([custom domains](https://docs.sevalla.com/domains/overview.md)).
A domain can exist on only one Sevalla service across all of Sevalla (`Domain already exists`) ([limits](https://docs.sevalla.com/platform/limits.md)).

### DNS records on any DNS provider except Cloudflare (Namecheap included)

| Step | Type | Name | Value | Keep it? |
|---|---|---|---|---|
| Verify (ownership) | `TXT` | `_cf-custom-hostname.<host>` | Unique value shown | Can be removed once Active |
| Verify (SSL validation) | `TXT` (`CNAME` for wildcard) | `_acme-challenge.<host>` | Token shown, or a target ending in `dcv.cloudflare.com` for wildcard | Yes, needed for renewals |
| Point | `A` | `<host>` | IP address shown | Yes |

Source: [custom domains](https://docs.sevalla.com/domains/overview.md).

- The same `A` record is used for apex and subdomain hosts; Sevalla never asks for a `CNAME` on non-Cloudflare DNS, and a `CNAME` there leaves the domain stuck in Pointing ([custom domains](https://docs.sevalla.com/domains/overview.md), [troubleshooting](https://docs.sevalla.com/domains/troubleshooting.md)).
- The `A` IP belongs to Cloudflare, is shared by Sevalla customers, and no dedicated IPs are offered ([custom domains](https://docs.sevalla.com/domains/overview.md)).
- Before verifying, delete any existing `A`/`CNAME` on the host, and delete any `AAAA` record, because Sevalla uses `A` records only and IPv6 visitors would keep reaching the old host ([custom domains](https://docs.sevalla.com/domains/overview.md), [troubleshooting](https://docs.sevalla.com/domains/troubleshooting.md)).
- Namecheap appends the domain to record names itself, so enter the short name (for example `_cf-custom-hostname.app`), and Sevalla's sheet shows both forms for this reason ([custom domains](https://docs.sevalla.com/domains/overview.md)).

### DNS records when the zone is on Cloudflare

- Sevalla detects Cloudflare nameservers and asks for a `CNAME` pointing record (such as `to.sevalla.app`) during Verify instead of the ownership `TXT`, and the `_acme-challenge` record stays ([custom domains](https://docs.sevalla.com/domains/overview.md)).
- Cloudflare accepts that `CNAME` on the apex too, so apex and subdomain are handled the same way ([custom domains](https://docs.sevalla.com/domains/overview.md)).

### TLS

- Sevalla issues a certificate once the domain is verified and renews it automatically while the `_acme-challenge` record stays in place, at no cost ([custom domains](https://docs.sevalla.com/domains/overview.md)).
- The CA is Google Trust Services (Let's Encrypt for internationalized names), validation is DNS-based, and the minimum is TLS 1.2 ([custom domains](https://docs.sevalla.com/domains/overview.md)).
- If the domain has `CAA` records, they must allow `pki.goog`, and a `CAA` on the parent domain applies to subdomains ([troubleshooting](https://docs.sevalla.com/domains/troubleshooting.md)).
  `redplanettribe.org` publishes no `CAA` record today (`dig CAA`, 2026-12-07), so nothing blocks issuance.
- Custom certificates are possible only through the API or Terraform (`custom_ssl_cert`/`custom_ssl_key`), not the dashboard ([custom domains](https://docs.sevalla.com/domains/overview.md)).
- Applications redirect `http://` to `https://` with a `301` once the domain is Active ([custom domains](https://docs.sevalla.com/domains/overview.md)).

### Apex, `www` and redirects

- Every hostname is its own Sevalla domain with its own records, and Sevalla does not redirect one to another ([custom domains](https://docs.sevalla.com/domains/overview.md)).
- To serve both `example.org` and `www.example.org`, add both as two domains, or add the apex with **Wildcard**, which covers `www` and every other subdomain but needs a `CNAME` `_acme-challenge` and a second pointing record for `*.<host>` ([custom domains](https://docs.sevalla.com/domains/overview.md)).
- An `apex <-> www` redirect must be done in the application itself (Sevalla's static-site redirects do not apply to apps) ([custom domains](https://docs.sevalla.com/domains/overview.md)).
- The primary domain is only the address Sevalla displays and links to; it does not redirect the others, and the `*.sevalla.app` domain can be disabled once a custom domain is primary ([custom domains](https://docs.sevalla.com/domains/overview.md)).
- Alternatives outside the app are a Namecheap `URL301` record or a Cloudflare Single Redirect rule; both record types appear in the providers' schemas ([Namecheap `domain_records`](https://github.com/namecheap/terraform-provider-namecheap/blob/master/docs/resources/domain_records.md), [Cloudflare Single Redirects](https://developers.cloudflare.com/rules/url-forwarding/single-redirects/)).
  A subdomain-only setup (section 4) needs no `www` at all.

### Cloudflare proxy (orange cloud) in front

- Supported, with conditions: the record must be **DNS only** until the domain is Active, because a proxied record hides its target and verification cannot complete ([custom domains](https://docs.sevalla.com/domains/overview.md)).
- After that the proxy can be turned on, but the zone's SSL/TLS mode must be **Full** or **Full (strict)**; **Flexible** causes a redirect loop because Sevalla redirects HTTP to HTTPS ([custom domains](https://docs.sevalla.com/domains/overview.md), [troubleshooting](https://docs.sevalla.com/domains/troubleshooting.md)).
- Proxied traffic passes through two Cloudflare zones (yours and Sevalla's), and purging Sevalla's cache does not purge yours ([custom domains](https://docs.sevalla.com/domains/overview.md)).
- Sevalla's own advice is to leave the record on DNS only and rely on Sevalla's edge caching, DDoS protection and WAF, which are already Cloudflare ([custom domains](https://docs.sevalla.com/domains/overview.md), [DDoS protection](https://docs.sevalla.com/security/ddos-protection.md)).

### Limits

- Custom domains per service: **no limit** ([limits](https://docs.sevalla.com/platform/limits.md)).
- The only plan gate is H1; S1 or larger can have custom domains ([limits](https://docs.sevalla.com/platform/limits.md)).
- Domain names are up to 253 characters, no `.ru`, and adding or changing custom domains counts against the API "service creation" tier of 20 per hour ([limits](https://docs.sevalla.com/platform/limits.md)).
- No per-domain fee is listed; only bandwidth through the app's domains is billed, at $0.10/GB ([pricing](https://docs.sevalla.com/billing/pricing.md)).

## 2. Terraform `sevalla_application_domain`

Source for this section: [resource doc](https://github.com/sevalla/terraform-provider-sevalla/blob/main/docs/resources/application_domain.md) and [resource source](https://github.com/sevalla/terraform-provider-sevalla/blob/main/internal/services/application/resource_domain.go) in provider v1.2.1 (latest release, 2026-10-28).

| Attribute | Kind | Notes |
|---|---|---|
| `application_id` | Required | Owning application |
| `name` | Required | Hostname, for example `app.example.org` |
| `is_wildcard` | Optional, default `false` | Changing it replaces the domain |
| `custom_ssl_cert`, `custom_ssl_key` | Optional, sensitive | PEM, never returned by the API, so no drift detection; changing them replaces the domain |
| `id`, `type` (`CUSTOM`/`SYSTEM`), `is_enabled`, `is_primary`, `created_at`, `updated_at` | Computed | |
| `status` | Computed | `VERIFICATION`, `POINTING`, `ACTIVE`, `TIMED_OUT` |
| `dns_records` | Computed | JSON string of `[{type, name, value}]`, or null when none are needed; decode with `jsondecode()` |

- Import ID is `<application_id>:<domain_id>`.
- `dns_records` is refreshed from the API on every read, so it reflects the current step rather than a fixed list ([source](https://github.com/sevalla/terraform-provider-sevalla/blob/main/internal/services/application/resource_domain.go)).
  The OpenAPI spec only describes it as "DNS records that need to be configured for this domain" with a `CNAME` example ([API spec](https://api.sevalla.com/v3/openapi.json)).
- There is no `is_primary` argument, so making the custom domain primary or disabling the `sevalla.app` domain is not expressible in Terraform; it is an API, CLI or dashboard step ([custom domains](https://docs.sevalla.com/domains/overview.md)).
- The resource does not wait for `ACTIVE`; create returns as soon as the API accepts the domain ([source](https://github.com/sevalla/terraform-provider-sevalla/blob/main/internal/services/application/resource_domain.go)).
- **Unverified:** whether `dns_records` contains the two verification `TXT` records and the `A` record from the start, or only the records of the current step.
  The dashboard shows the Point records only after verification ([custom domains](https://docs.sevalla.com/domains/overview.md)), which suggests a second `terraform apply` is needed before the `A` record value is known.
- Wiring `dns_records` into DNS resources in the same configuration hits Terraform's rule that `for_each` keys must be known at plan time.
  Key the DNS resources on the known record names (`_cf-custom-hostname.<host>`, `_acme-challenge.<host>`, `<host>`) and look the values up from the decoded JSON, or output `dns_records` and create the records by hand.

## 3. DNS as code: providers and moving to Cloudflare

### Namecheap provider

- `namecheap/namecheap` is published under Namecheap's own GitHub org and documented in Namecheap's knowledgebase, but the Terraform Registry lists it as tier `community`, not `official` or `partner` ([registry API](https://registry.terraform.io/v1/providers/namecheap/namecheap), [repo](https://github.com/namecheap/terraform-provider-namecheap), [Namecheap KB](https://www.namecheap.com/support/knowledgebase/article.aspx/10502/2208/namecheap-terraform-provider/)).
- Maturity: repo since 2018, v2.10.3 released 2026-12-04, 173 stars, 13 open issues, Apache-2.0, about 0.5M registry downloads (GitHub and registry APIs, 2026-12-07).
- Resources: `namecheap_domain_records` (whole zone, `MERGE` or `OVERWRITE` mode) and `namecheap_domain_host_record` (one record, leaves the rest alone), plus contacts, email forwarding and personal nameservers ([resources](https://github.com/namecheap/terraform-provider-namecheap/tree/master/docs/resources)).
  `OVERWRITE` deletes every record not in the config, which would wipe the Private Email records unless they are declared ([domain_records](https://github.com/namecheap/terraform-provider-namecheap/blob/master/docs/resources/domain_records.md)).
  Leaving `email_type` unset keeps the current mail mode (`OX` is Private Email) ([records guide](https://github.com/namecheap/terraform-provider-namecheap/blob/master/docs/guides/namecheap_domain_records_guide.md)).
- **Blocker for CI:** Namecheap API access must be enabled per account, and the account must have at least 20 domains, a $50 balance, $50 spent in the last 2 years, or any SSL purchase ([Namecheap API FAQ](https://www.namecheap.com/support/knowledgebase/article.aspx/9739/63/api-faq/)).
- **Blocker for CI:** every API call must come from a whitelisted IPv4 address ([Namecheap API FAQ](https://www.namecheap.com/support/knowledgebase/article.aspx/9739/63/api-faq/), [provider CI guide](https://github.com/namecheap/terraform-provider-namecheap/blob/master/docs/guides/ci-environments.md)).
  GitHub-hosted runners have no fixed egress IP, and GitHub advises against allowlisting their ranges, recommending larger runners with static IPs or self-hosted runners instead ([GitHub-hosted runners](https://docs.github.com/en/actions/reference/runners/github-hosted-runners#ip-addresses)).
  ADR 0004 runs `terraform apply` from GitHub Actions, so the Namecheap provider does not fit without a paid static-IP runner or a proxy.

### Cloudflare provider

- `cloudflare/cloudflare` is a `partner`-tier provider maintained by Cloudflare: v5.30.0 released 2026-12-05, about 1,365 stars, Apache-2.0, over 400M registry downloads ([registry API](https://registry.terraform.io/v1/providers/cloudflare/cloudflare), [repo](https://github.com/cloudflare/terraform-provider-cloudflare)).
- DNS records use `cloudflare_dns_record` (v5 name) with `zone_id`, `name`, `type`, `content`, `ttl` (1 means automatic) and `proxied` ([resource doc](https://github.com/cloudflare/terraform-provider-cloudflare/blob/main/docs/resources/dns_record.md)).
- Authentication is an API token whose permissions can be limited to DNS on the zone, and nothing in these docs requires an IP allowlist, so it can run from GitHub-hosted runners as a repository secret ([full setup](https://developers.cloudflare.com/dns/zone-setups/full-setup/setup/), [resource doc](https://github.com/cloudflare/terraform-provider-cloudflare/blob/main/docs/resources/dns_record.md)).
- A primary (full) setup is the only one available on Free and Pro plans, and DNS on the Free plan costs nothing ([full setup](https://developers.cloudflare.com/dns/zone-setups/full-setup/setup/)).

### Moving `redplanettribe.org` DNS from Namecheap to Cloudflare

The registration can stay at Namecheap; only the nameservers change ([full setup](https://developers.cloudflare.com/dns/zone-setups/full-setup/setup/)).

1. Add the zone in Cloudflare (Free plan); the quick scan imports records but is "not guaranteed to find all existing DNS records", so review the zone by hand ([full setup](https://developers.cloudflare.com/dns/zone-setups/full-setup/setup/)).
2. Make sure the Cloudflare zone holds the Private Email records Namecheap lists for third-party DNS: `MX @ 10 mx1.privateemail.com`, `MX @ 10 mx2.privateemail.com`, `TXT @ v=spf1 include:spf.privateemail.com ~all`, the DKIM `TXT`, and `_dmarc` ([Namecheap KB](https://www.namecheap.com/support/knowledgebase/article.aspx/1340/2176/namecheap-private-email-records-for-domains-with-thirdparty-dns/)).
   The DKIM host is `default._domainkey` for subscriptions bought before 2026-06-02 and `privateemail._domainkey` after; `redplanettribe.org` publishes `default._domainkey` today, so copy that value verbatim ([Namecheap KB](https://www.namecheap.com/support/knowledgebase/article.aspx/1340/2176/namecheap-private-email-records-for-domains-with-thirdparty-dns/), `dig`, 2026-12-07).
   Optional client-autoconfig records are `mail`, `autodiscover`, `autoconfig` CNAMEs to `privateemail.com` and an `_autodiscover._tcp` SRV; none are published today.
   Records currently published (2026-12-07): the two MX, the SPF TXT, `default._domainkey`, `_dmarc` (`p=none`) and the apex `A` 162.159.152.19; no `AAAA`, `CAA` or `www`.
3. Namecheap's mail mode (`OX` for Private Email) is a Namecheap DNS setting, read only "while the domain uses Namecheap DNS", so after the switch the records in the Cloudflare zone are what deliver mail ([domain_records](https://github.com/namecheap/terraform-provider-namecheap/blob/master/docs/resources/domain_records.md), [Namecheap KB](https://www.namecheap.com/support/knowledgebase/article.aspx/1340/2176/namecheap-private-email-records-for-domains-with-thirdparty-dns/)).
4. Turn off DNSSEC at the registrar first if it is on; `redplanettribe.org` has no `DS` record today, so this step is a no-op ([full setup](https://developers.cloudflare.com/dns/zone-setups/full-setup/setup/), `dig DS`, 2026-12-07).
5. Change the nameservers at Namecheap to the two Cloudflare assigns; they cannot be chosen ([full setup](https://developers.cloudflare.com/dns/zone-setups/full-setup/setup/)).
6. Keep the existing apex `A` record and any Sevalla records as **DNS only** so behavior does not change (section 1).
7. Optionally transfer the registration to Cloudflare Registrar later; that requires the zone to be active on Cloudflare first and the domain not registered or transferred in the last 60 days ([transfer](https://developers.cloudflare.com/registrar/get-started/transfer-domain-to-cloudflare/)).

Risk: the cutover touches the organisation's email (including the CoC contact), so a missed record breaks mail; it is reversible by pointing the nameservers back.
An existing Sevalla domain on this zone would see its Sevalla-required records change shape (`CNAME` instead of `A`) only if it is re-added; whether Sevalla re-checks an Active domain after a nameserver change is **Unverified**.

## 4. Candidate names and prices

No registrar availability searches were run; prices come from public price pages only.

| Option | First year | Renewal per year | Source |
|---|---|---|---|
| Subdomain of `redplanettribe.org` (for example `app.redplanettribe.org`) | $0 | $0 | Existing domain |
| `.org` at Namecheap | $8.48 (sale) | $18.98 | [Namecheap .org](https://www.namecheap.com/domains/registration/gtld/org/) |
| `.app` at Namecheap | $10.98 (sale) | $22.98 | [Namecheap .app](https://www.namecheap.com/domains/registration/gtld/app/) |
| `.dev` at Namecheap | $10.98 (sale) | $20.98 | [Namecheap .dev](https://www.namecheap.com/domains/registration/gtld/dev/) |
| `.ec` at NIC.EC's own storefront | Not shown | $33.00 | [NIC.EC pricing](https://nic.ec/index.php?rp=/domain/pricing) |

- Namecheap adds a $0.20 ICANN fee per registration, renewal or transfer for affected TLDs, and sale prices apply to the first year only ([Namecheap .org](https://www.namecheap.com/domains/registration/gtld/org/)).
- Namecheap has no `.ec` registration page (404 at the cctld URL, 2026-12-07), and Cloudflare Registrar does not list `.ec` either ([Cloudflare TLD policies](https://www.cloudflare.com/tld-policies/)).
  **Unverified:** NIC.EC's first-year registration price and any local-presence or ID requirement for `.ec`.
- Cloudflare Registrar supports `.org`, `.app` and `.dev` and sells at cost with no markup, and a domain bought there uses Cloudflare DNS automatically ([Cloudflare TLD policies](https://www.cloudflare.com/tld-policies/), [Registrar](https://developers.cloudflare.com/registrar/), [full setup](https://developers.cloudflare.com/dns/zone-setups/full-setup/setup/)).
  **Unverified:** Cloudflare's exact per-TLD prices, which are shown only in the dashboard.
- Namecheap notes that `.app` and `.dev` require HTTPS (they are HSTS-preloaded TLDs), which Sevalla provides anyway ([Namecheap .app](https://www.namecheap.com/domains/registration/gtld/app/), [Namecheap .dev](https://www.namecheap.com/domains/registration/gtld/dev/)).

## Recommendations

- **Domain:** Start on a subdomain of `redplanettribe.org` such as `app.redplanettribe.org`: it costs nothing, keeps the org's brand, needs no `www` or redirect, and leaves the existing apex site and email untouched.
  Buy a dedicated name later only if the project needs its own identity; `.org` is the cheapest to renew (~$19/yr at Namecheap, likely less at cost on Cloudflare), while `.ec` costs about $33/yr and is not sold by Namecheap or Cloudflare.
- **Sevalla side:** Manage the domain with `sevalla_application_domain` in `infra/production/`, output `jsondecode(dns_records)` and `status`, and make the custom domain primary once Active (API or dashboard, not Terraform).
  Use the S1 web process, which has no domain-count limit.
- **DNS side, now:** Add the three records (`_cf-custom-hostname.app` TXT, `_acme-challenge.app` TXT, `app` A) by hand at Namecheap, guided by the Terraform output, since the Namecheap provider needs API eligibility plus an IP allowlist that GitHub-hosted runners cannot meet.
  Do not touch `CAA`, and never use `OVERWRITE` mode on this zone.
- **DNS side, if DNS-as-code becomes worth it:** Move the `redplanettribe.org` zone (not the registration) to Cloudflare Free and manage it with `cloudflare/cloudflare` v5 using a zone-scoped token, copying the five Private Email records first.
  Keep Sevalla records on DNS only; proxying adds a second Cloudflare layer and needs Full (strict) for no real gain.
- **Spike to run:** Apply `sevalla_application_domain` once and record whether `dns_records` includes all three records from the start, which decides whether DNS can be wired in one apply.
