# Members log in with an emailed one-time code

A **Member** logs in by typing an email address and then a 6-digit code the Rust API emails to it through Amazon SES; there is no Google login, no passkey and no password in v1.
The audience is people in Quito with a need, not developers, and an emailed code is the only method nobody in it is locked out of: it needs no Google Account and works inside the in-app browsers of social apps, where Google refuses to log anyone in.
Login stays in the Rust API, so this does not reopen [ADR 0001](0001-nextjs-as-thin-ssr-frontend.md); an email sender only carries the message and is not the "third-party auth SaaS" the project rules out.

## Considered Options

- **Google through OpenID Connect**: one tap and the least to build, but it shuts out people without a Google Account and fails in embedded in-app browsers, and it needs Google brand verification.
- **Passkeys**: phishing-resistant and need nothing external, but they are unfamiliar to this audience and leave no recovery path.
- **Google and an emailed code together**: covers everyone with the best path for each, at about twice the build, against the aim of one simple login.
- **A magic link instead of a code**: one tap, but mail scanners can consume a single-use link before the person taps it, and the link may open in another browser from the one they started in.
- **Resend instead of SES**: a generous free tier and a Rust SDK, but a daily cap of 100 emails; SES has no such cap and is managed by Terraform alongside the rest of production.

## Consequences

- A **Login** is separate from the Member and unique by `(issuer, subject)`; for email the subject is the address trimmed and lowercased, with no provider-specific alias folding.
  A returning Member is recognised by their Login, never by their username, so Google can be added later as a second Login without migrating any Member.
- Each Member has one Login in v1.
- A code lasts 10 minutes, is single use, is void after 5 wrong tries or when the same browser requests a new one, and is stored only as a hash; it can only be checked from the browser that requested it ([ADR 0015](0015-login-limits-are-counted-in-postgres-and-bound-to-the-browser.md)).
- Signing up and logging in are one flow: an unknown address goes on to pick a username, and the response to "send me a code" never reveals whether an address belongs to a Member.
- An attempt, from "send me a code" until a Member exists, is a row in a table we own, keyed by the SHA-256 hash of a random token that a short-lived `__Host-` cookie of its own carries, the pattern ADR 0011 uses for sessions; a signed stateless cookie was rejected because it needs a new secret, cannot be revoked and still needs server-side tries.
  The row holds only the address, the code hash, the tries left and the expiries, so a code can be redeemed only in the browser that asked for it.
  Once the code is verified for an address with no Member, the row is a **Pending login**: it lasts one hour absolute, is deleted when the Member is created, on "Cancelar" and by the hourly cleanup, and is held before consent, which is why it is short.
  A browser asking for a new code replaces its own attempt; other browsers keep theirs, and the first to create the Member wins, so the other is logged in as that Member when it submits.
- The address is stored in plain text and used only to log in; nothing else in v1 emails a Member.
- A Member who loses their mailbox loses their Member, and whoever later controls the address gains it; this is accepted for v1, with a maintainer relinking by hand if it is ever needed.
- The send-code endpoint is unauthenticated by nature, so rate limits ship with it: abuse would spend money and damage the sending reputation of the AWS account. [ADR 0015](0015-login-limits-are-counted-in-postgres-and-bound-to-the-browser.md) sets them.
- Sevalla blocks outbound SMTP, so mail goes through SES's HTTP API behind a port in the `domain` crate, and Terraform must set SES up without touching any other SES configuration in the account.
