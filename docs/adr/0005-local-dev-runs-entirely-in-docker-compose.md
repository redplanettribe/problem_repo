# Local development runs entirely in Docker Compose

Contributors range from occasional community members to AI agents, so the only hard prerequisites for running, testing and checking the project are Docker and `just`.
Postgres, the Rust backend and the Next.js frontend all run as Docker Compose services built from dev stages of the root `Dockerfile`, which pins every toolchain version in one place.
The repo is bind-mounted into the containers, and each service live-reloads (`watchexec` for Rust, `next dev` for Next.js).
`just` recipes are the single entry point for humans, agents and CI.
We accept slower Rust builds on macOS and a little more Docker plumbing in exchange for one reproducible environment and no "works on my toolchain" drift.

## Considered Options

- **Native processes with only Postgres in Docker**: fastest Rust builds and the simplest editor setup, but every contributor has to install and keep matching Rust, Node, pnpm, sqlx-cli and watchexec versions.
- **The production image as the dev loop**: maximum parity, but no live reload. It remains available as `just prod-local` for reproducing deploy issues.
- **`docker compose watch` instead of bind mounts**: it syncs host to container only, so generated files that must be committed (`.sqlx/`, `backend/openapi.json`, the TS types, `pnpm-lock.yaml`, new migrations) would never reach the host.
- **mise instead of just**: it pins tools and runs tasks in one tool, but tool pinning is redundant once toolchains live in the container images.

## Consequences

- `backend` and `frontend` are separate services addressed only through `API_INTERNAL_URL` (`http://backend:8081`), so the env-only split rules from ADR 0003 are exercised every day. The single-container `tini` path is exercised by `just prod-local`.
- `target/`, the cargo registry, `node_modules/`, `.next/` and the pnpm store live in named volumes, not on the bind mount, to avoid slow macOS file I/O and to keep Linux-built artifacts away from the host. Editor support (rust-analyzer, the TypeScript server) needs optional host toolchains and a host `pnpm install`.
- One-shot cargo recipes (`check`, `test`, `gen`) use a separate `CARGO_TARGET_DIR` so they do not block on, or invalidate, the running watcher's build.
- Recipes run the same inner commands in containers locally and natively in CI, so `just check` mirrors CI exactly.
- Supported platforms are Linux, macOS, and Windows via WSL2. Native Windows is not supported.
- Migrations run through a `migrate` subcommand of the Rust binary on every backend restart, so the production decision on when migrations run inherits a ready-made command and is not constrained by the dev setup.
