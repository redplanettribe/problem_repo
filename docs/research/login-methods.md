# Research: login methods for Members

Ticket: [#103](https://github.com/redplanettribe/problem_repo/issues/103), part of the map [#102](https://github.com/redplanettribe/problem_repo/issues/102).
Researched on 2026-12-09.
Crate versions, release dates, licences and dependencies come from the crates.io API (`https://crates.io/api/v1/crates/<name>` and `/<name>/<version>/dependencies`) on that day, unless another source is cited.
Lines marked "Inference" are reasoning from the cited facts, not something a source states.

Fixed constraints from the map: the Rust API (axum 0.8, sqlx 0.9, Postgres) owns login and sessions ([ADR 0001](../adr/0001-nextjs-as-thin-ssr-frontend.md)), no passwords are stored, no third-party auth SaaS is used, and the audience is people in Quito with a need, not developers.
This note reports facts and trade-offs; it does not choose.

## 1. What every method shares

- **Licences.**
  `backend/deny.toml` allows MIT, Apache-2.0, ISC, MPL-2.0 and LGPL-3.0-or-later among others, so every crate named in this note has an allowed licence on its own; transitive dependencies were not run through `cargo deny` here.
- **Rust version.**
  The toolchain is pinned to 1.100.1 (`backend/rust-toolchain.toml`), above the highest minimum Rust version found below (1.89, `webauthn-rs`).
- **No outbound HTTP client today.**
  The workspace has no HTTP client crate (`backend/Cargo.toml`), so Google login and an emailed code both add one, plus a TLS stack; passkeys do not.
- **No SMTP from production.**
  Sevalla blocks outbound TCP ports 25, 465, 587 and 2525 in every location and says "To send email, use your email provider's HTTP API" ([Sevalla infrastructure](https://docs.sevalla.com/platform/infrastructure), [Sevalla networking](https://docs.sevalla.com/applications/networking)).
- **Sessions are separate.**
  Every method ends with the API issuing its own session; that design is another ticket.
  For reference, the maintained crates are:

| Crate | Latest | Released | Licence | Note |
| --- | --- | --- | --- | --- |
| [tower-sessions](https://crates.io/crates/tower-sessions) | 0.15.0 | 2026-02-01 | MIT | Session middleware for `tower`; depends on `tower-cookies` 0.11 |
| [tower-sessions-sqlx-store](https://crates.io/crates/tower-sessions-sqlx-store) | 0.16.0 | 2026-11-11 | MIT | Postgres store; depends on `sqlx` ^0.9.0, the workspace's version |
| [axum-login](https://crates.io/crates/axum-login) | 0.19.0 | 2026-11-21 | MIT | Login layer over `tower-sessions` 0.15 for axum ^0.8.1 |
| [axum-extra](https://crates.io/crates/axum-extra) | 0.12.6 | 2026-04-14 | MIT | Optional `cookie` feature (`cookie` ^0.18) for hand-rolled session cookies |

- **Phishing baseline.**
  NIST SP 800-63B-4 defines phishing resistance as "the ability of the authentication protocol to prevent the disclosure of authentication secrets" to an impostor, and names WebAuthn as an example of a phishing-resistant protocol ([NIST SP 800-63B-4, Sec. 3.2.5](https://pages.nist.gov/800-63-4/sp800-63b.html)).
- **Enumeration and throttling.**
  OWASP asks for a generic response whether or not the identifier exists, and for login throttling that cannot be turned into a denial of service against someone else ([OWASP Authentication Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/Authentication_Cheat_Sheet.html)).
- **Devices.**
  StatCounter reports mobile operating systems in Ecuador for November 2026 as Android 74.78% and iOS 25.22% ([StatCounter](https://gs.statcounter.com/os-market-share/mobile/ecuador)).
  StatCounter is the owner of that measurement, but it is a traffic sample, not a census.

## 2. Google through OpenID Connect

### Crates

| Crate | Latest | Released | Licence | Note |
| --- | --- | --- | --- | --- |
| [openidconnect](https://crates.io/crates/openidconnect) | 4.1.0 | 2026-10-31 | MIT | Minimum Rust 1.88; first published 2018; about 6.9M downloads in 90 days |
| [oauth2](https://crates.io/crates/oauth2) | 5.0.0 | 2025-01-21 | MIT OR Apache-2.0 | Pulled in by `openidconnect`; same author |
| [jsonwebtoken](https://crates.io/crates/jsonwebtoken) | 12.0.0 | 2026-11-13 | MIT | Enough on its own if only an ID token has to be verified |
| [reqwest](https://crates.io/crates/reqwest) | 0.13.5 | 2026-09-08 | MIT OR Apache-2.0 | HTTP client for discovery, keys and the code exchange |
| [axum-oidc](https://crates.io/crates/axum-oidc) | 0.6.0 | 2025-01-12 | LGPL-3.0-or-later | Stale: depends on `openidconnect` ^3.5, `reqwest` ^0.11 and `tower-sessions` ^0.14 |

- `openidconnect` is a Relying Party library with "extensible, strongly-typed interfaces for the OpenID Connect protocol"; it covers provider discovery, the authorization URL, the code exchange, and ID token verification including the nonce ([openidconnect docs](https://docs.rs/openidconnect/4.1.0/openidconnect/)).
- Its docs link an example for Google in the repository ([openidconnect docs](https://docs.rs/openidconnect/4.1.0/openidconnect/)).
- Its `reqwest` feature is on by default, and `oauth2` 5.0.0 requires `reqwest` ^0.12, one minor behind the current 0.13.5 ([oauth2 5.0.0 dependencies](https://crates.io/api/v1/crates/oauth2/5.0.0/dependencies)).
  With `default-features = false`, any async function from request to response can be the HTTP client ([openidconnect docs](https://docs.rs/openidconnect/4.1.0/openidconnect/)).
- The docs warn to "configure the HTTP client not to follow redirects", and its secret types have no `PartialEq` because of timing side channels ([openidconnect docs](https://docs.rs/openidconnect/4.1.0/openidconnect/)).
- It depends on `rand` ^0.8.5 and `sha2` ^0.10, while the workspace lockfile has `rand` 0.10.5 and `sha2` 0.11.3, so it adds duplicate versions ([openidconnect 4.1.0 dependencies](https://crates.io/api/v1/crates/openidconnect/4.1.0/dependencies)).
  `deny.toml` only warns on duplicates.

### Two shapes that keep the Rust API in charge

- **Authorization code flow.**
  The browser is sent to Google and comes back to a callback route on the API with a code, which the API exchanges for an ID token.
  The API must check `state` on return ("you must confirm that the `state` received from Google matches the session token you created") and Google recommends a `nonce` for replay protection ([Google OpenID Connect](https://developers.google.com/identity/openid-connect/openid-connect)).
  OpenID Connect Core says that if a nonce was sent, "a nonce Claim MUST be present and its value checked" ([OpenID Connect Core 1.0, Sec. 3.1.3.7](https://openid.net/specs/openid-connect-core-1_0.html)).
  Inference: the `state`, nonce and PKCE verifier need short-lived server-side or cookie storage between the two requests.
- **Google Identity Services button.**
  Google's script renders the button and POSTs the ID token as the `credential` field to a login endpoint, with a `g_csrf_token` in both a cookie and the body that the server must compare ([Verify the Google ID token](https://developers.google.com/identity/gsi/web/guides/verify-google-id-token)).
  The server then verifies the signature against Google's published keys, that `aud` equals the client ID, that `iss` is `accounts.google.com` or `https://accounts.google.com`, and that `exp` has not passed ([Verify the Google ID token](https://developers.google.com/identity/gsi/web/guides/verify-google-id-token)).
  Inference: this shape needs no client secret and no code exchange, but it loads a third-party script on the login page and the endpoint is still a route on the Rust API, so ADR 0001 holds either way.
- Either way the keys come from the `jwks_uri` in the discovery document at `https://accounts.google.com/.well-known/openid-configuration`, and can be cached because "Google changes its public keys only infrequently" ([Google OpenID Connect](https://developers.google.com/identity/openid-connect/openid-connect)).

### Operations

- **Registration.**
  An OAuth client is created in a Google Cloud project, and Google's policy requires "separate projects in the Google Cloud Console for each deployment tier" ([Google OAuth 2.0 policies](https://developers.google.com/identity/protocols/oauth2/policies)).
- **Publishing status.**
  A project in Testing is "limited to up to 100 test users" and their authorizations "expire seven days from the time of consent"; In production opens it to anyone with a Google Account ([Google Cloud: app audience](https://support.google.com/cloud/answer/15549945)).
- **Review.**
  Brand verification applies to an External, published app that shows a logo or display name.
  It needs a public home page, a privacy policy on the same domain that discloses how Google user data is used, and ownership of the top private domain verified in Google Search Console ([brand verification](https://developers.google.com/identity/protocols/oauth2/production-readiness/brand-verification)).
  The automated check usually finishes in minutes, and a manual review usually takes 2 to 3 business days ([brand verification](https://developers.google.com/identity/protocols/oauth2/production-readiness/brand-verification)).
  The heavier data access verification applies only to sensitive and restricted scopes ([brand verification](https://developers.google.com/identity/protocols/oauth2/production-readiness/brand-verification)); `openid`, `email` and `profile` are the only scopes login needs ([Google OpenID Connect](https://developers.google.com/identity/openid-connect/openid-connect)).
- **Redirect URIs** must use HTTPS, with localhost exempt, and cannot contain wildcards ([Google web server flow](https://developers.google.com/identity/protocols/oauth2/web-server)).
- **Secrets.**
  The code flow holds a client ID and a client secret; Google says "You must never commit client credentials into publicly available code repositories" ([Google OAuth 2.0 policies](https://developers.google.com/identity/protocols/oauth2/policies)).
  No refresh token is needed: `access_type` defaults to `online`, and `offline` is only for calling Google APIs when the person is absent ([Google web server flow](https://developers.google.com/identity/protocols/oauth2/web-server)).
- **Cost.**
  No price was found on the pages read for Google login itself; this was not confirmed against a pricing page.

### Identifier and username prefill

- `sub` is "unique among all Google Accounts and never reused", at most 255 case-sensitive ASCII characters, and Google says to "Use `sub` within your application as the unique-identifier key" ([Google OpenID Connect](https://developers.google.com/identity/openid-connect/openid-connect)).
- OpenID Connect Core defines `sub` as "A locally unique and never reassigned identifier within the Issuer" ([OpenID Connect Core 1.0, Sec. 2](https://openid.net/specs/openid-connect-core-1_0.html)).
  Inference: the stored key is the pair of issuer and `sub`, which also leaves room for another OpenID Connect provider later.
- The email "may not be unique to this account and could change over time", so it must not be the key ([Google OpenID Connect](https://developers.google.com/identity/openid-connect/openid-connect)).
- Google is authoritative for the address only when it ends in `@gmail.com`, or when `email_verified` is true and `hd` is set; otherwise ownership "may have since changed" ([Verify the Google ID token](https://developers.google.com/identity/gsi/web/guides/verify-google-id-token)).
- With the `profile` scope the token "might (but is not guaranteed to)" carry `name`, `given_name` and `picture` ([Google OpenID Connect](https://developers.google.com/identity/openid-connect/openid-connect)).
  Inference: a username can be suggested from `given_name` or the email's local part when present, but the first-login form must work without them.

### What it asks of the person

- A Google Account, and a tap on a button and an account chooser; nothing to type or remember.
- Inference: an Android phone is normally set up with a Google Account, which fits the 74.78% Android share above, but people on iOS without a Google Account have no way in if this is the only method.
  No primary source for Google Account ownership in Ecuador was found.

### Pitfalls

- **In-app browsers.**
  Google refuses authorization requests from embedded user agents with a `disallowed_useragent` error, and says "Web developers may encounter this error when an iOS or macOS app opens a general web link in an embedded user-agent" ([Google web server flow](https://developers.google.com/identity/protocols/oauth2/web-server)).
  Inference: a link to the site opened inside a chat or social app's built-in browser can fail to log in until it is reopened in the system browser.
  Which apps in use in Quito do this was not verified.
- **Recovery is Google's.**
  A person who loses their Google Account loses the only key to their Member record, and the site has no other verified contact unless it also stores the email.
- **Dependence on one provider.**
  Google can suspend the Cloud project or change its policies, which would stop every login at once.
  The stored `sub` values only have meaning for this OAuth client's issuer.
- **Phishing.**
  The site never sees a credential, so there is nothing of the site's to phish; the risk moves to the person's Google Account and its own protections.
- **Privacy.**
  Google learns each time a person logs in to the site, and the privacy policy that brand verification requires must say how Google data is used.
  This interacts with the map's open research on Ecuador's data protection law.

## 3. Emailed magic link or one-time code

### Crates

| Crate | Latest | Released | Licence | Note |
| --- | --- | --- | --- | --- |
| [reqwest](https://crates.io/crates/reqwest) | 0.13.5 | 2026-09-08 | MIT OR Apache-2.0 | Calls an email provider's HTTP API |
| [resend-rs](https://crates.io/crates/resend-rs) | 0.41.0 | 2026-12-07 | MIT | Resend's own SDK; depends on `reqwest` ^0.13 |
| [aws-sdk-sesv2](https://crates.io/crates/aws-sdk-sesv2) | 1.152.0 | 2026-12-09 | not checked | AWS's SDK for SES |
| [lettre](https://crates.io/crates/lettre) | 0.11.26 | 2026-12-09 | MIT | SMTP client and message builder; minimum Rust 1.85 |
| [rand](https://crates.io/crates/rand), [sha2](https://crates.io/crates/sha2), [subtle](https://crates.io/crates/subtle) | 0.10.5, 0.11.3, 2.6.1 | 2026-12-09, 2026-11-30, 2024-06-24 | not checked | Token generation, hashing at rest, constant-time comparison |

- No maintained crate that implements the whole emailed-login flow for axum was found; the flow is a table of hashed, expiring, single-use tokens plus two routes, written in the `domain` and `api` crates.
  This search was not exhaustive.
- `lettre` sends over SMTP, with `native-tls` as a default feature and rustls as an option, and has a file transport that writes `.eml` files ([lettre docs](https://docs.rs/lettre/0.11.26/lettre/)).
  Because Sevalla blocks the SMTP ports, `lettre`'s SMTP transport cannot be the production path unless a provider offers another port ([Sevalla networking](https://docs.sevalla.com/applications/networking)).
  Inference: `lettre` can still serve local development against a Compose mail catcher (ADR 0005), at the cost of two sending paths.

### Operations

- **A sender is required, and it is a third party.**
  It is an email delivery service, not an auth service: tokens, expiry and sessions stay in the Rust API.
  Whether that satisfies "no third-party auth SaaS" is a decision for the grilling ticket.
- **Free tiers and prices** on 2026-12-09:

| Provider | Free allowance | First paid step | Source |
| --- | --- | --- | --- |
| Resend | 3,000 emails per month, capped at 100 per day, 3 domains | $20 per month for 50,000 | [Resend pricing](https://resend.com/pricing) |
| Postmark | 100 emails per month | $15 per month from 10,000 | [Postmark pricing](https://postmarkapp.com/pricing) |
| Amazon SES | No free message count listed; new AWS accounts get credits | $0.10 per 1,000 emails | [SES pricing](https://aws.amazon.com/ses/pricing/) |

- Brevo's pricing page could not be read, so it is not in the table.
- **Sending domain.**
  Resend requires a verified domain before any email can be sent, proved with DKIM and SPF records ("`TXT` and `MX` or `CNAME` records"), and the `from` address must be on it ([Resend: add a domain](https://resend.com/docs/dashboard/domains/add-domain)).
  Resend recommends "sending your emails from one or more subdomains" ([Resend: domains](https://resend.com/docs/dashboard/domains/introduction)).
  `redplanettribe.org` is on Namecheap DNS with Namecheap Private Email ([sevalla-domains.md](sevalla-domains.md)), so the apex already carries mail records.
  Inference: a sending subdomain avoids touching the apex's existing SPF record.
- **Deliverability.**
  Gmail requires every sender to personal Gmail accounts to "Set up SPF or DKIM email authentication", have valid forward and reverse DNS, use TLS, and keep the reported spam rate below 0.3% ([Gmail sender guidelines](https://support.google.com/mail/answer/81126?hl=en)).
  Senders of 5,000 or more messages a day also need SPF and DKIM together, DMARC, and alignment of the `From:` domain ([Gmail sender guidelines](https://support.google.com/mail/answer/81126?hl=en)).
  Resend lists a DMARC record as a step after verification and says it "is important for email deliverability" ([Resend: add a domain](https://resend.com/docs/dashboard/domains/add-domain)).
- **Secrets.**
  One provider API key, plus the DNS records.
  Sevalla's egress address is shared with other workloads, so the provider must be authenticated with the key, not an IP allowlist ([Sevalla networking](https://docs.sevalla.com/applications/networking)).
- **Cost exposure.**
  Inference: the send endpoint is unauthenticated by nature, so without rate limits anyone can spend the quota, and on Resend's free plan 100 requests in a day stop login for everyone until the next day.
  The map lists abuse as not yet specified.

### Identifier and username prefill

- The identifier is the email address the person typed, proved by receiving the message.
- Inference: the API has to decide how to normalise it (case, and whether provider-specific aliases count as the same Member), and changing address later needs its own flow.
- Inference: the local part of the address can prefill a username suggestion; nothing else is known about the person.
- Unlike Google's `sub`, the address is personal data the site must store, which touches the map's privacy ticket.

### What it asks of the person

- An email address they can open on the spot, typing it correctly, switching to the mail app, and coming back.
- **Link.**
  One tap, but the link opens in whichever browser the mail app chooses.
  Inference: that may be a different browser or device from the one where the person started, so the session lands away from the tab they were using.
- **Code.**
  The person reads a short code and types it into the tab they started in, which works across devices.
  HTML defines the `one-time-code` autofill field as a "One-time code used for verifying user identity", which lets browsers offer the code ([HTML Standard](https://html.spec.whatwg.org/multipage/form-control-infrastructure.html)).
  Which browsers fill it from email, not SMS, was not verified.
- Every login waits on email delivery, unless sessions are long-lived.

### Pitfalls

- **Link scanners.**
  Microsoft Defender for Office 365 scans URLs "prior to message delivery", and URLs without a reputation "are detonated asynchronously in the background" ([Microsoft Safe Links](https://learn.microsoft.com/en-us/defender-office-365/safe-links-about)).
  Inference: a scanner that fetches the link can consume a single-use token before the person taps it, unless the link lands on a page that needs a further tap to log in; a typed code is not affected.
  That page describes business mailboxes, not personal Outlook.com ones.
- **Phishing.**
  NIST states that "OTP authentication is not phishing-resistant" and that manually entered codes "SHALL NOT be considered phishing-resistant" ([NIST SP 800-63B-4, Sec. 3.1.4 and 3.2.5](https://pages.nist.gov/800-63-4/sp800-63b.html)).
  Inference: a person can be talked into reading a code to an impostor or typing it into a look-alike site, and a magic link trains people to tap login links in email.
- **Email as an authenticator.**
  NIST says "Email SHALL NOT be used for out-of-band authentication", because the mailbox may be reachable with only a password and messages may be intercepted or rerouted ([NIST SP 800-63B-4, Sec. 3.1.3.1](https://pages.nist.gov/800-63-4/sp800-63b.html)).
  That is a standard for United States federal systems, cited here as a statement of the risk, not as a rule that binds this project.
- **Recovery.**
  Login and recovery are the same act, so there is no separate recovery flow to build.
  A person who loses the mailbox loses the Member record, and whoever later controls the address gains it.
- **Enumeration.**
  The response to "send me a code" must be the same whether or not the address belongs to a Member ([OWASP Authentication Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/Authentication_Cheat_Sheet.html)).
- **Spam folders and typos** fail silently from the person's point of view, and the site cannot tell the two apart.

## 4. Passkeys (WebAuthn)

### Crates

| Crate | Latest | Released | Licence | Note |
| --- | --- | --- | --- | --- |
| [webauthn-rs](https://crates.io/crates/webauthn-rs) | 0.6.2 | 2026-10-31 | MPL-2.0 | Minimum Rust 1.89; first published 2019; about 4.4M downloads in 90 days |
| [passkey](https://crates.io/crates/passkey) | 0.6.0 | 2026-10-01 | MIT OR Apache-2.0 | 1Password's library; its sub-crates are an authenticator and a client |

- `webauthn-rs` is the "high-level, safe, use-case driven API for WebAuthn Relying Parties (web applications)" and "follows the W3C WebAuthn level 3+ processing standard" ([webauthn-rs README](https://github.com/kanidm/webauthn-rs/blob/master/README.md)).
- "This library has passed a security audit performed by SUSE product security"; the README gives no date ([webauthn-rs README](https://github.com/kanidm/webauthn-rs/blob/master/README.md)).
- "As of v0.6.0, `webauthn-rs` uses RustCrypto for its core cryptographic operations, instead of OpenSSL", so it adds no system library to the container ([webauthn-rs README](https://github.com/kanidm/webauthn-rs/blob/master/README.md)).
- The flow is `start_passkey_registration`, `finish_passkey_registration`, `start_passkey_authentication`, `finish_passkey_authentication` ([webauthn-rs docs](https://docs.rs/webauthn-rs/0.6.2/webauthn_rs/)).
- The challenge state between start and finish "_MUST_ be persisted on the server"; serialising it is off by default behind the `danger-allow-state-serialisation` feature ([webauthn-rs docs](https://docs.rs/webauthn-rs/0.6.2/webauthn_rs/)).
- The repository has an axum tutorial that keeps this state in `tower_sessions` ([tutorial `auth.rs`](https://github.com/kanidm/webauthn-rs/blob/master/tutorial/server/axum/src/auth.rs)).
- Logging in without typing a name first needs the `conditional-ui` feature, and the crate's docs conclude "We don't recommend conditional UI"; their reasons were not read in full ([webauthn-rs docs](https://docs.rs/webauthn-rs/0.6.2/webauthn_rs/)).
- The `passkey` crate's dependencies are an authenticator, a client and shared types, so it is not a relying-party server library ([passkey 0.6.0 dependencies](https://crates.io/api/v1/crates/passkey/0.6.0/dependencies)).
- The frontend also needs browser code to call `navigator.credentials.create()` and `.get()`; no frontend library was researched.

### Operations

- **No provider, no registration, no review, no email, no secret.**
  The API stores one public key per credential.
- **Standard.**
  Web Authentication Level 3 is a W3C Recommendation dated 25 August 2026 ([WebAuthn Level 3](https://www.w3.org/TR/webauthn-3/)).
- **The domain is part of every credential.**
  The RP ID "is a core property of the credential that determines where it can be used", and the authenticator "MUST verify that this RP ID exactly equals the rpId of the credential" ([WebAuthn Level 3, Sec. 5.5](https://www.w3.org/TR/webauthn-3/)).
  Inference: moving the site to another domain invalidates every passkey unless Related Origin Requests are set up, which needs a JSON document "hosted at the webauthn well-known URL for the RP ID" ([WebAuthn Level 3, Sec. 5.11](https://www.w3.org/TR/webauthn-3/)).
  Inference: local development on `localhost` and production each have their own RP ID and their own credentials.
- **Device support** ([passkeys.dev device support](https://passkeys.dev/device-support/)):

| Platform | Synced passkeys | Autofill UI |
| --- | --- | --- |
| Android | 9+ | Chrome 108+, Edge 122+, Firefox 129+ |
| iOS and iPadOS | 16+ | 16.1+ |
| macOS | 13+ | Safari 16.1+, Chrome 108+, Firefox 122+, Edge 122+ |
| Windows | Planned | Chrome 108+, Firefox 122+, Edge 122+ on Windows 11 22H2+ |
| Ubuntu | Browser extensions | not clear from the page |

- The fetched page's table was partly garbled, so the cells above should be rechecked before they are relied on.
  What share of phones in Quito meet these versions was not found.

### Identifier and username prefill

- The identifier is the credential ID, which maps to a user handle the site chose at registration.
  The user handle "MUST NOT contain personally identifying information about the user, such as a username or e-mail address" ([WebAuthn Level 3, Sec. 5.4.3](https://www.w3.org/TR/webauthn-3/)); the `webauthn-rs` example uses a random UUID ([webauthn-rs docs](https://docs.rs/webauthn-rs/0.6.2/webauthn_rs/)).
- A passkey tells the site nothing about the person: no email, no name.
  Nothing can prefill a username, and the site has no way to contact the Member.
- Inference: registration needs a name to label the passkey in the person's passkey manager, so the username would be picked before the passkey is created, which matches the map's "username as the whole profile" but reverses the order of the other two methods.

### What it asks of the person

- Authenticators create and verify passkeys "using the screen lock feature offered by the operating system" ([Google passkeys developer guide](https://developers.google.com/identity/passkeys/developer-guides)).
  The person needs a device with a screen lock set, and a recent enough operating system and browser.
- No email, no code, no other account, and returning is one screen unlock on a device that has the passkey.
- Inference: the word and the system dialog are still unfamiliar to many people, and the Spanish copy has to carry a concept the other two methods do not need; no primary source on passkey familiarity in Ecuador was found.
- The same in-app browser question as Google applies: whether embedded browsers in chat and social apps expose WebAuthn was not verified.

### Pitfalls

- **Recovery is the hard part.**
  A synced passkey is recovered through the person's passkey manager: a passkey manager "serves, stores and syncs passkeys" ([Google passkeys developer guide](https://developers.google.com/identity/passkeys/developer-guides)).
  A person who loses the device and is not syncing, or who changes ecosystem, has nothing left, and with passkeys alone the site holds no email or other handle to verify them by.
- **Google's own advice is not to go passkey-only yet.**
  "We recommend keeping the existing authentication method for the time being", because some people are on incompatible environments and the ecosystem is still maturing; it adds that keeping an old method "is like leaving a hole" ([Google passkeys developer guide](https://developers.google.com/identity/passkeys/developer-guides)).
  Inference: passkeys as the only method conflicts with that advice, and passkeys beside another method mean building two.
- **Phishing.**
  This is the only method here that is phishing-resistant by protocol, because the credential is bound to the RP ID ([NIST SP 800-63B-4, Sec. 3.2.5](https://pages.nist.gov/800-63-4/sp800-63b.html), [WebAuthn Level 3, Sec. 5.5](https://www.w3.org/TR/webauthn-3/)).
- **Known broken hardware.**
  The `webauthn-rs` README lists Windows Hello with older TPMs and the Pixel 3a and Pixel 4 with Chrome as problematic ([webauthn-rs README](https://github.com/kanidm/webauthn-rs/blob/master/README.md)).
- **Shared devices.**
  Inference: a passkey created on a shared or borrowed phone belongs to whoever unlocks that phone.

## 5. Other methods considered

- **Sign in with Apple.**
  The web setup needs a Services ID tied to "an existing primary iOS, macOS, tvOS, or watchOS App ID" ([Apple: configure Sign in with Apple for the web](https://developer.apple.com/help/account/capabilities/configure-sign-in-with-apple-for-the-web/)), and the Apple Developer Program is 99 USD per membership year, with a fee waiver that eligible nonprofits can request ([Apple Developer Program](https://developer.apple.com/programs/whats-included/)).
  It would cover the iOS share that a Google-only login leaves out, and `openidconnect` could serve both; whether Apple's endpoints work with the crate unchanged was not verified.
- **Facebook Login.**
  The `public_profile` and `email` permissions "do not require app review and are automatically granted to all apps using Facebook Login" ([Facebook Login for the web](https://developers.facebook.com/docs/facebook-login/web)).
  The page read documents the JavaScript SDK only; whether Facebook offers standard OpenID Connect for web apps, whether an email is always returned, and whether business verification is needed were not verified.
- **GitHub or GitLab login.**
  Technically the simplest OAuth, but the map rules out a login only developers have as the sole method.
- **SMS or WhatsApp one-time code.**
  It needs a paid messaging provider, and NIST classes codes over the telephone network as restricted and requires that "alternative authenticator types are available" ([NIST SP 800-63B-4, Sec. 3.1.3.3](https://pages.nist.gov/800-63-4/sp800-63b.html)).
  Providers and prices for Ecuador were not researched.

## 6. Side by side

| | Google (OpenID Connect) | Emailed link or code | Passkeys |
| --- | --- | --- | --- |
| Main crate | `openidconnect` 4.1.0 (MIT), or `jsonwebtoken` 12.0.0 with the Google button | none for the flow; `reqwest` 0.13.5 to a provider API | `webauthn-rs` 0.6.2 (MPL-2.0) |
| New outbound dependency | HTTPS to Google | HTTPS to an email provider | none |
| Third party at runtime | Google | an email delivery service | none (the person's passkey manager) |
| Setup outside the code | Cloud project, consent screen, brand verification, privacy policy | provider account, sending domain, SPF, DKIM, DMARC | none |
| Secrets | client ID and secret (code flow) | provider API key | none |
| Running cost | none found | free up to 100 a day on Resend, then $20 per month | none |
| Identifier | issuer and `sub`, stable | email address, can change hands | credential ID and a random user handle |
| Username prefill | sometimes, from `given_name` or email | from the email's local part | nothing |
| Contact channel for the Member | email, if stored | email | none |
| Asks of the person | a Google Account | a mailbox at hand, every login | a device with a screen lock and a recent OS |
| Phishing | nothing of the site's to phish | not phishing-resistant | phishing-resistant |
| Loses access when | the Google Account is lost | the mailbox is lost | the device is lost without sync |
| Sharpest pitfall | in-app browsers are refused; iOS people without Google | scanners, spam folders, quota abuse | recovery, and Google's advice against passkey-only |

## 7. Not verified

- Transitive licences of the crates above were not run through `cargo deny`, and `reqwest` 0.13's default TLS backend and its licences were not checked.
- Section 5.7 of OpenID Connect Core (claim stability) could not be retrieved; the `sub` definition in Section 2 is quoted instead.
- The Google Cloud verification help page at `support.google.com/cloud/answer/13464321` could not be read; the brand verification and app audience pages are cited instead.
- Whether Google login itself has any charge, and Brevo's free tier.
- Whether embedded browsers in the chat and social apps used in Quito block Google login or WebAuthn in practice.
- Google Account, email and passkey-capable device ownership among people in Quito; only StatCounter's operating system share was found.
- The passkeys.dev table cells, which were garbled when fetched.
- Facebook's OpenID Connect support and review requirements, and Apple endpoint compatibility with `openidconnect`.
- Nothing was compiled or run for this note.
