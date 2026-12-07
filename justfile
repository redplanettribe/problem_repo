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

# Stop the dev stack, keeping its volumes, and the prod-local one
down:
    {{ compose }} --profile prod down

# Build the production image and run it like production: migrate, then serve on PROD_WEB_PORT
prod-local *flags: _env
    #!/usr/bin/env bash
    set -euo pipefail
    seed=false
    for flag in {{ flags }}; do
        case "${flag}" in
            --seed) seed=true ;;
            *) echo "usage: just prod-local [--seed]" >&2; exit 2 ;;
        esac
    done
    prod() {
        {{ compose }} --profile prod "$@"
    }
    # The SHA /api/health/live reports, and `just smoke` expects by default.
    GIT_SHA="$(git rev-parse HEAD)"
    export GIT_SHA
    prod build prod
    # A fresh in-memory database, empty as production's is.
    prod rm --stop --force prod prod-db
    prod up --detach --wait prod-db
    # The production pre-deploy job's command (ADR 0007), in a throwaway container of the same
    # image; the Terraform job in the deploy spec must run the same `backend migrate`. When it
    # fails, `set -e` stops here and the web container never starts.
    prod run --rm --no-deps prod backend migrate
    if [[ "${seed}" == true ]]; then
        prod exec -T prod-db psql -v ON_ERROR_STOP=1 --quiet -U postgres -d problem_repo \
            < backend/seeds/dev.sql
        echo "Seeded the sample Problems."
    fi
    prod up --detach --wait --no-build prod
    echo "Ready: http://localhost:$(prod port prod 8080 | cut -d: -f2)"
    echo "Check it with: just smoke http://localhost:$(prod port prod 8080 | cut -d: -f2)"

# Check a running site answers like a healthy deploy of `version` (the checked-out commit)
smoke $url $version=`git rev-parse HEAD`:
    #!/usr/bin/env bash
    # The deploy pipeline runs this same recipe against the deployed URL and SHA. It needs only
    # bash, curl and grep.
    set -euo pipefail
    url="${url%/}"
    fail() {
        echo "smoke: FAIL: $*" >&2
        exit 1
    }

    # Readiness, retried for a minute while a fresh deploy warms up.
    for attempt in $(seq 30); do
        status="$(curl -sS -o /dev/null -w '%{http_code}' "${url}/api/health/ready" || true)"
        [[ "${status}" == 200 ]] && break
        sleep 2
    done
    [[ "${status}" == 200 ]] || fail "/api/health/ready answered ${status} after ${attempt} attempts"
    echo "smoke: ok: /api/health/ready is 200"

    response="$(curl -sS -w '\n%{http_code}' "${url}/")" || fail "/ did not answer"
    status="${response##*$'\n'}"
    html="${response%$'\n'*}"
    [[ "${status}" == 200 ]] || fail "/ answered ${status}"
    expect() {
        grep -qE -- "$1" <<<"${html}" || fail "/ has no $2"
    }
    expect '<html lang="es"' 'lang="es"'
    expect '<title>Problemas de la comunidad \| Problem Repository</title>' 'expected <title>'
    expect '<meta name="description" content="[^"]+"' 'meta description'
    expect '<link rel="canonical" href="https?://[^"]+"' 'canonical link'
    expect '<meta property="og:title" content="Problemas de la comunidad"' 'og:title'
    expect '<meta property="og:description" content="[^"]+"' 'og:description'
    expect '<meta property="og:url" content="https?://[^"]+"' 'og:url'
    expect '<meta property="og:type" content="website"' 'og:type'
    expect '<meta property="og:locale" content="es_EC"' 'og:locale'
    echo "smoke: ok: / is 200 with the expected <title> and meta tags"

    live="$(curl -fsS "${url}/api/health/live")" || fail "/api/health/live did not answer 200"
    [[ "${live}" == *"\"version\":\"${version}\""* ]] ||
        fail "/api/health/live reports ${live}, expected version ${version}"
    echo "smoke: ok: /api/health/live reports version ${version}"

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
