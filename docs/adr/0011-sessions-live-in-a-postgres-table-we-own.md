# Sessions live in a Postgres table we own

A **Member**'s login is a server-side session: a `sessions` table written as an ordinary migration, with a `member_id` column, and a cookie that holds only a random token whose SHA-256 hash is the row's key.
The Rust API owns the session end to end, because [ADR 0001](0001-nextjs-as-thin-ssr-frontend.md) leaves Next.js no place that can write a cookie: Server Components read the cookie and forward it, and Rust sets or clears it only on requests the browser itself makes to same-origin `/api`.
So the cookie never renews: it is set once at login with `Max-Age` equal to the absolute lifetime (90 days), and the idle timeout (30 days) is enforced in the row, whose last-seen time any authenticated request moves forward, page renders included.
Every state-changing route refuses `GET` and passes a Fetch Metadata check, since `SameSite=Lax` alone is not a CSRF defence.
The research behind this is on the `research/sessions` branch, in `docs/research/sessions-across-rust-api-and-nextjs.md`, and the design is resolved in [issue #107](https://github.com/redplanettribe/problem_repo/issues/107).

## Considered Options

- **`tower-sessions` with its Postgres store**: ready-made middleware, but the crate creates its own schema at run time, outside `backend/migrations/`, [ADR 0007](0007-migrations-run-as-a-pre-deploy-job-with-expand-contract.md) and the `.sqlx/` offline data, and it stores a MessagePack blob with no Member column, so neither "log out everywhere" nor blocking a Member is a plain query. Its sliding expiry also relies on `Set-Cookie`, which is lost on every call a Server Component makes.
- **A stateless cookie signed or encrypted with `axum-extra`**: no table and no query, but logout cannot kill a stolen copy before it expires, the username inside it goes stale, and it needs a new production secret whose rotation logs out every Member. OWASP's session guidance asks for server-side invalidation.
- **A sliding cookie reissued on activity**: a Member mostly browses pages, whose renders cannot write cookies, so the cookie would expire while the Member was active.
- **Synchronizer tokens for CSRF**: a token rendered into every form, fetched from Rust during each render, for no gain over Fetch Metadata on a same-origin API.

## Consequences

- An authenticated request costs one indexed query; the last-seen time is written at most once an hour, so browsing does not write on every page.
- A database leak exposes token hashes, not live sessions.
- Expired rows are already ignored by the lookup; a task in `backend serve` deletes them hourly.
- Logout deletes one row, so it ends the session on that device at once; ending every session of a Member is one `DELETE` by `member_id` when it is wanted.
- The CSRF check falls back to comparing `Origin` with a configured public origin when `Sec-Fetch-Site` is absent, so the API gains a `PUBLIC_ORIGIN` variable, added before it is read, as ADR 0007 requires. It does not trust `x-forwarded-host`, so it survives the split that [ADR 0003](0003-nextjs-fronts-rust-in-one-container.md) anticipates.
- A Member who arrives with an expired cookie sees the page rendered logged out; the stale cookie stays until the next login or logout replaces or clears it, which is harmless because Rust no longer accepts it.
