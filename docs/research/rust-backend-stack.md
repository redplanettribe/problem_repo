# Research: Rust backend stack without an ORM

Ticket: [#4](https://github.com/redplanettribe/problem_repo/issues/4).
Researched on 2026-12-07.
Versions and dates come from the crates.io API (`https://crates.io/api/v1/crates/<name>`) and the npm registry on that day, unless another source is cited.
Repository activity comes from the GitHub API (`pushed_at`, `archived`) on the same day.

Fixed constraints from the map ([#1](https://github.com/redplanettribe/problem_repo/issues/1)): Rust REST backend, Postgres with raw SQL and no ORM, Node SSR frontend consuming the REST API, both in one Sevalla container, small OSS community project with contributors of mixed experience.

## 1. HTTP framework

| Crate | Latest stable | Released | Repo |
| --- | --- | --- | --- |
| axum | 0.8.9 | 2026-04-14 | https://github.com/tokio-rs/axum |
| actix-web | 4.21.0 | 2026-12-04 | https://github.com/actix/actix-web |
| poem | 3.1.12 | 2025-07-28 | https://github.com/poem-web/poem |
| rocket | 0.5.4 | 2026-11-21 | https://github.com/rwf2/Rocket |
| loco-rs | 1.4.0 | 2026-11-30 | https://github.com/loco-rs/loco |

### axum

- axum lives in the tokio-rs organization and both repos were pushed to on 2026-12-07 ([axum repo](https://github.com/tokio-rs/axum)).
- axum does not have its own middleware system; it builds on `tower::Service`, so it "gets timeouts, tracing, compression, authorization, and more, for free" from `tower` and `tower-http` ([axum README](https://github.com/tokio-rs/axum/blob/main/axum/README.md)).
- axum uses `#![forbid(unsafe_code)]` ([axum README](https://github.com/tokio-rs/axum/blob/main/axum/README.md)).
- The latest release is 0.8.9 (2026-04-14), but the `Unreleased` section of the changelog already lists several **breaking** changes (for example `tower-log` no longer default, nested router fallback merging, `axum::serve` output type and default `header_read_timeout`) ([axum CHANGELOG](https://github.com/tokio-rs/axum/blob/main/axum/CHANGELOG.md)).
  That points to a 0.9 release at some point, so a new project should expect one breaking upgrade early in its life.
  I could not find an announced date for 0.9.
- axum 0.8.9 depends on `tower` ^0.5.2 and `tower-http` ^0.6.8, while the latest `tower-http` is 0.7.1 (2026-08-31) ([crates.io axum 0.8.9 dependencies](https://crates.io/api/v1/crates/axum/0.8.9/dependencies)).
  Because both versions implement `tower` 0.5 `Layer`/`Service`, using `tower-http` 0.7 middleware in an axum 0.8 app should work, but I did not compile this to verify it.
- Ecosystem pull: utoipa-axum 0.3.0 and aide 0.15.1 both target axum 0.8 ([utoipa-axum deps](https://crates.io/api/v1/crates/utoipa-axum/0.3.0/dependencies), [aide deps](https://crates.io/api/v1/crates/aide/0.15.1/dependencies)).
- Recent downloads (90 days) on crates.io: axum about 194M vs actix-web about 14.6M ([axum](https://crates.io/crates/axum), [actix-web](https://crates.io/crates/actix-web)).
  Most of axum's count is likely transitive use by other crates, so this is a weak popularity signal, not a quality one.

### actix-web

- actix-web is stable on the 4.x line and actively released (4.21.0 on 2026-12-04) ([actix-web CHANGES.md](https://github.com/actix/actix-web/blob/main/actix-web/CHANGES.md)).
- It has its own middleware system (the `Transform`/`Service` model in the actix ecosystem) rather than `tower` ([actix middleware docs](https://actix.rs/docs/middleware)).
  That means `tower-http` layers are not directly reusable; you use actix-specific crates instead.
- It is mature and fast, and its 4.x API has been stable for a long time, which is a real advantage over axum's 0.x versioning.

### Others worth naming

- poem has OpenAPI built in via `poem-openapi`, but its last release was 2025-07-28 ([crates.io poem](https://crates.io/crates/poem)), so it looks slower-moving than axum and actix-web.
- Rocket 0.5.4 was released on 2026-11-21 ([crates.io rocket](https://crates.io/crates/rocket)) but has a much smaller middleware and OpenAPI ecosystem than axum.
- Loco (1.4.0) is a Rails-like framework on top of axum and SeaORM ([loco repo](https://github.com/loco-rs/loco)); it is ORM-centric, so it conflicts with the no-ORM constraint.

## 2. Postgres access without an ORM

| Crate | Latest stable | Released | Repo |
| --- | --- | --- | --- |
| sqlx | 0.9.1 | 2026-11-18 | https://github.com/transact-rs/sqlx |
| tokio-postgres | 0.7.19 | 2026-12-03 | https://github.com/rust-postgres/rust-postgres |
| deadpool-postgres | 0.15.0 | 2026-12-02 | https://github.com/deadpool-rs/deadpool |
| bb8-postgres | 0.9.0 | 2024-12-09 | https://github.com/djc/bb8 |
| cornucopia | 1.0.1 | 2026-08-14 | https://github.com/cornucopia-rs/cornucopia |
| clorinde | 2.0.0 | 2026-05-21 | https://github.com/halcyonnouveau/clorinde (archived) |

### sqlx

- sqlx 0.9.0 shipped on 2026-05-06 and 0.9.1 on 2026-11-17 ([sqlx CHANGELOG](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md)).
- The repository moved from `launchbadge/sqlx` to the new `transact-rs` GitHub organization, because LaunchBadge had not owned or maintained it for years ([sqlx CHANGELOG 0.9.0, "New Github Organization"](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md)).
  The GitHub API confirms `launchbadge/sqlx` now resolves to `transact-rs/sqlx`, not archived, pushed 2026-12-04.
  Note that crates.io still lists the old repository URL.
- 0.9.0 is a large breaking release; notable for us:
  - All `query*()` functions now take `impl SqlSafeStr`, implemented only for `&'static str` and `AssertSqlSafe`, as a "speedbump" against building SQL with `format!()` ([sqlx CHANGELOG #3723](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md)).
    This is a nice safety property for a project that will review PRs from contributors of mixed experience.
  - A new per-crate `sqlx.toml` config (behind the `sqlx-toml` feature) for things like renaming `DATABASE_URL` and global type overrides ([sqlx CHANGELOG #3383](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md)).
  - Postgres macros now force a generic plan for better nullability inference, which may change `query!()` output types ([sqlx CHANGELOG #3541](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md)).
  - MSRV for the 0.9 cycle is Rust 1.94.0 ([sqlx CHANGELOG 0.9.0](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md)).
  - `Cargo.lock` is no longer tracked upstream, so `cargo install --locked sqlx-cli` no longer works ([sqlx CHANGELOG 0.9.0](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md)).
- 0.9.1 documents that bind parameter nullability is not compile-checked (#4345) ([sqlx CHANGELOG 0.9.1](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md)).
- 0.9.1 adds an `AI_POLICY.md`: AI use is not prohibited, but PRs and issues authored primarily by agents, and commits attributed to agents, are not accepted upstream ([sqlx CHANGELOG 0.9.1](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md)).
  This only affects contributing *to sqlx*, not using it, but it is worth knowing given this project's AI-first contribution path.

#### Offline mode for CI

- `cargo sqlx prepare` saves query metadata into a `.sqlx` directory that is checked into version control; `--workspace` produces one directory at the workspace root ([sqlx-cli README](https://github.com/transact-rs/sqlx/blob/main/sqlx-cli/README.md)).
- `cargo sqlx prepare --check` exits non-zero when `.sqlx` is out of date, which is the natural CI guard ([sqlx-cli README](https://github.com/transact-rs/sqlx/blob/main/sqlx-cli/README.md)).
- A present `DATABASE_URL` takes precedence over `.sqlx`; set `SQLX_OFFLINE=true` to force offline builds ([sqlx-cli README](https://github.com/transact-rs/sqlx/blob/main/sqlx-cli/README.md)).
- Queries behind feature flags or in tests need `cargo sqlx prepare -- --all-targets --all-features` ([sqlx-cli README](https://github.com/transact-rs/sqlx/blob/main/sqlx-cli/README.md)).
- Consequence: the Docker image build and the clippy job can compile without a database, but contributors must remember to re-run `prepare` after changing a query, and CI must catch it with `--check`.

### tokio-postgres plus a pool

- `tokio-postgres` is the async driver from the `rust-postgres` project, released 0.7.19 on 2026-12-03 ([crates.io](https://crates.io/crates/tokio-postgres), [repo](https://github.com/rust-postgres/rust-postgres)).
- It has no compile-time query checking by itself; queries are strings checked at runtime.
- `deadpool-postgres` 0.15.0 (2026-12-02) is the actively maintained pool on top of it ([crates.io](https://crates.io/crates/deadpool-postgres)).
  `bb8-postgres` last released 2024-12-09 ([crates.io](https://crates.io/crates/bb8-postgres)).
- Compile-time safety on this path comes from code generation: Cornucopia generates a typed Rust crate from `.sql` files by preparing them against a real database ([cornucopia README](https://github.com/cornucopia-rs/cornucopia/blob/main/README.md)).
  Cornucopia 1.0 merged the Clorinde fork back in, and Clorinde's repository is now archived and points back to Cornucopia ([cornucopia README](https://github.com/cornucopia-rs/cornucopia/blob/main/README.md), [clorinde README](https://github.com/halcyonnouveau/clorinde/blob/main/README.md)).
  Cornucopia has far less adoption than sqlx (about 108K vs 67.5M recent downloads on crates.io).

### Query-builder-free patterns

- With sqlx, the common pattern is `query_as!(Struct, "SELECT ...", args)` against `&PgPool` inside a small repository module per aggregate, with migrations embedded via `sqlx::migrate!()` ([sqlx docs: migrate!](https://docs.rs/sqlx/0.9.1/sqlx/macro.migrate.html)).
- With Cornucopia, SQL lives in `.sql` files and the generated crate is the data-access layer.
- If dynamic filters are needed later, `sea-query` 1.0.2 is a standalone query builder (not an ORM) ([crates.io](https://crates.io/crates/sea-query)), and sqlx has `QueryBuilder`; neither is needed for the walking skeleton.

## 3. Migrations

| Option | Latest | Notes |
| --- | --- | --- |
| sqlx-cli + `sqlx::migrate!()` | 0.9.1 (2026-11-18) | Same tool as the query layer |
| refinery | 0.10.0 on crates.io (2026-10-02) | Driver-agnostic, supports tokio-postgres |

- `sqlx::migrate!("dir")` embeds migrations into the binary as a static `Migrator`, run with `.run(&pool).await` ([sqlx docs: migrate!](https://docs.rs/sqlx/0.9.1/sqlx/macro.migrate.html)).
  The docs warn that LF vs CRLF line endings change migration hashes and suggest a `.gitattributes` rule for `.sql` files.
- sqlx 0.9.1 now errors on `.sql` migration files that do not match the expected filename format (#4367) ([sqlx CHANGELOG](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md)).
- refinery 0.10.0 replaced `async-trait` with native async traits, sorts embedded migrations deterministically, and set MSRV 1.92 ([refinery CHANGELOG](https://github.com/rust-db/refinery/blob/main/CHANGELOG.md)).
  Since 0.9.2, TLS for `tokio-postgres` is opt-in via feature flags ([refinery CHANGELOG](https://github.com/rust-db/refinery/blob/main/CHANGELOG.md)).
  **Unverified discrepancy:** the changelog lists 0.10.1 (2026-10-26) but the crates.io API reported 0.10.0 as the latest stable on 2026-12-07.
- Running on deploy: both options can embed migrations and run them at process startup before binding the HTTP port, or run them as a separate step via the CLI.
  Which one fits Sevalla depends on its deploy hooks; that belongs to the migrations-in-production ticket.

## 4. API contract (OpenAPI and a typed TypeScript client)

### Generating OpenAPI from Rust

| Crate | Latest | Released | Notes |
| --- | --- | --- | --- |
| utoipa | 6.0.0 | 2026-09-22 | Derive/attribute macros, framework-agnostic |
| utoipa-axum | 0.3.0 | 2026-09-22 | `OpenApiRouter` + `routes!` for axum 0.8 |
| utoipa-swagger-ui / utoipa-scalar | 10.0.2 / 0.4.0 | 2026-10-20 / 2026-09-22 | Serve docs UI |
| aide | 0.15.1 | 2026-04-14 | Code-first, schemars-based, axum 0.8 |

- utoipa 6.0.0 adds OpenAPI 3.2.0 support via `Version32`, raises MSRV to 1.88, and swaps its YAML dependency ([utoipa CHANGELOG](https://github.com/juhaku/utoipa/blob/master/utoipa/CHANGELOG.md)).
  I did not verify which OpenAPI version utoipa 6 emits by default.
- utoipa-axum's `OpenApiRouter` collects handlers annotated with `#[utoipa::path]` so the router and the spec are built from the same registration ([utoipa-axum README](https://github.com/juhaku/utoipa/blob/master/utoipa-axum/README.md)).
  utoipa 5.3.0 specifically fixed "diverging axum route and openapi spec" ([utoipa CHANGELOG](https://github.com/juhaku/utoipa/blob/master/utoipa/CHANGELOG.md)).
- utoipa also works with actix-web (via `utoipa-actix-web`, not researched in depth here).
- aide 0.15.1 depends on `schemars` ^0.9 while `schemars` itself is at 1.2.3; aide's `master` is at `0.16.0-alpha.4` with `schemars` 1.0.4 ([crates.io aide deps](https://crates.io/api/v1/crates/aide/0.15.1/dependencies), [aide Cargo.toml](https://github.com/tamasfe/aide/blob/master/crates/aide/Cargo.toml)).
  So aide is mid-transition; utoipa has the larger user base (about 27M vs 2M recent downloads).

### Generating a TypeScript client

> **Superseded:** `openapi-typescript` entered maintenance mode on 2026-09-19 and does not run under TypeScript 7.
> The frontend now generates its types with `openapi-typesafe` and keeps `openapi-fetch` as the client ([ADR 0009](../adr/0009-openapi-typesafe-generates-the-api-types-openapi-fetch-stays.md)).
> The rest of this section is the research as of 2026-12-07, before that change.

| npm package | Latest | Released |
| --- | --- | --- |
| openapi-typescript + openapi-fetch | 7.13.0 / 0.17.0 | 2026-02-11 |
| @hey-api/openapi-ts | 0.99.0 | 2026-06-22 |
| orval | 8.52.0 | 2026-12-05 |

- `openapi-typescript` generates TypeScript types only, and `openapi-fetch` is a tiny typed fetch wrapper over them ([repo](https://github.com/openapi-ts/openapi-typescript)); no runtime codegen means little to review in PRs.
- `@hey-api/openapi-ts` and `orval` generate full SDKs (and optionally TanStack Query hooks); hey-api is still pre-1.0 ([npm](https://www.npmjs.com/package/@hey-api/openapi-ts)).
- I did not verify whether these generators accept OpenAPI 3.2 documents; if utoipa is used, pinning the emitted version to 3.1 is the safe default until that is confirmed.
- `progenitor` (Oxide) generates Rust clients, not TypeScript, so it is only relevant for Rust-side contract tests ([repo](https://github.com/oxidecomputer/progenitor)).
- A spec-first, hand-written contract is the alternative; it avoids macros on the Rust side but duplicates types, and nothing enforces that the server matches the spec unless contract tests are added.
- With the frontend in the same monorepo, a CI check that regenerates `openapi.json` and the TS types and fails on diff keeps both sides in sync.

## 5. Testing against a real Postgres

- `#[sqlx::test]` creates a fresh database per test, applies migrations and fixtures automatically, and hands the test a `PgPool` ([sqlx docs: test](https://docs.rs/sqlx/0.9.1/sqlx/attr.test.html)).
  For Postgres it needs `DATABASE_URL` pointing at a server where it has superuser rights to create test databases.
  Failed tests leave their databases in place for debugging.
  All tests share the server's connection limit; the docs suggest lowering per-test pool size or `--test-threads` on `PoolTimedOut`.
- In CI this means a Postgres service container (for example a GitHub Actions `services:` block) and a `DATABASE_URL` env var; no Docker-in-test needed.
- `testcontainers` 0.28.0 (2026-08-06) starts containers from test code ([repo](https://github.com/testcontainers/testcontainers-rs)).
  **Version skew:** the published `testcontainers-modules` 0.15.0 (which ships the Postgres module) requires `testcontainers` ^0.27, while its `main` branch already targets 0.28 ([crates.io deps](https://crates.io/api/v1/crates/testcontainers-modules/0.15.0/dependencies), [modules Cargo.toml](https://github.com/testcontainers/testcontainers-rs-modules-community/blob/main/Cargo.toml)).
  Use the versions the modules crate pins until a new release lands.
- testcontainers needs a Docker daemon wherever tests run, which GitHub-hosted Linux runners provide; it makes `cargo test` self-contained for local dev, at the cost of startup time.
- On the tokio-postgres path there is no `#[sqlx::test]` equivalent, so isolation (per-test schema, transactions rolled back) must be hand-built.

## 6. Config, logging/tracing, errors

| Crate | Latest | Released | Status |
| --- | --- | --- | --- |
| tracing | 0.1.44 | 2025-12-18 | tokio-rs, de facto standard |
| tracing-subscriber | 0.3.23 | 2026-03-13 | tokio-rs |
| tower-http (TraceLayer etc.) | 0.7.1 | 2026-08-31 | tower-rs |
| thiserror | 2.0.21 | 2026-09-23 | dtolnay |
| anyhow | 1.0.105 | 2026-11-23 | dtolnay |
| config | 0.15.27 | 2026-09-30 | rust-cli, active |
| figment | 0.10.19 | 2024-05-17 | no release in 2.5 years |
| envy | 0.4.2 | 2021-01-04 | no release in almost 6 years |
| dotenvy | 0.15.7 | 2023-03-22 | stable, no recent releases |

- Tracing: `tracing` + `tracing-subscriber` (with JSON output for production) and `tower-http`'s `TraceLayer` for per-request spans is the conventional axum pairing ([axum README](https://github.com/tokio-rs/axum/blob/main/axum/README.md) lists tracing among the tower middleware it gets for free).
  sqlx emits `tracing` events too; 0.9.0 corrected the spelling of the `acquired_after_secs` field ([sqlx CHANGELOG #3486](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md)).
- Errors: the common convention is `thiserror` for a typed `AppError` enum that implements axum's `IntoResponse` (mapping variants to HTTP status codes), and `anyhow` only at the binary edge (startup, `main`).
  This is convention, not a documented requirement of either crate.
- Config: for a single container configured via environment variables, a plain `serde` struct loaded from env (via `config` with its environment source, or hand-rolled `std::env`) is enough.
  `figment` and `envy` work but have not had releases in years (dates above, from crates.io), which matters for a long-lived OSS project.

## Unverified or flagged

- No announced date for axum 0.9, though the changelog shows breaking changes queued.
- `tower-http` 0.7 working with axum 0.8.9 is inferred from shared `tower` 0.5 traits, not compiled.
- refinery 0.10.1 appears in the changelog but not as latest on crates.io.
- utoipa 6 default emitted OpenAPI version, and TS generators' support for OpenAPI 3.2, were not verified.
- `testcontainers-modules` lags `testcontainers` by one minor version.
- Download counts are 90-day crates.io numbers and include transitive use.

## Implications for this project

No choices are made here; that is for the grilling ticket.
Observations on which options look strongest:

- **axum looks strongest for the HTTP layer.**
  It reuses the `tower`/`tower-http` middleware ecosystem, both leading OpenAPI crates target it, and it is in the tokio-rs organization.
  The main cost is 0.x versioning with a breaking 0.9 visibly queued; actix-web is the stable-API alternative if that matters more.
- **sqlx looks strongest for raw SQL without an ORM.**
  It gives compile-time-checked SQL, embedded migrations, `#[sqlx::test]` isolation and offline builds from one dependency, which keeps the onboarding surface small for mixed-experience contributors.
  The 0.9 `SqlSafeStr` change also discourages string-built SQL in PRs.
  The costs are the `.sqlx` metadata that contributors must regenerate (enforced in CI by `cargo sqlx prepare --check`) and macro compile times.
  tokio-postgres + deadpool + Cornucopia is the credible alternative, with more moving parts and far less adoption.
- **Migrations:** if sqlx is chosen, `sqlx-cli` + `sqlx::migrate!()` avoids a second tool; refinery mostly makes sense on the tokio-postgres path.
  When they run on deploy is left to the migrations ticket.
- **Contract:** utoipa + utoipa-axum (spec generated from the same router) and `openapi-typescript` + `openapi-fetch` on the frontend look like the lowest-friction pairing, with a CI diff check on the generated spec and types.
  `openapi-typescript` has since been superseded by `openapi-typesafe` ([ADR 0009](../adr/0009-openapi-typesafe-generates-the-api-types-openapi-fetch-stays.md)).
- **CI needs** implied by this stack: a Postgres service container for `#[sqlx::test]`, `SQLX_OFFLINE=true` for builds that should not touch a database, `cargo sqlx prepare --check`, and a pinned Rust toolchain at or above sqlx 0.9's MSRV of 1.94.
- **Supporting crates:** `tracing` + `tracing-subscriber` + `tower-http` `TraceLayer`, `thiserror` for API errors, and env-based config via `config` or plain `std::env` look like safe, actively maintained defaults.
