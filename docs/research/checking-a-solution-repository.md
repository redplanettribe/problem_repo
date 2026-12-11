# Research: checking that a Solution's repository address is public and open source

Question: [#152](https://github.com/redplanettribe/problem_repo/issues/152), part of the map [#149](https://github.com/redplanettribe/problem_repo/issues/149).
Researched on 2026-12-11 against primary sources: the GitHub, GitLab and Forgejo API documentation and their rate-limit pages, the git protocol documentation, RFC 3986, the SPDX and OSI licence lists, crates.io, and OWASP on SSRF.

How each fact was checked is marked where it matters:

- **Doc**: read on the page linked.
  The pages were read through a fetch tool that extracts text, so re-read a page before quoting it word for word in an ADR.
- **Live**: seen by calling the public endpoint without credentials on 2026-12-11.
  It is how the host behaved that day, not something the host promises.
- **Unconfirmed**: not found in a primary source, or not tested.
  [Section 8](#8-unconfirmed) gathers them.

"Repository" below always means the source repository a **Solution** points to, and "GitLab project" is GitLab's own word for one.

## Summary

- The API can check an address at four depths: its shape only, that a git repository answers there anonymously, what the host's API says about visibility, and what the host's API says about the licence.
- Only GitHub and GitLab report a licence without credentials, and what they report is one best guess from the `LICENSE` file: absent or "other" does not mean the repository is not open source.
  Codeberg (Forgejo) reports no licence at all.
- Without credentials, GitHub allows 60 API requests an hour per IP address and GitLab.com now documents the same figure; Codeberg allows 2,000 per 10 minutes.
  One GitHub token raises GitHub's limit to 5,000 an hour.
- A fixed list of hosts turns the SSRF question from OWASP's hard case (any address) into its easy one (an allowlist), and also makes normalisation tractable, because whether two paths are the same repository is a rule of each host.
- Checking nothing over the network is a real option: shape validation plus the allowlist already blocks most junk, costs no dependency on a third party at posting time, and leaves the rest to reports.

## 1. What the code has today

- The only outbound HTTP call is the SES sender, built on `hyper-util`'s legacy client over `hyper-rustls` with `ring`, the bundled Mozilla roots, HTTPS only and HTTP/1 only ([`backend/Cargo.toml`](../../backend/Cargo.toml), [`ses.rs`](../../backend/crates/api/src/members/infrastructure/ses.rs)).
  It wraps the request in a 10-second `tokio::time::timeout`, because the person is waiting on the form they posted.
- That client does not follow redirects and has no JSON helper; `serde_json` is already a dependency of the `api` crate.
  There is no `reqwest`, and nothing here needs it.
- `url` 2.x is already in `Cargo.lock` as a transitive dependency, but no crate of the workspace depends on it directly.
  The `domain` crate depends only on `uuid`, `time` and `thiserror`; `url` is not on the banned list in [`backend/deny.toml`](../../backend/deny.toml), which names frameworks, but adding anything to `domain` is a decision to make on purpose ([`ARCHITECTURE.md`](../../ARCHITECTURE.md)).
- `deny.toml` allows MIT and Apache-2.0, so `url` (MIT OR Apache-2.0) and `spdx` (Apache-2.0 on crates.io) pass the licence check; sources are crates.io only.
- Where a check would live, following the Members feature and the **Login code** sender ([`ARCHITECTURE.md`](../../ARCHITECTURE.md)):
  - The repository address is a value object in `domain/src/solutions/`, which owns its shape rules and its normalised form, as `Username` owns its folded form.
  - Posting a **Solution** is a write, so it goes through a use case.
    A network check is a port in `domain/src/solutions/application/ports.rs`, with a handwritten fake for the unit tests.
  - The adapter that calls a host is in `api/src/solutions/infrastructure/`, next to the sqlx repository, and is chosen in `app.rs`.
- Rust listens on `127.0.0.1:8081` inside the same container as Next.js ([ADR 0003](../adr/0003-nextjs-fronts-rust-in-one-container.md)) and trusts `CF-Connecting-IP` when its peer is loopback ([ADR 0015](../adr/0015-login-limits-are-counted-in-postgres-and-bound-to-the-browser.md)).
  A request the server could be made to send to loopback would therefore reach the API as a trusted peer, which is what makes SSRF concrete here.
- **Unconfirmed:** whether the Sevalla app leaves from an IP address it shares with other customers.
  Every unauthenticated limit below is counted per IP address, so a shared one could be used up by strangers.

## 2. Recognising and normalising an address

### What is generic

- RFC 3986 makes the scheme and the host case-insensitive and says to lowercase both; every other component is case-sensitive "unless specifically defined otherwise by the scheme" (Doc: [RFC 3986](https://www.rfc-editor.org/rfc/rfc3986) §3.1, §3.2.2, §6.2.2.1).
- The same section normalises percent-encoding, removes dot segments and the default port, and turns an empty path into `/` (§6.2.2.2, §6.2.2.3, §6.2.3).
  Dropping a trailing slash is only right "when equivalence is clearly indicated" (§6.2.4).
- So nothing generic says that `Owner/Name` and `owner/name` are one repository.
  That is a rule of each host, and a host the API does not know cannot be normalised beyond the RFC.

### What each host adds

| | GitHub | GitLab | Forgejo (Codeberg) |
|---|---|---|---|
| Path shape | `owner/name` | `group/…/name`, any depth | `owner/name` |
| Case of the path | Insensitive (Doc) | Insensitive (Live) | Insensitive (Live) |
| `.git` suffix | Not part of the name (Doc) | A slug cannot end in `.git` (Doc) | **Unconfirmed** |
| Canonical form in the API | `full_name`, `html_url` | `path_with_namespace`, `web_url` | `full_name`, `html_url` |
| Stable numeric id | `id`; resolvable anonymously (Live) | `id`; resolvable anonymously (Doc) | `id`; needs a token to resolve (Live) |

- GitHub: the owner and the name are "not case sensitive", and the name is given "without the `.git` extension" (Doc: [repositories API](https://docs.github.com/en/rest/repos/repos?apiVersion=2022-11-28)).
  `GET /repos/Rust-Lang/RUST` answered with `full_name: rust-lang/rust` (Live).
  The web page for a mixed-case address answers 200 without redirecting to the canonical case, so the canonical case comes only from the API (Live).
- GitHub usernames hold only alphanumeric characters and dashes, do not start or end with a dash, and are at most 39 characters (Doc: [username considerations](https://docs.github.com/en/enterprise-cloud@latest/admin/managing-iam/iam-configuration-reference/username-considerations-for-external-authentication), a page about external authentication and the closest primary source found).
  **Unconfirmed:** the rules for a repository name (commonly given as at most 100 characters from `A-Z a-z 0-9 . _ -`).
- `www.github.com` redirects to `github.com` (Live; not documented).
  Clone addresses come as `https://github.com/user/repo.git` and `git@github.com:user/repo.git` (Doc: [about remote repositories](https://docs.github.com/en/get-started/git-basics/about-remote-repositories)); the second is not a URL, so accepting it is a parsing rule of our own.
- GitLab: the path can have any number of segments (`gitlab-org/charts/gitlab` works, Live), so the repository cannot be told from a deeper page by counting segments.
  `-` is a reserved name for a GitLab project, a group and a subgroup, and a slug must start and end with a letter or digit (Doc: [reserved names](https://docs.gitlab.com/user/reserved_names/)).
  GitLab's own links put pages below the repository after `/-/` (Live: `https://gitlab.com/gitlab-org/gitlab-runner/-/blob/main/LICENSE`), so cutting the path at `/-/` is safe; that this is the separator is **Unconfirmed** in the documentation.
  Older addresses without `/-/` use other reserved names such as `blob`, `tree` and `raw` (Doc: same page).
- Forgejo and Gitea use `owner/name`; `GET /api/v1/repos/Forgejo/FORGEJO` on Codeberg answered 200 (Live).

### Renames, and the numeric id

- A renamed GitHub repository redirects from its old name, until someone creates a repository under that name: then "redirects to the renamed repository will no longer work" (Doc: [renaming a repository](https://docs.github.com/en/repositories/creating-and-managing-repositories/renaming-a-repository)).
  GitLab's redirects likewise last "as long as the original path is not claimed by another group, user, or project" (Doc: [repository](https://docs.gitlab.com/user/project/repository/)).
- So a stored address can come to point at a different repository than the one that was posted, on both hosts.
- The API of both hosts answers an old name with a 301 to an address built on the numeric id, not on the new name: `GET /repos/facebook/jest` gave `location: https://api.github.com/repositories/15062869`, and `gitlab-org%2Fgitlab-ce` gave `location: https://gitlab.com/api/v4/projects/13083` (Live).
- The id is therefore the only identity that survives a rename, and two addresses are certainly the same repository when their host and id match.
  GitLab documents that `:id` is "the ID or URL-encoded path" (Doc: [projects API](https://docs.gitlab.com/api/projects/)).
  GitHub's `GET /repositories/{id}` works without credentials (Live) but was not found in the documentation: **Unconfirmed** as a supported endpoint.
  Codeberg answers `GET /api/v1/repositories/{id}` with 401 "token is required" (Live).
- Without a network call, the best duplicate key is the lowercased host plus the lowercased path with `.git` and any trailing slash removed, for hosts whose rules are known.
  It misses a rename: the old and the new address of one repository look like two.

## 3. What each host's API says without credentials

### GitHub

- `GET https://api.github.com/repos/{owner}/{name}` answers 200 for a public repository without credentials (Live).
- The response carries `id`, `full_name`, `html_url`, `private`, `visibility`, `archived`, `fork` and `license`, which is null or an object with `key`, `name`, `spdx_id` and `url` (Doc: [repositories API](https://docs.github.com/en/rest/repos/repos?apiVersion=2022-11-28)).
- A private repository and a missing one both answer 404: GitHub "uses a `404 Not Found` response instead of a `403 Forbidden` response" so as not to confirm that a private repository exists (Doc: [troubleshooting](https://docs.github.com/en/rest/using-the-rest-api/troubleshooting-the-rest-api?apiVersion=2022-11-28)).
  The API cannot tell a **Member** "that repository is private", only "no public repository is there".
- A request must carry a `User-Agent` or it is rejected; `Accept: application/vnd.github+json` is recommended; without `X-GitHub-Api-Version` the version is `2022-11-28`, supported until 2028-03-10 (Doc: [getting started](https://docs.github.com/en/rest/using-the-rest-api/getting-started-with-the-rest-api?apiVersion=2022-11-28), [API versions](https://docs.github.com/en/rest/about-the-rest-api/api-versions?apiVersion=2022-11-28)).
- A redirect "is not an error, and you should follow the redirect" (Doc: [best practices](https://docs.github.com/en/rest/using-the-rest-api/best-practices-for-using-the-rest-api?apiVersion=2022-11-28)).
  That is at odds with OWASP's advice to disable redirects; [section 5](#5-the-risks-of-fetching-an-address-a-member-supplies) reconciles them.
- GitHub ends a request that takes more than 10 seconds (Doc: troubleshooting, above).

### GitLab

- `GET https://gitlab.com/api/v4/projects/{path}` takes the path with `/` encoded as `%2F`, and "can be accessed without authentication if the project is publicly accessible" (Doc: [projects API](https://docs.gitlab.com/api/projects/), [REST API](https://docs.gitlab.com/api/rest/)).
- Without credentials the response carries `id`, `path_with_namespace`, `web_url` and `visibility`, and with `?license=true` also `license` and `license_url` (Live, on `gitlab-org/gitlab-runner`).
  It carries no `archived` key at all, though the documentation lists the field: whether a GitLab project is archived cannot be read anonymously (Live).
- `visibility` is `private`, `internal` or `public` (Doc: projects API).
  A missing GitLab project answers 404, and the documentation says 404 also covers a resource the caller may not access (Doc: [troubleshooting](https://docs.gitlab.com/api/rest/troubleshooting/)).
- "The API redirects only `GET` and `HEAD` requests", and redirects "might need to be followed explicitly" (Doc: REST API).
- `GET /api/v4/version` needs credentials (Live: 401), so it cannot be used to recognise a self-hosted GitLab.

### Forgejo, Codeberg and Gitea

- `GET https://codeberg.org/api/v1/repos/{owner}/{name}` answers 200 without credentials, with `id`, `full_name`, `html_url`, `private`, `archived` and `fork` (Live).
  A missing repository answers 404 (Live).
  Forgejo's documentation points to the reference at `/api/swagger` on each instance and does not say that anonymous reads work (Doc: [API usage](https://forgejo.org/docs/latest/user/api-usage/)).
- Codeberg runs Forgejo 17 (Live: `GET /api/v1/version` gave `17.0.0-166-9de2751+gitea-1.22.0`).
  Its repository object has no licence field, and `GET /repos/{owner}/{name}/licenses` answers 404 (Live: [the instance's OpenAPI document](https://codeberg.org/swagger.v1.json)).
- Gitea has both: on gitea.com the repository object has a `licenses` array and the `/licenses` endpoint exists (Live: `gitea/tea` gave `["MIT"]`).
  **Unconfirmed:** the Gitea version that added them.
- A self-hosted instance answers `GET /api/v1/version`, and Forgejo's version string ends in `+gitea-…`, which tells it from Gitea (Live, on codeberg.org and code.forgejo.org).
  The nodeinfo endpoints answered 404 on both, so they do not identify an instance (Live).
  No documentation describes how to recognise the software a host runs: **Unconfirmed** as a supported method.

### What "open source" can be read from

| Host | Licence in the anonymous API | Form |
|---|---|---|
| GitHub | Yes | `license.spdx_id`, one value |
| GitLab | Yes, with `?license=true` | `license.key`, lowercase (`mit`), one value |
| Gitea | Yes | `licenses`, a list |
| Forgejo (Codeberg) | No | |

- GitHub's detection "matches the contents of a project's `LICENSE` file (if it exists) against a short list of known licenses" with the Licensee gem (Doc: [licenses API](https://docs.github.com/en/rest/licenses/licenses?apiVersion=2022-11-28), [licensing a repository](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/licensing-a-repository)).
- GitLab "detects the license for a project from a file such as `LICENSE` or `COPYING` in the root of the default branch" and compares it with the SPDX list (Doc: [repository](https://docs.gitlab.com/user/project/repository/)).
- The result is one best guess, and it is wrong in ordinary cases (Live):
  - `rust-lang/rust`, licensed MIT or Apache-2.0, reports only `Apache-2.0`.
  - `torvalds/linux`, GPL-2.0 with a note, reports `key: "other"`, `spdx_id: "NOASSERTION"`.
  - `octocat/Spoon-Knife` reports `license: null`.
- So a detected licence is good evidence, and a missing or "other" one is no evidence either way.
  Refusing a **Solution** because the host detected no licence would refuse the Linux kernel.
  That `other` and `NOASSERTION` are what GitHub returns for an unmatched file is **Unconfirmed** in the documentation.
- Whether a detected licence is open source is answerable offline: the SPDX list marks each licence with `isOsiApproved`, 154 of 740 in version 3.29.0 (Doc: [accessing the SPDX list](https://github.com/spdx/license-list-data/blob/main/accessingLicenses.md); Live: [licenses.json](https://spdx.org/licenses/licenses.json)).
  The `spdx` crate (0.13.8, released 2026-12-07, Apache-2.0) embeds that list and offers `LicenseId::is_osi_approved()` (Live: [crates.io](https://crates.io/crates/spdx), [docs.rs](https://docs.rs/spdx/latest/spdx/)).
  OSI also publishes its list at `https://opensource.org/api/license` (Doc: [OSI's announcement](https://opensource.org/blog/introducing-the-new-api-for-osi-approved-licenses)); calling it at posting time adds a second third party for what a crate already holds.
- Hosting on Codeberg is not proof either: its rules expect public work to carry "a suitable license" but nothing enforces it technically (Doc: [Codeberg FAQ](https://docs.codeberg.org/getting-started/faq/)).

## 4. Rate limits without credentials

| Host | Limit | Counted by | Over the limit | Source |
|---|---|---|---|---|
| GitHub API | 60 an hour | IP address | 403 or 429 | Doc |
| GitHub API, with a token | 5,000 an hour | token's owner | 403 or 429 | Doc |
| GitLab.com API | 60 an hour documented; headers still show 500 a minute | IP address | 429 | Doc, Live |
| GitLab.com `GET /projects/:id` | 400 a minute | | 429 | Doc |
| Codeberg, API and git together | 2,000 per 10 minutes | IP address (assumed) | 403 today, 429 planned | Live, not documented |

- GitHub: "The primary rate limit for unauthenticated requests is 60 requests per hour", by originating IP address; an authenticated user has 5,000 (Doc: [rate limits](https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api?apiVersion=2022-11-28)).
  The headers are `x-ratelimit-limit`, `-remaining` and `-reset` (UTC epoch seconds), and `retry-after` on a secondary limit.
  "Continuing to make requests while you are rate limited may result in the banning of your integration."
- A GitHub App installation gets at least 5,000 an hour (Doc: same page); it needs a private key and token exchange, where a personal access token is one secret in one environment variable (that a token with no permissions is enough to read public repositories is **Unconfirmed**).
- A conditional request does not save anything without credentials: a 304 is free only when "the request was made while correctly authorized with an `Authorization` header" (Doc: best practices, above), and an anonymous 304 lowered `x-ratelimit-remaining` (Live).
- GitHub announced on 2025-05-08 that it is tightening limits on requests without authentication, including anonymous HTTPS clones and downloads from `raw.githubusercontent.com`, without giving numbers (Doc: [changelog](https://github.blog/changelog/2025-05-08-updated-rate-limits-for-unauthenticated-requests/)).
  The anonymous allowance should be treated as something that can shrink.
- GitLab.com: unauthenticated traffic is limited to 60 requests an hour per IP address on every plan, next to the older 500 a minute, and "Whichever limit is lower applies" (Doc: [GitLab.com rate limits](https://docs.gitlab.com/user/gitlab_com/rate_limits/)).
  The response headers still said `ratelimit-limit: 500` (Live), so the documentation and the observed behaviour disagree; plan for 60 an hour.
  "Rate limiting responses for the Projects, Groups, and Users APIs do not include informational headers."
  A self-hosted GitLab sets its own limits: **Unconfirmed**.
- Codeberg documents no limit.
  Its responses carry `ratelimit-policy: "baseline";q=2000;w=600` (Live), and a Codeberg maintainer states 2,000 requests per 10 minutes, git requests included, answered with 403 for now ([Codeberg/Community#2629](https://codeberg.org/Codeberg/Community/issues/2629), an issue comment, not documentation).
- What 60 an hour means here: one check per **Solution** posted, so 60 **Solutions** an hour per host before the check has to degrade.
  That is far above what a new site in one city will see, unless the outgoing IP address is shared (**Unconfirmed**, section 1) or the check is repeated, for example on every page view or in a recurring sweep of all **Solutions**.
- The limit is also a lever for abuse: a **Member** who posts addresses in a loop spends the site's allowance for everyone.
  A limit on posting per **Member**, which the map already plans, bounds it.

## 5. The risks of fetching an address a Member supplies

### What OWASP says

- The cheat sheet separates two cases: the application "can send request only to identified and trusted applications", where an allowlist works, and the application "can send requests to ANY external IP address or domain name" (Doc: [SSRF prevention cheat sheet](https://cheatsheetseries.owasp.org/cheatsheets/Server_Side_Request_Forgery_Prevention_Cheat_Sheet.html)).
- For the first case:
  - Compare the host for exact equality, never by substring or suffix.
  - "Do not accept complete URLs from the user": match the host against the allowlist and build the request yourself.
  - Disable redirect following.
  - "Domain allowlisting alone does not prevent DNS rebinding": bind the connection to the addresses that were validated.
- For the second case an allowlist is impossible, and a blocklist "is not an impenetrable wall" but "the best solution in this scenario":
  - Allow only `http` and `https`.
  - Resolve the name (A and AAAA) and reject loopback, link-local, private, multicast and other special-purpose addresses, after unmapping IPv4-mapped IPv6 addresses.
    The minimum list includes `169.254.169.254` and the other cloud metadata addresses.
  - "Connect only to an IP address validated" in that step, because "a second, unchecked DNS lookup between validation and connection can bypass these checks".
  - Disable redirects.
- The OWASP Top 10 adds "Do not send raw responses to clients" and "Enforce the URL schema, port, and destination with a positive allow list", and says flatly "Do not mitigate SSRF via the use of a deny list or regular expression" (Doc: [A10:2021](https://top10.owasp.org/2021/A10_2021-Server-Side_Request_Forgery_%28SSRF%29)).
  The two OWASP documents disagree on blocklists; both prefer the allowlist where one is possible.
- Neither document gives guidance on timeouts or on the size of a response: the limits below are our own, not OWASP's.

### What it means for this API

- With a fixed list of hosts, the server never requests the address the **Member** typed.
  It parses the address, takes the owner and the name, checks them against a strict pattern, and builds a request to a constant such as `https://api.github.com` itself.
  That is OWASP's first case, and it needs no DNS pinning and no address blocklist: the destination is not chosen by the **Member**.
- The one redirect that matters is the rename (section 2).
  Following at most one redirect, and only when its `location` is on the same constant API host, keeps the allowlist intact; the alternative is to treat a 301 as "moved, post the new address".
- With any host accepted (self-hosted GitLab or Forgejo), it is the second case in full.
  The existing client resolves names itself, so the adapter would need a custom resolver or connector that validates the resolved addresses and connects only to those; `hyper-util`'s `HttpConnector` accepts a custom resolver (**Unconfirmed** that this is enough to pin the address, it was not prototyped).
  The loopback API of [ADR 0003](../adr/0003-nextjs-fronts-rust-in-one-container.md) and the database's internal address are what a mistake would expose.
- Slow or hostile hosts: the form POST waits on the check, as it waits on SES today.
  A known host bounds this well: one request, a timeout as in `ses.rs`, a cap on the bytes read from the body (a GitHub repository object is a few kilobytes), and a decision on what a timeout means.
  An arbitrary host can hold the connection open to the timeout on every post.
- What a failure of the check means has to be decided either way: if GitHub is down, slow or rate-limiting, posting a **Solution** either fails (the site depends on a third party to accept a post) or succeeds unchecked (the check is advisory).
- Privacy: the request goes from the server, so the host sees the site's IP address and the repository, not the **Member**.
  Nothing about the **Member** needs to be sent, and the `User-Agent` GitHub requires should name the site, not a person.
- No client JavaScript is involved in any option, so none of them reopens [ADR 0001](../adr/0001-nextjs-as-thin-ssr-frontend.md).

## 6. A check that needs no host API

- Every git host that serves HTTPS answers `GET <repository>/info/refs?service=git-upload-pack`.
  A smart server answers 200 with `Content-Type: application/x-git-upload-pack-advertisement` and a body whose first five bytes match `^[0-9a-f]{4}#` (Doc: [git HTTP protocol](https://git-scm.com/docs/gitprotocol-http)).
- GitHub, GitLab.com and Codeberg answer that way for a public repository, and 401 for a missing one (Live).
  The documentation says 403 for no access and 404 or 410 for a missing repository, so anything other than the 200 above should be read as "not public" without telling the cases apart.
- It proves one thing: a git repository is readable there by anyone.
  It says nothing about the licence, the canonical name, the id, or whether the repository is archived.
- It is host-neutral, which is exactly why it is the SSRF hard case if used for arbitrary hosts: the server requests an address built from what the **Member** typed.
  Restricted to an allowlist it is safe, but then the host API gives more for the same request.
- On GitLab.com, git over HTTPS is counted apart from the 60 an hour API limit (15,000 a minute per IP address, Doc: rate limits, above); on Codeberg it shares the API's limit; GitHub now limits anonymous git over HTTPS without publishing a number.
- Reading the licence without a host API means fetching the `LICENSE` file and matching its text.
  `askalono`, the usual Rust crate for that, was archived on 2026-05-27 (Live: [repository](https://github.com/jpeddicord/askalono)); the `spdx` crate has a `detection` feature that was not evaluated.
  It would also mean guessing the default branch and the file name per host, which the host API already does.

## 7. The options

From the least the API can do to the most.
Each option includes the ones above it.

| | Option | Catches | Cost | Risk |
|---|---|---|---|---|
| A | Shape only: an `https` address, parsed and normalised, fetch nothing | Text that is not an address | A value object in `domain`; no network, no new dependency unless `url` is added | Accepts any site, dead links and private repositories; duplicates only by string |
| B | A plus an allowlist of hosts with a path pattern each | Addresses that are not a repository on a known host | A short list in `domain` and a decision on which hosts | Refuses a self-hosted **Solution**; still accepts dead links and private repositories; misses renames |
| C | B plus the anonymous git probe on the allowlisted host | Missing and private repositories | A port, an adapter, a timeout, a failure policy | Depends on a third party at posting time; no canonical name, id or licence |
| D | B plus the host API for existence and visibility | Missing and private repositories; gives the canonical name and the id, so renames and duplicates are exact; `archived` on GitHub and Codeberg | As C, plus a JSON shape per host (three hosts, three adapters) and rate-limit handling | 60 an hour per IP address on GitHub and GitLab.com; an undocumented limit on Codeberg; possibly a shared outgoing IP address |
| E | D plus the detected licence, checked against OSI approval | A repository whose detected licence is not open source | The `spdx` crate or a short list of ids; a rule for null and "other"; nothing for Codeberg | False refusals if a missing licence blocks (dual licences, `NOASSERTION`); the same request as D on GitHub and GitLab, so no extra quota |
| F | D or E with a GitHub token | The same, at 5,000 an hour on GitHub | A secret, its environment variable in Terraform, its rotation; expand/contract applies to the variable | A credential to leak, though one with no permissions exposes only quota |
| G | Any host, including self-hosted | Self-hosted **Solutions** | Software detection per host, a resolver that blocks private addresses and pins the connection, redirects off, a body cap | OWASP's hard case; the loopback API and the database's internal address are the targets |

Notes that cut across the options:

- A and B need no ADR about outbound calls and cannot fail because someone else is down; everything from C on makes posting a **Solution** depend on another site unless a failed check lets the post through.
- D is the smallest option that makes "the same repository is not posted twice" exact, because only the host knows the id.
  Under A to C the duplicate key is the normalised string, which is right except across renames.
- E can inform without blocking: store the detected licence and show it, and refuse only when a licence is detected and is not OSI-approved.
  That avoids the false refusals, and leaves an unlicensed repository to be reported.
- The moderation the map already fixes (a report form that reaches the **Operator**, a maintainer hiding a post from the command line) is the backstop for whatever the chosen option lets through, and for what no option can check: that the repository holds what the **Solution** says, or that it stays public and licensed after it is posted.
- A repository can become private, be deleted or change licence after the check.
  A check at posting time says nothing about later; re-checking on a schedule multiplies the request count by the number of **Solutions** and is where the anonymous limits would actually bite.
- GitHub alone probably covers most **Solutions**; **Unconfirmed**, no data on where the community's repositories live.
  Each extra host in D or E is one more adapter and one more response shape to keep working.

## 8. Unconfirmed

- How a private repository answers on each host: only missing repositories were tested.
  GitHub's documentation says 404; GitLab's implies it; Forgejo's says nothing.
- Whether the Sevalla app's outgoing IP address is shared with other customers, and whether it is stable.
- GitHub: whether a token with no permissions gets the 5,000 an hour; `GET /repositories/{id}` as a documented endpoint; `other` and `NOASSERTION` as documented values; the rules for a repository name; the new anonymous limits announced in 2025.
- GitLab: which of 60 an hour and 500 a minute is enforced on GitLab.com today; the defaults of a self-hosted instance; `/-/` as the documented separator; that detection uses Licensee.
- Codeberg and Forgejo: any documented rate limit or API policy (the figure comes from headers and an issue comment); the Terms of Use were not read; whether `.git` can end a repository name; the Gitea version that added `licenses`.
- Rust: that a custom resolver on `hyper-util`'s connector is enough to pin a validated address; the `spdx` crate's `detection` feature; the dual-licence note in the `spdx` README against `deny.toml` (crates.io says Apache-2.0).
- OWASP gives no figures for timeouts or response sizes; those in section 5 are judgement.
- Every quotation was read through a text extractor; re-read the page before copying one into an ADR.

## Implications for this project

- Decide the host list first: it settles the SSRF case, the normalisation rules and the number of adapters at once.
  An allowlist of GitHub, GitLab.com and Codeberg keeps the server from ever requesting an address a **Member** typed.
- Decide next whether posting a **Solution** may depend on a third party answering.
  If not, the choice is A or B, or D with a failed check letting the post through.
- If the same repository must not be posted twice even across a rename, only D gives that, and the stored identity is the host plus the numeric id, with the canonical address from the API kept for display.
- Do not make a detected licence a condition of posting: GitHub and GitLab guess one licence from one file, and Codeberg reports none.
  If the licence is used, use it to inform, and refuse only a detected licence that is not OSI-approved.
- Anonymous calls are enough to start: one call per **Solution** posted fits in 60 an hour.
  Confirm how the Sevalla app's outgoing IP address is shared before relying on that, and keep a GitHub token as the known next step, not the first one.
- If a network check is adopted, it deserves an ADR: it is the API's first outbound call driven by what a **Member** submits, and the allowlist, the single same-host redirect, the timeout and the failure policy are the decisions a later contributor would otherwise undo.
