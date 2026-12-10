# Login limits are counted in Postgres and bound to the browser

Sending a **Login code** is an unauthenticated endpoint that spends money and the sending reputation of the AWS account, so it is capped per address, per client and across the whole site, and those caps must not become a way to stop someone else logging in.
So a Login code can only be checked from the browser that requested it, and the caps are counted in Postgres from the rows of sent Login codes, never in the memory of the Rust process.
The design is resolved in [issue #113](https://github.com/redplanettribe/problem_repo/issues/113).

## Considered Options

- **Checking a code by address and code from any browser**: simpler, but a stranger could spend a Member's 5 wrong tries, or void their code by requesting a new one, and so keep them from logging in, which is the lockout OWASP warns against.
- **Counters in the Rust process's memory**: no queries, but every deploy and crash resets them, so an attacker only has to wait for one, and they stop being shared once frontend and backend split ([ADR 0003](0003-nextjs-fronts-rust-in-one-container.md)).
- **A CAPTCHA such as Turnstile or hCaptcha**: stops scripted sends, but puts a third-party service on the login path, which the project rules out; it is the first thing to reconsider if the site-wide cap is ever reached.
- **The client address from `X-Forwarded-For`**: Cloudflare appends to whatever the visitor sends, so its left-hand entries are forgeable, and finding the right entry depends on Sevalla's hops.

## Consequences

- "Send me a code" sets a short-lived `__Host-` cookie naming this pending login, and the check accepts a code only with it; a new request voids only the earlier codes of the same browser, so codes requested elsewhere for the same address stay valid until they expire.
- An address, the trimmed and lowercased Login subject, can be sent a code at most once a minute, 5 times an hour and 10 times a day.
- A client can be sent at most 20 codes an hour and 50 a day; it is identified by `CF-Connecting-IP`, trusted only when the socket peer is loopback, falling back to the socket peer when the header is absent, and grouped by /64 for IPv6. This replaces the `X-Forwarded-For` trusted-proxy list [ADR 0003](0003-nextjs-fronts-rust-in-one-container.md) first described; a forged header still meets the per-address and site-wide caps.
- The whole site sends at most 300 codes an hour and 1,000 a day, and reaching that logs a warning; until the window rolls over nobody can log in, while Members already logged in keep their sessions.
- The limits are constants in code, not environment variables.
- A request over any cap sends nothing and answers `429` with `Retry-After`; caps apply the same to every address, so the answer never reveals whether one belongs to a Member.
  Amended 2026-12-10: a request over a cap still sends nothing, but it answers `303` back to `/entrar`, like every other outcome of the form, and not `429` with `Retry-After`.
  The form is a plain HTML one that works without JavaScript, so a browser would show the person a raw `429`, and Next.js cannot render in its place ([ADR 0001](0001-nextjs-as-thin-ssr-frontend.md)).
  The `Location` names the outcome in its query string, and the page picks the Spanish copy: `error=limite&minutos=N` for an address or client cap, with the whole minutes to wait, rounded up, and `error=cerrado` for the site-wide cap.
  When the site-wide cap and a cap on the address or the client are both reached, the site-wide one is answered, since waiting the other out would not help.
  A code the sender could not take answers `error=cerrado` too; it still counts against the caps, and the code the browser already had keeps working.
- With 5 tries per code and 10 codes a day per address, a guesser gets about 50 tries a day against a million codes.
- Rows of sent Login codes are kept for 24 hours after use so they can be counted, and the hourly cleanup task of ADR 0011 deletes older ones.
- The site shows, in Spanish: "Pediste demasiados códigos. Inténtalo de nuevo en N minutos." for an address or client cap; "No podemos enviar códigos en este momento. Inténtalo más tarde." for the site-wide cap; "Ese código ya no sirve. Pide uno nuevo." for a code that is expired or has had 5 wrong tries.
  Amended 2026-12-10: the same message shows to a browser whose login cookie names a login attempt that no longer exists, because its code was used or the cleanup deleted it once expired.
  That browser is the one that asked, so it is not told the code was asked for from another browser; that message is only for a browser that carries no login cookie.
