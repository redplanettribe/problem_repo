# AGENTS.md

Instructions for any AI agent working in this repository on behalf of a human contributor.
`CLAUDE.md` is a symlink to this file.
[`CONTRIBUTING.md`](CONTRIBUTING.md) is the full contribution guide; this file is the part an agent needs while it works.

The repository is Problem Repository: a Rust API over Postgres (`backend/`), a server-rendered Next.js site in Spanish (`frontend/`), and the Terraform for production (`infra/`).

## What to work on

- Work only on an issue labelled `ready-for-agent` and assigned to the human driving you.
  If it is not assigned to them, stop and tell them: assignment is the lock that keeps two contributors off the same issue.
- Stay within that issue.
  Do not create, label, close or comment on issues, and do not open pull requests, unless your human asks you to.
- Never work on a `good first issue`: those are for people learning the codebase.

## Domain language

Read [`GLOSSARY.md`](GLOSSARY.md) before you start, and use its terms exactly in code, tests, comments, commit messages and pull requests.
A **Problem** is a concrete need someone in the community has; a **Solution** is an open-source project that addresses one or more Problems.
Never call a **Problem** an "issue", a "need" or a "request", and never call a **Solution** a "project" or an "app"; the glossary lists the words to avoid.
Read the ADRs in [`docs/adr/`](docs/adr/) that touch the area you change, and say so explicitly if your change contradicts one.

User-facing copy in the site is Spanish; everything else (code, comments, docs, commit messages) is English.

## Architecture

[`ARCHITECTURE.md`](ARCHITECTURE.md) says where code goes and which way dependencies point ([ADR 0010](docs/adr/0010-clean-code-and-a-pragmatic-dependency-rule.md) says why).
Five rules are not negotiable:

1. Read `ARCHITECTURE.md` before writing code, and put each piece where its "Where does my code go?" table says.
2. Dependencies point inward: the `domain` crate imports no framework, and `infrastructure` never imports from `http`, which only calls it and maps its results with `From`.
   `just check` enforces what a machine can check; never silence it.
3. Every write goes through a use case in the `domain` crate; a read may go straight to an `infrastructure` read query.
4. A new feature copies the shape of `problems/` in both crates.
   Behaviour that is the same for every kind of post is shared, taking a `PostKind`; copy the shape only for what differs.
5. Names come from `GLOSSARY.md`; comments say why, never what.

## Commands

Docker (with Compose) and `just` are the only prerequisites: every command runs in a container, so never install a toolchain on the host.
Run everything from the repository root.

| Package | Command | What it runs |
|---|---|---|
| everything | `just check` | Every check CI runs; it must pass before you finish |
| `backend/` | `just check-backend` | The check on write SQL in the `api` tests, the check on outcome codes written by hand in the `api` source, the tests of both, the database server's locale check, `cargo fmt --check`, clippy with `-D warnings`, `cargo test`, the `.sqlx/` offline data check, `cargo deny`, squawk on new migrations |
| `frontend/` | `just check-frontend` | The generated API types check, the no Route Handlers / Server Functions check, ESLint, Prettier, `tsc`, `next build` |
| `infra/` | `just check-infra` | `terraform fmt`, `validate` and `terraform test` on every root against mocked providers, no credentials needed; shellcheck and the tests of `infra/`'s scripts |
| `.github/` | `just check-workflows` | actionlint, zizmor, the Renovate config, the issue forms, shellcheck and the scripts' tests |
| docs | `just check-docs` | Relative links and anchors in the Markdown files, and every `just` command quoted in `README.md`, `CONTRIBUTING.md` and this file |
| generated files | `just gen` | Rewrites `.sqlx/`, `backend/openapi.json` and the TypeScript API types; run it after changing a query, an API route or a migration |
| local stack | `just dev` | Starts the stack, seeds sample **Problems**, **Solutions**, **Members**, **Votes**, **Categories**, **Tags**, **Images**, an **Avatar** and threads of **Comments** with **Votes** on some, and prints the URL and how to log in; `just logs` follows it, `just down` stops it |
| database | `just db-reset` | Erases the local database server, data volume included, and the pictures in the image store, and rebuilds it in production's `C` locale from the migrations and the seed; run it when `just check-backend` reports another locale |

`just` on its own lists every recipe.
Never edit generated files (`.sqlx/`, `backend/openapi.json`, `frontend/lib/api-types.ts`, lockfiles) by hand; regenerate them with the tools above.

## Migrations

Migrations live in `backend/migrations/` and follow expand/contract ([ADR 0007](docs/adr/0007-migrations-run-as-a-pre-deploy-job-with-expand-contract.md)):

- Never edit, rename or delete a migration that is already on `main`; write a new one.
  CI fails a pull request that changes one.
- Every migration must work with the code in production now, because a deploy migrates while the previous version still serves, and a rollback runs older code on the newer schema.
- Split a destructive change (drop, rename, type change, `NOT NULL` without a default) into an expand pull request and a later contract pull request.
  The contract step silences squawk with `-- squawk-ignore <rule>` and a one-line justification.
- The same rule holds for environment variables: add before reading, remove only once nothing deployed reads it.

## Commits and sign-off

- Pull requests are squash-merged, and the pull request title is a Conventional Commit: `<type>(<scope>): <summary>`, with a type from `feat`, `fix`, `docs`, `refactor`, `test`, `chore`, `ci`, `build`, `perf` and an optional scope from `backend`, `frontend`, `infra`, `docs`, `deps`.
  Write your commit messages the same way.
- Commit under the git identity already configured, which is your human's, and sign off with `git commit -s`.
  Your human certifies the Developer Certificate of Origin by reviewing your commits before they leave their machine ([ADR 0002](docs/adr/0002-agpl-and-dco.md)).
- Never sign off under your own identity, never change the git identity, and never add a `Co-Authored-By` or other agent trailer.
  AI use is disclosed in the pull request template's "AI use" section instead.
- Do not push or force-push unless your human asks you to.

## Before you finish

- `just check` passes.
- Docs and ADRs are updated where your change affects them, and their links pass `just check-docs`.
- Tell your human what you changed and what they need to review, since they answer for every line.

The maintainer's own agent setup is in [`docs/agents/`](docs/agents/README.md); ignore it unless you are working for a maintainer.
