# Research: sessions across the Rust API and Next.js

Ticket: [#104](https://github.com/redplanettribe/problem_repo/issues/104), part of the map [#102](https://github.com/redplanettribe/problem_repo/issues/102).
Researched on 2026-12-09.
Crate versions, dates and licences come from the crates.io API (`https://crates.io/api/v1/crates/<name>`) on that day, and repository activity from the GitHub API (`pushed_at`, `archived`).
The Next.js facts come from the documentation at nextjs.org, which describes the `latest` release, and from the source at the `v16.5.1` tag; `frontend/package.json` pins `next` 16.5.1, which is `latest` on npm (published 2026-12-07, [npm registry](https://registry.npmjs.org/next)).

This file reports facts and trade-offs.
It does not choose a design; the grilling ticket that #104 blocks does.

Fixed constraints from the map: the Rust API issues and checks the session, Next.js has no Route Handlers and no Server Functions ([ADR 0001](../adr/0001-nextjs-as-thin-ssr-frontend.md)), and the browser reaches the API at same-origin `/api` through a Next.js rewrite ([ADR 0003](../adr/0003-nextjs-fronts-rust-in-one-container.md)).
The logged-in person is a **Member**.

## 1. What the code does today

- The browser reaches Rust only through one rewrite: `/api/:path*` goes to `${apiInternalUrl}/api/:path*` (`frontend/next.config.ts:16-20`).
- `apiInternalUrl` is `API_INTERNAL_URL`, or `http://127.0.0.1:8081` when unset (`frontend/lib/api-internal-url.ts:4-5`); the production image sets both `API_BIND_ADDR=127.0.0.1:8081` and `API_INTERNAL_URL=http://127.0.0.1:8081` (`Dockerfile:101-102`), and Compose points the frontend at `http://backend:8081` (`compose.yaml:76`).
- The entrypoint starts `backend serve` and `node server.js` side by side; Node owns the public port (`docker/entrypoint.sh:50-53`).
- `frontend/proxy.ts` runs for every request except static assets, `/api/*` included (`frontend/proxy.ts:29-31`).
  It copies the incoming request headers, adds `x-request-id`, and passes them on with `NextResponse.next({ request: { headers } })` (`frontend/proxy.ts:12-25`).
  It does not read or write cookies.
- Server Components call Rust through one `openapi-fetch` client whose `baseUrl` is `apiInternalUrl` (`frontend/lib/api/client.ts:13`).
  Its `onRequest` middleware reads the request being rendered with `headers()` and forwards `x-request-id` (`frontend/lib/api/client.ts:32-38`, `frontend/lib/request-context.ts:7-13`).
  It forwards no other header, so Rust never sees the browser's `Cookie` header on a server-side call.
- The only API call is `listProblems()`, made with `cache: "no-store"` (`frontend/lib/api/problems.ts:61-63`).
- Every page already renders per request: the root layout exports `dynamic = "force-dynamic"` (`frontend/app/layout.tsx:11-13`).
- No Client Component calls the API yet: the four `"use client"` files are the error pages and the request id display (`frontend/app/error.tsx`, `global-error.tsx`, `_components/server-error-page.tsx`, `_components/request-id.tsx`).
  The existing client module cannot be imported in the browser as it stands, because its base URL is the internal one and it imports `next/headers` and the server logger (`frontend/lib/api/client.ts:3-7`).
- The Rust router has `GET` routes only, no cookie, session or auth layer, and no CORS layer (`backend/crates/api/src/app.rs:36-57`).
- `AppError` has no unauthorized or forbidden variant (`backend/crates/api/src/http/error.rs:15-26`).
- The OpenAPI document is OpenAPI 3.1.0 with no `security` or `securitySchemes` (`backend/openapi.json:2`), and `ApiDoc` declares only `info` (`backend/crates/api/src/app.rs:24-30`).
- Rust sees Node as its TCP peer and already treats forwarded headers as trusted only from configured proxies (`backend/crates/api/src/http/client_ip.rs`, ADR 0003).
- The licence allowlist for crates includes MIT and Apache-2.0 (`backend/deny.toml:17-19`).

## 2. Reading the cookie in a Server Component and forwarding it

- `cookies()` from `next/headers` is async and reads the incoming request's cookies in a Server Component ([Next.js `cookies`](https://nextjs.org/docs/app/api-reference/functions/cookies)).
- A Server Component cannot set or delete a cookie: "HTTP does not allow setting cookies after streaming starts", so `.set` and `.delete` work only in a Server Function or a Route Handler ([Next.js `cookies`](https://nextjs.org/docs/app/api-reference/functions/cookies)).
  ADR 0001 rules both out, so nothing in the render path can write a cookie to the browser.
- `cookies()` is a Request-time API, and without Cache Components it "opts the route into dynamic rendering" ([Next.js `cookies`](https://nextjs.org/docs/app/api-reference/functions/cookies)).
  The site is already `force-dynamic` and already calls `headers()` on every API call, so reading the cookie changes nothing about how pages render.
- A server-side `fetch` is not cached by default, but `cache: 'force-cache'` caches any request, "including `POST` and requests that send `authorization` or `cookie` headers" ([Next.js `fetch`](https://nextjs.org/docs/app/api-reference/functions/fetch)).
  A call that carries a Member's cookie must therefore never opt into `force-cache`; the existing call passes `no-store`.
- Next.js advises: "Send the backend only the headers and credentials it needs. Copying every incoming header also forwards the user's `Cookie` and `Authorization` values" ([Next.js backend for frontend](https://nextjs.org/docs/app/guides/backend-for-frontend)).
  Forwarding one named cookie rather than the whole `Cookie` header follows that advice.
- The `openapi-fetch` middleware can set a request header in `onRequest` ([openapi-fetch API](https://openapi-ts.dev/openapi-fetch/api)), which is how `x-request-id` is forwarded today, so the cookie can travel the same way.
- Next.js recommends centralising the session check in one function wrapped in React `cache`, so that it runs once per render pass, and warns that layouts "don't re-render on navigation, meaning the user session won't be checked on every route change" ([Next.js authentication guide](https://nextjs.org/docs/app/guides/authentication)).
  The same guide says a top-level `await` on `cookies()` in a layout holds back the first streamed chunk, and suggests moving it into a nested component under `<Suspense>` when only part of the shell needs the session.
- `redirect()` works in a Server Component; it answers 307, or inserts a meta tag when the response is already streaming ([Next.js `redirect`](https://nextjs.org/docs/app/api-reference/functions/redirect)).
  That is the available way to send a visitor to a login page when Rust answers 401 during a render.
- The guide's "optimistic check" in `proxy.ts` reads the cookie without calling the database ([Next.js authentication guide](https://nextjs.org/docs/app/guides/authentication)).
  With an opaque session id, or a cookie only Rust can decrypt, `proxy.ts` can see that a cookie exists but cannot tell whether it is valid.

Consequence of the two facts above (a Server Component can read but not write cookies, and Rust owns the session): any `Set-Cookie` that Rust returns on a call made during rendering is lost.
Rotating the session id, extending the cookie's lifetime, or removing a dead cookie can only reach the browser on a request the browser itself makes to `/api`.

## 3. Setting a cookie on the browser through the rewrite

- The documentation says rewrites "act as a URL proxy" and may target an external URL, but says nothing about cookies or `Set-Cookie` ([Next.js `rewrites`](https://nextjs.org/docs/app/api-reference/config/next-config-js/rewrites)).
  The behaviour below is read from the source, not from the documentation.
- A rewrite to an absolute URL is served by `proxyRequest`, which builds an `httpxy` `ProxyServer` with `changeOrigin: true`, `ignorePath: true`, a 30 second `proxyTimeout`, and an added `x-forwarded-host` header carrying the original `Host` ([next.js `proxy-request.ts` at v16.5.1](https://github.com/vercel/next.js/blob/v16.5.1/packages/next/src/server/lib/router-utils/proxy-request.ts)).
  Next.js 16.5.1 bundles `httpxy` 0.5.5 ([next.js `package.json` at v16.5.1](https://github.com/vercel/next.js/blob/v16.5.1/packages/next/package.json)).
- It sets none of `cookieDomainRewrite`, `cookiePathRewrite`, `hostRewrite`, `autoRewrite`, `protocolRewrite` or `followRedirects`.
  In `httpxy`, response headers are copied to the client unchanged unless one of the cookie rewrite options is set, and a `Location` header is rewritten only when one of the host or protocol rewrite options is set ([httpxy `web-outgoing.ts`](https://github.com/unjs/httpxy/blob/main/src/middleware/web-outgoing.ts)).
- So, by the source: the browser's `Cookie` header reaches Rust, and Rust's status, `Set-Cookie` and `Location` reach the browser as Rust wrote them.
- **Top-level navigation or form post to `/api/...`**: a 303 from Rust with `Set-Cookie` and `Location` is relayed, not followed by Node.
  Because of `changeOrigin: true`, Rust sees `Host: 127.0.0.1:8081`, so a `Location` built from the `Host` header would point at the internal address; a relative `Location`, or one built from a configured public origin, avoids that.
- **`fetch` from a Client Component to `/api/...`**: the request is same-origin, and `credentials` defaults to `same-origin`, which both sends cookies and honours `Set-Cookie` ([MDN `RequestInit`](https://developer.mozilla.org/en-US/docs/Web/API/RequestInit)).
  JavaScript cannot read the `Set-Cookie` header itself, since it is a forbidden response header name ([MDN `Set-Cookie`](https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/Set-Cookie)).
  `fetch` follows a redirect by default ([MDN `RequestInit`](https://developer.mozilla.org/en-US/docs/Web/API/RequestInit)).
- No CORS configuration is involved in either case, because the browser never talks to another origin; this also holds after the split described in ADR 0003, since the browser keeps calling same-origin `/api`.
- `proxy.ts` runs before the rewrite ([Next.js `rewrites`](https://nextjs.org/docs/app/api-reference/config/next-config-js/rewrites), order of checks), and when it runs Next.js buffers the request body in memory and truncates it above 10 MB ([Next.js backend for frontend](https://nextjs.org/docs/app/guides/backend-for-frontend)).
- After a `fetch`-based login or logout, the server-rendered parts of the page still show the previous state until they are rendered again; a top-level navigation (form post, then 303) renders the next page with the new cookie.
  This follows from layouts not re-rendering on client navigation ([Next.js authentication guide](https://nextjs.org/docs/app/guides/authentication)).

## 4. Server-side sessions in Postgres or stateless cookies

### The crates

| Crate | Latest | Released | Licence | Role |
| --- | --- | --- | --- | --- |
| [tower-sessions](https://github.com/maxcountryman/tower-sessions) | 0.15.0 | 2026-02-01 | MIT | Session middleware; the cookie holds an id, the data lives in a store |
| [tower-sessions-sqlx-store](https://github.com/maxcountryman/tower-sessions-stores) | 0.16.0 | 2026-11-11 | MIT | Postgres, SQLite and MySQL stores for tower-sessions |
| [axum-login](https://github.com/maxcountryman/axum-login) | 0.19.0 | 2026-11-21 | MIT | Authentication layer on top of tower-sessions |
| [axum-extra](https://github.com/tokio-rs/axum) | 0.12.6 | 2026-04-14 | MIT | `CookieJar`, `SignedCookieJar`, `PrivateCookieJar` extractors |
| [cookie](https://github.com/rwf2/cookie-rs) | 0.18.3 (0.19.0-rc.0 exists) | 2026-11-23 | MIT OR Apache-2.0 | Cookie parsing, signing and encryption under both of the above |
| [tower-cookies](https://github.com/imbolc/tower-cookies) | 0.11.0 | 2025-01-01 | MIT | Cookie middleware that tower-sessions depends on |
| [tower-sessions-cookie-store](https://github.com/benwilber/tower-sessions-cookie-store) | 0.5.2 | 2025-12-18 | MIT | Third-party stateless store for tower-sessions |

- All of these licences are on the repository's allowlist (`backend/deny.toml:17-19`).
- Compatibility with what the backend pins (axum 0.8.9, sqlx 0.9.1): tower-sessions-sqlx-store 0.16.0 requires `sqlx ^0.9.0` and `tower-sessions-core ^0.15.0`; tower-sessions-core's axum integration requires `axum-core ^0.5.0`; axum-extra 0.12.6 requires `axum ^0.8.9` and `cookie ^0.18.0` ([crates.io dependency API](https://crates.io/api/v1/crates/tower-sessions-sqlx-store/0.16.0/dependencies), [axum-extra](https://crates.io/api/v1/crates/axum-extra/0.12.6/dependencies), [tower-sessions-core](https://crates.io/api/v1/crates/tower-sessions-core/0.15.0/dependencies)).
- Maturity signals: tower-sessions was first published in 2023-09, its repository was last pushed on 2026-10-26 and the stores repository on 2026-11-21; neither is archived; both are 0.x and have one principal maintainer ([GitHub API](https://api.github.com/repos/maxcountryman/tower-sessions)).
  axum-extra lives in the tokio-rs/axum repository, pushed on 2026-12-08.
  Downloads over the last 90 days: tower-sessions about 1.7M, tower-sessions-sqlx-store about 248k, axum-extra about 18M (crates.io).
- tower-sessions-cookie-store 0.5.2 requires `tower-sessions-core ^0.14.0`, so it does not match tower-sessions 0.15.0; it has about 17k recent downloads and its repository was last pushed on 2026-02-20 ([crates.io dependency API](https://crates.io/api/v1/crates/tower-sessions-cookie-store/0.5.2/dependencies)).
  The maintained stateless route is therefore axum-extra's jars, not a tower-sessions store.

### Server-side sessions with tower-sessions and its Postgres store

- "Cookies hold a pointer to the session in the form of an ID", and the record (id, expiry, data) is kept in the store ([tower-sessions docs](https://docs.rs/tower-sessions/0.15.0/tower_sessions/)).
- The id is a random 128-bit value (`pub struct Id(pub i128)`, [tower-sessions-core `session.rs`](https://github.com/maxcountryman/tower-sessions/blob/v0.15.0/tower-sessions-core/src/session.rs)), above the 64 bits of entropy OWASP requires ([OWASP Session Management Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/Session_Management_Cheat_Sheet.html)).
- Cookie defaults: name `id`, `HttpOnly` true, `SameSite=Strict`, `Secure` true, path `/`, no `Domain`, no expiry ([`SessionManagerLayer`](https://docs.rs/tower-sessions/0.15.0/tower_sessions/service/struct.SessionManagerLayer.html)).
  With no expiry the cookie is a browser-session cookie and the stored record expires after two weeks ([tower-sessions docs](https://docs.rs/tower-sessions/0.15.0/tower_sessions/)).
- Expiry is one of `OnSessionEnd`, `OnInactivity(duration)` or `AtDateTime`; for `OnInactivity`, "reading a session is not considered activity" and expiry is computed from the last modification ([`Expiry`](https://docs.rs/tower-sessions/0.15.0/tower_sessions/enum.Expiry.html)).
- The session is loaded from the store only when a handler uses it ([tower-sessions docs](https://docs.rs/tower-sessions/0.15.0/tower_sessions/)), so anonymous requests and handlers that ignore the session cost no query.
- The middleware writes `Set-Cookie` only when the session was modified, or on every request with `with_always_save(true)`, and sends a removal cookie when the session is empty ([tower-sessions `service.rs`](https://github.com/maxcountryman/tower-sessions/blob/v0.15.0/src/service.rs)).
  Section 2's consequence applies: such a header is lost when the request came from a Server Component.
- Logout and revocation: `flush` clears the data and deletes the record from the store; `delete` deletes the record; `cycle_id` gives the session a new id and "helps prevent session fixation attacks" ([`Session`](https://docs.rs/tower-sessions/0.15.0/tower_sessions/struct.Session.html)).
  Deleting the row revokes the session at once, on every device that held that id.
- `PostgresStore::new(pool)` takes the existing `PgPool`; `migrate()` runs `create schema if not exists "tower_sessions"` and creates a `session` table with `id text primary key`, `data bytea`, `expiry_date timestamptz`; both names can be changed ([`postgres_store.rs`](https://github.com/maxcountryman/tower-sessions-stores/blob/main/sqlx-store/src/postgres_store.rs)).
  `data` is the whole session encoded with MessagePack (the crate depends on `rmp-serde`), so the table has no column naming the Member.
  Listing or deleting all sessions of one Member is therefore not a plain SQL query on that table.
- The store's schema is created by the crate at run time, outside `backend/migrations/` and the `.sqlx/` offline data that [ADR 0007](../adr/0007-migrations-run-as-a-pre-deploy-job-with-expand-contract.md) and `just check` govern.
- Expired rows stay until deleted: the store implements `ExpiredDeletion`, and `continuously_delete_expired` runs that on an interval in a task ([tower-sessions docs](https://docs.rs/tower-sessions/0.15.0/tower_sessions/), [`postgres_store.rs`](https://github.com/maxcountryman/tower-sessions-stores/blob/main/sqlx-store/src/postgres_store.rs)).
  Loading already ignores rows whose `expiry_date` has passed.
- "It is not safe to access and mutate session state concurrently", because a second request can load the session before the first has saved it ([tower-sessions docs](https://docs.rs/tower-sessions/0.15.0/tower_sessions/)).
- The optional `signed` and `private` features sign or encrypt the cookie that carries the id ([tower-sessions docs](https://docs.rs/tower-sessions/0.15.0/tower_sessions/)); they need a key, and the id alone carries no data.
- axum-login adds identification, authentication and authorization on top of tower-sessions through the `AuthUser`, `AuthnBackend` and `AuthzBackend` traits; `session_auth_hash` invalidates existing sessions when the value it hashes changes ([axum-login docs](https://docs.rs/axum-login/0.19.0/axum_login/)).
  Its examples are built around credentials checked by the backend; the map rules out stored passwords.

### Stateless cookies with axum-extra

- `CookieJar` is a plain extractor; `SignedCookieJar` (feature `cookie-signed`) and `PrivateCookieJar` (feature `cookie-private`) sign or encrypt cookies with a `Key` taken from application state through `FromRef` ([axum-extra `cookie` module](https://docs.rs/axum-extra/0.12.6/axum_extra/extract/cookie/index.html), [`PrivateCookieJar`](https://docs.rs/axum-extra/0.12.6/axum_extra/extract/cookie/struct.PrivateCookieJar.html)).
- The jar "must be returned from the handler as part of the response for the changes to be propagated", and a cookie that fails verification or decryption is not returned by `get` ([`PrivateCookieJar`](https://docs.rs/axum-extra/0.12.6/axum_extra/extract/cookie/struct.PrivateCookieJar.html)).
- Signed cookies use HMAC-SHA256 and stay readable; private cookies use AES-256-GCM ([cookie-rs `signed.rs`](https://github.com/rwf2/cookie-rs/blob/0.18.1/src/secure/signed.rs), [cookie-rs `private.rs`](https://github.com/rwf2/cookie-rs/blob/0.18.1/src/secure/private.rs)).
- `Key::from` needs at least 64 bytes and `Key::derive_from` at least 32, and both panic on a shorter key ([`cookie::Key`](https://docs.rs/cookie/0.18.3/cookie/struct.Key.html)).
  This is a new production secret, which ADR 0007's rule for environment variables covers, and changing it invalidates every existing cookie.
- The jars give cookie handling only: expiry inside the payload, rotation and any server-side check are application code.
- Logout can only tell the browser to drop the cookie.
  OWASP: "deleting a cookie alone does not invalidate a stolen copy of the session ID", "the web application must invalidate the session at least on server side", and timeouts "must be enforced server-side" ([OWASP Session Management Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/Session_Management_Cheat_Sheet.html)).
- On self-contained tokens OWASP says "you will need a solution for managing session invalidation", that with a denylist "user sessions won't be completely stateless anymore", and that reuse "can be mitigated by using short expiration time"; it suggests considering "a plain session system" when sessions are the goal ([OWASP JSON Web Token Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/JSON_Web_Token_Cheat_Sheet.html)).
- OWASP also says the session id's "value must never include sensitive information" and that its meaning "must be stored on the server side" ([OWASP Session Management Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/Session_Management_Cheat_Sheet.html)).

### Side by side

| | Server-side session in Postgres | Stateless signed or encrypted cookie |
| --- | --- | --- |
| What the cookie holds | A random id | The session data itself |
| Cost per authenticated request | One query (only when the handler reads the session) | No query |
| Logout | Row deleted; the id is dead everywhere | Cookie removed in that browser; a copy stays valid until it expires |
| Revoking one Member or one device | Delete rows (needs a way to find them by Member) | Needs a server-side denylist, or waiting for expiry |
| Expiry enforced by | The stored record | The payload, checked by application code |
| New infrastructure | A table and a cleanup task | A secret key in production configuration |
| Schema ownership | tower-sessions creates its own schema at run time, or the project writes the table itself | None |
| Data that changes (for example the username) | Read fresh from the database | Stale until the cookie is reissued |
| Fit with OWASP's guidance | Matches it directly | Needs extra work for invalidation |

A third shape exists between the two crates: a `sessions` table written as an ordinary migration with a Member column, a random id in a plain `CookieJar` cookie, and the lookup written as a normal query.
It trades tower-sessions' ready-made middleware for a table that follows the project's own migration rules and can be queried by Member.

## 5. Cookie attributes and CSRF for a same-origin API

### Attributes

- `HttpOnly` is "mandatory to prevent session ID stealing through XSS attacks" ([OWASP Session Management Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/Session_Management_Cheat_Sheet.html)); an `HttpOnly` cookie is still sent on `fetch` requests ([MDN `Set-Cookie`](https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/Set-Cookie)).
  The Server Component reads it from the request on the server, so nothing in the browser needs to read it.
- `Secure` restricts the cookie to `https:`, "except on localhost" ([MDN `Set-Cookie`](https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/Set-Cookie)), which matters for the Compose stack on `http://localhost`.
- "Session cookies must explicitly set SameSite=Strict (preferred) or SameSite=Lax" ([OWASP Session Management Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/Session_Management_Cheat_Sheet.html)).
  `Strict` sends the cookie only on same-site requests; `Lax` also sends it on cross-site top-level navigations that use a safe method ([MDN `Set-Cookie`](https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/Set-Cookie)).
  With `Strict`, a Member who arrives by a link from another site or from an email gets that first page rendered without the cookie, so the server renders it as logged out; with `Lax` the cookie is sent.
- A response to a cross-site top-level navigation can still set a cookie with any `SameSite` value ([RFC 6265bis draft 22, section 5.7](https://www.ietf.org/archive/id/draft-ietf-httpbis-rfc6265bis-22.html)), which matters if login ends on a link or redirect coming from outside the site.
- OWASP recommends not setting `Domain` on a session cookie, and a `Path` "as restrictive as possible" ([OWASP Session Management Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/Session_Management_Cheat_Sheet.html)).
  Without `Domain` the cookie is host-only ([MDN `Set-Cookie`](https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/Set-Cookie)).
  The cookie must reach both page requests (for rendering) and `/api`, so `Path=/api` would hide it from Server Components.
- A `__Host-` name requires `Secure`, no `Domain` and `Path=/`, and is "recommended for session IDs" ([MDN `Set-Cookie`](https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/Set-Cookie), [OWASP Session Management Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/Session_Management_Cheat_Sheet.html)).
  tower-sessions' defaults already meet those three conditions, and the name is set with `with_name`.
- OWASP recommends a generic cookie name such as `id`, non-persistent cookies where login need not outlive the browser session, and both an idle and an absolute timeout ([OWASP Session Management Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/Session_Management_Cheat_Sheet.html)).
- "The session ID must be renewed or regenerated by the web application after any privilege level change", login being the common case ([OWASP Session Management Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/Session_Management_Cheat_Sheet.html)).
- RFC 6265bis is still a draft (draft 22, in the RFC Editor queue), not a published RFC ([IETF datatracker](https://datatracker.ietf.org/doc/draft-ietf-httpbis-rfc6265bis/)).

### CSRF

- OWASP's principles: do not use `GET` for state changes; stateful software should use the synchronizer token pattern; stateless software should use double submit cookies; and XSS "can defeat all CSRF mitigation techniques" ([OWASP CSRF Prevention Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/Cross-Site_Request_Forgery_Prevention_Cheat_Sheet.html)).
- "`SameSite` is useful as a defense-in-depth control but it does not replace a proper CSRF defense in most deployments"; it is "scoped to the registrable domain, not the origin", and `Lax` does not protect a state change reachable by `GET` ([OWASP CSRF Prevention Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/Cross-Site_Request_Forgery_Prevention_Cheat_Sheet.html)).
  The two-minute window in which a cross-site top-level `POST` still carries the cookie applies only to cookies that did not set `SameSite` explicitly ([RFC 6265bis draft 22, section 5.6.7.2](https://www.ietf.org/archive/id/draft-ietf-httpbis-rfc6265bis-22.html)).
- Fetch Metadata: "`Sec-Fetch-Site` is the most useful Fetch Metadata header for blocking CSRF-like cross-origin requests", with a mandatory fallback to `Origin` and `Referer` checks ([OWASP CSRF Prevention Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/Cross-Site_Request_Forgery_Prevention_Cheat_Sheet.html)).
  A check on `Sec-Fetch-Site` needs no knowledge of the site's public origin.
- An `Origin` check needs the target origin, and OWASP notes the server often sits behind proxies: "Use the X-Forwarded-Host header value only from trusted proxies" ([OWASP CSRF Prevention Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/Cross-Site_Request_Forgery_Prevention_Cheat_Sheet.html)).
  Here Rust sees `Host: 127.0.0.1:8081` and the browser-facing host in `x-forwarded-host` (section 3), or it can be told the public origin by configuration.
- A custom request header is "particularly well suited for AJAX or API endpoints" ([OWASP CSRF Prevention Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/Cross-Site_Request_Forgery_Prevention_Cheat_Sheet.html)); it cannot protect a plain HTML form post, which sends no custom header.
- Token patterns (synchronizer, signed double submit) need the token in the page; a Server Component can render one it fetched from Rust, but cannot set the cookie that a double submit pairs it with (section 2).
- Login itself needs protection: "CSRF vulnerabilities can still occur on login forms where the user is not authenticated" ([OWASP CSRF Prevention Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/Cross-Site_Request_Forgery_Prevention_Cheat_Sheet.html)).
- Calls that Server Components make to Rust come from Node, not from a browser, so they carry no `Origin` or `Sec-Fetch-Site` header unless the code adds one.
  Today they are all `GET`, and ADR 0001 leaves no way for Next.js to make a write on a Member's behalf, so every state-changing request comes straight from a browser through the rewrite.
- tower-sessions has no CSRF feature; `axum_csrf` 0.12.0 (MIT, 2026-10-22) exists as a separate crate (crates.io); its API was not reviewed.

## 6. Describing authenticated routes in OpenAPI with utoipa

- OpenAPI 3.1 lets an operation declare `security`, which "overrides any declared top-level security"; "to make security optional, an empty security requirement (`{}`) can be included in the array" ([OpenAPI 3.1.0](https://spec.openapis.org/oas/v3.1.0.html)).
- utoipa models a cookie-borne credential as `SecurityScheme::ApiKey(ApiKey::Cookie(..))`: "Create api key which is placed in cookie value" ([`SecurityScheme`](https://docs.rs/utoipa/6.0.0/utoipa/openapi/security/enum.SecurityScheme.html), [`ApiKey`](https://docs.rs/utoipa/6.0.0/utoipa/openapi/security/enum.ApiKey.html)).
- A scheme is registered at run time through a type implementing `Modify`, listed in `#[openapi(modifiers(...))]`; the documented example adds a bearer scheme with `ComponentsBuilder::security_scheme` ([`Modify`](https://docs.rs/utoipa/6.0.0/utoipa/trait.Modify.html), [`OpenApi` derive](https://docs.rs/utoipa/6.0.0/utoipa/derive.OpenApi.html)).
- A handler declares its requirement with `security(("name" = []))` in `#[utoipa::path]`; the name "must match to name of existing `SecurityScheme`", and an empty `()` entry makes it optional ([`utoipa::path`](https://docs.rs/utoipa/6.0.0/utoipa/attr.path.html)).
  `#[openapi(security(...))]` sets requirements "global to all operations" ([`OpenApi` derive](https://docs.rs/utoipa/6.0.0/utoipa/derive.OpenApi.html)).
- `#[utoipa::path]` also accepts a parameter located `in` `Cookie`, and response `headers(...)` ([`utoipa::path`](https://docs.rs/utoipa/6.0.0/utoipa/attr.path.html)).
  The generated TypeScript gives every operation a `parameters.cookie` slot, `never` today (`frontend/lib/api-types.ts:204-207`), so a cookie declared as a parameter would become part of the typed call, which the browser cannot fill for an `HttpOnly` cookie.
  A security scheme describes the same cookie without adding a parameter to the call.
- What keeps the generated types accurate is the `responses(...)` list: the types are keyed by status (`frontend/lib/api-types.ts:209-218`), so a 401 or 403 is typed on the frontend only if the handler declares it, with `ProblemDetails` as its body like the existing 400 and 500 (`backend/crates/api/src/problems/http/routes.rs:25-39`).
- utoipa does not derive any of this from an extractor or a middleware layer in the cases documented above: the `security(...)` and the 401 response are written on each handler, so an authenticated handler and its annotation can drift apart.
  The contract test only proves that `backend/openapi.json` equals what the annotations generate (`backend/crates/api/tests/openapi.rs`).
- A login or logout endpoint that answers a top-level navigation with a redirect is not called through the typed client at all; one called with `fetch` is, and its `Set-Cookie` is invisible to the caller (section 3).

## 7. What could not be verified

- The relay of `Cookie`, `Set-Cookie` and `Location` through the rewrite was read from source, not observed on the running stack.
  The `httpxy` file read was the `main` branch, not the 0.5.5 release that Next.js 16.5.1 bundles.
- Whether `x-forwarded-proto` and `x-forwarded-for` reach Rust on rewritten requests depends on what the platform in front of Node sends; in the source read, the rewrite path adds only `x-forwarded-host`.
- What `openapi-typesafe` emits for `security` and `securitySchemes` was not tested; the claim above is limited to parameters and responses, which the current generated file shows.
- Whether Next.js's `fetch` memoization applies to calls made through `openapi-fetch`, which passes a `Request` object, was not tested.
- Whether browsers accept a `__Host-` cookie from `http://localhost` was not confirmed; MDN states the localhost exception for `Secure`, not explicitly for the prefix.
- Whether a `SameSite=Strict` cookie set at the end of a cross-site redirect chain is sent on the same-site redirect that follows was not confirmed.
- docs.rs has no page for `PostgresStore` at tower-sessions-sqlx-store 0.16.0 (the type is behind the `postgres` feature), so its behaviour was read from the repository's `main` branch.
- axum-login's handling of the session on login and logout, and the `axum_csrf` API, were not reviewed.
- No announced date was found for RFC 6265bis becoming an RFC.
