# The single entry point for humans, agents and CI (ADR 0005). Run `just` to list recipes.
#
# Locally every inner command runs in a container from the dev stages of the root Dockerfile,
# so Docker and `just` are the only prerequisites. With CI set, the same commands run natively.

set shell := ["bash", "-euo", "pipefail", "-c"]

# Containers run as the host user so generated files (lockfiles) land on the host owned by them.
export HOST_UID := `id -u`
export HOST_GID := `id -g`

compose := "docker compose --project-directory " + quote(justfile_directory())

# One-shot cargo commands use their own target dir so they never block on, or invalidate, the
# running watcher's build.
backend := if env("CI", "") != "" { "" } else {
    compose + " run --rm -e CARGO_TARGET_DIR=/app/backend/target/oneshot backend"
}
# `cargo sqlx prepare` describes the queries against a scratch database built from the
# migrations alone, never against the dev data. It runs in the container's shell, on the same
# server as DATABASE_URL.
sqlx_scratch_db := 'export DATABASE_URL="${DATABASE_URL%/*}/problem_repo_sqlx" SQLX_OFFLINE=false && sqlx database reset -y --source migrations'

frontend := if env("CI", "") != "" { "" } else { compose + " run --rm --no-deps frontend" }

[private]
default:
    @just --list

# Start the whole stack in the background and wait until it is ready
dev: _env _mountpoints
    {{ compose }} up -d --build
    just wait-ready
    just seed
    @echo "Ready: http://localhost:$({{ compose }} port frontend 3000 | cut -d: -f2)"

# Block until every service answers its readiness check
wait-ready timeout="900":
    #!/usr/bin/env bash
    set -euo pipefail
    deadline=$((SECONDS + {{ timeout }}))
    for service in db backend frontend; do
        echo "Waiting for ${service}..."
        while true; do
            id="$({{ compose }} ps --all --quiet "${service}")"
            if [ -z "${id}" ]; then
                echo "${service} is not running; start the stack with 'just dev'" >&2
                exit 1
            fi
            state="$(docker inspect --format '{{{{.State.Status}}/{{{{.State.Health.Status}}' "${id}")"
            case "${state}" in
                running/healthy) break ;;
                running/*) ;;
                *)
                    echo "${service} is ${state%/*}; see 'docker compose logs ${service}'" >&2
                    exit 1
                    ;;
            esac
            if [ "${SECONDS}" -ge "${deadline}" ]; then
                echo "${service} not ready after {{ timeout }}s; see 'docker compose logs ${service}'" >&2
                exit 1
            fi
            sleep 2
        done
    done
    echo "All services are ready."

# Follow the logs of every service, or of one
logs *service:
    {{ compose }} logs --follow {{ service }}

# Stop the stack, keeping its volumes
down:
    {{ compose }} down

# Run every check CI runs
check: check-backend check-frontend

# Backend: formatting, clippy with the workspace lints, tests, fresh `.sqlx/` offline data.
# Clippy and the tests build offline from the committed `.sqlx/`, locally and in CI alike.
[working-directory('backend')]
check-backend: _mountpoints
    {{ backend }} cargo fmt --all --check
    {{ backend }} env SQLX_OFFLINE=true cargo clippy --workspace --all-targets --locked -- -D warnings
    {{ backend }} env SQLX_OFFLINE=true cargo test --workspace --locked
    {{ backend }} sh -c '{{ sqlx_scratch_db }} && cargo sqlx prepare --workspace --check'

# Frontend: generated API types in step with `backend/openapi.json`, no Route Handlers or Server
# Functions (ADR 0001), ESLint, Prettier, TypeScript
[working-directory('frontend')]
check-frontend: _mountpoints
    {{ frontend }} pnpm install --frozen-lockfile
    {{ frontend }} pnpm check:api
    {{ frontend }} pnpm check:render-only
    {{ frontend }} pnpm lint
    {{ frontend }} pnpm format:check
    {{ frontend }} pnpm typecheck

# Write the generated files to the checkout: `.sqlx/`, `openapi.json` and the TS API types
gen: gen-backend gen-frontend

# The `.sqlx/` offline data for sqlx's query macros, then the API contract `openapi.json`
[private]
[working-directory('backend')]
gen-backend: _mountpoints
    {{ backend }} sh -c '{{ sqlx_scratch_db }} && cargo sqlx prepare --workspace'
    {{ backend }} env SQLX_OFFLINE=true cargo run --locked --bin openapi

# The TS API types the typed client in `lib/api.ts` uses, from `backend/openapi.json`
[private]
[working-directory('frontend')]
gen-frontend: _mountpoints
    {{ frontend }} pnpm install --frozen-lockfile
    {{ frontend }} pnpm gen:api

# Load the idempotent dev seed of sample Problems into the migrated local database
seed:
    {{ compose }} exec -T db psql -v ON_ERROR_STOP=1 --quiet -U postgres -d problem_repo < backend/seeds/dev.sql
    @echo "Seeded the sample Problems."

# Drop the local database and rebuild it from scratch: migrations, then the dev seed
[working-directory('backend')]
db-reset: _env _mountpoints
    {{ compose }} up -d --wait db
    {{ compose }} exec -T db psql -v ON_ERROR_STOP=1 --quiet -U postgres -d postgres \
        -c 'DROP DATABASE IF EXISTS problem_repo WITH (FORCE)' -c 'CREATE DATABASE problem_repo'
    {{ backend }} cargo run --locked --bin backend -- migrate
    just seed

[private]
_env:
    @[ -f .env ] || cp .env.example .env

# Create the directories named volumes mount over, so Docker does not create them as root.
[private]
_mountpoints:
    @mkdir -p backend/target frontend/node_modules frontend/.next
