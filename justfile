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

# The workflow linters run from their images everywhere, CI included.
# renovate: datasource=docker depName=rhysd/actionlint
actionlint_image := "rhysd/actionlint:1.7.12@sha256:b1934ee5f1c509618f2508e6eb47ee0d3520686341fec936f3b79331f9315667"
# renovate: datasource=docker depName=ghcr.io/zizmorcore/zizmor
zizmor_image := "ghcr.io/zizmorcore/zizmor:1.33.1@sha256:ecd3ffe6158de1322e05a044ed43749bee12b1dccb7e1a7859bc6ac4b2a1c516"

# Renovate, for `renovate-config-validator` and the annotation check on .github/renovate.json5.
# renovate: datasource=docker depName=renovate/renovate
renovate_image := "renovate/renovate:45.25.2@sha256:e2aadc3ae020a057e6c8bffc3a3d464c83275fe0e6382e6ac540e6af91e42fdd"

# check-jsonschema, for the issue forms and the issue chooser config against GitHub's schemas.
# renovate: datasource=docker depName=fabiang/check-jsonschema
check_jsonschema_image := "fabiang/check-jsonschema:0.38.0@sha256:ca72de4343be2cb6871f37181ba2ff2eba9a6a7af3780330546245ff671cf557"

# The docs check's Python, with no network, everywhere, CI included.
# renovate: datasource=docker depName=python
python_image := "python:3.15.3-slim-trixie@sha256:0f67aa500f18586fe4e9bb124c4431661e28e5254fddab76027fc8b8fc751b8a"

# The shell linter for infra/'s scripts, from its image everywhere, CI included.
# renovate: datasource=docker depName=koalaman/shellcheck
shellcheck_image := "koalaman/shellcheck:v0.12.0@sha256:58f379f5dc85dd049c9795f66706745f7cf9c8638f5149f4a5b87c0d42de4149"

# Terraform's version is infra/.terraform-version, which CI installs natively, mirrored in each
# root's exact `required_version` and in this image's tag; Renovate's "terraform toolchain" group
# bumps all of them together. The tag stays here, not read from the file, so Renovate can refresh
# the digest; `just check-infra` fails when the tag is not the file's version.
# renovate: datasource=docker depName=hashicorp/terraform
terraform_image := "hashicorp/terraform:1.17.3@sha256:6d6999dfef9c3b8c2e2b34bd13cd8c5f856b17565933d505c62add4893891a0f"
# Run from infra/, so a root is `-chdir=<root>`. The roots' `.terraform/` provider caches land
# on the host, git-ignored, so later runs do not download the providers again.
terraform := if env("CI", "") != "" { "terraform" } else {
    "docker run --rm --volume " + quote(justfile_directory()) + ":/repo --workdir /repo/infra --user \"${HOST_UID}:${HOST_GID}\" --env HOME=/tmp --env TF_DATA_DIR " + terraform_image
}

[private]
default:
    @just --list

# Start the whole stack in the background and wait until it is ready
dev: _env _mountpoints
    {{ compose }} up -d --build
    just wait-ready
    just seed
    @echo "Ready: http://localhost:$({{ compose }} port frontend 3000 | cut -d: -f2)"
    @echo "Log in as vecina@example.test: the Login code appears in the backend's logs ('just logs backend')."
    @echo "Her Public page, /miembros/vecina, shows her Hidden and edited Problems; tendera has one, ciclista none."
    @echo "She has an Avatar; her Problem 1 has three Images, 4 has one with a description, and her Hidden 3 has one."
    @echo "Problem 4 is under three Categories and carries six Tags, 12 is under Otro, 16 under none; 'groseria' is a refused Tag."
    @echo "Problem 1 has three Solutions and 5 none; she may undo a statement on 20, and tendera one on 18; Solution 6 is Hidden, hers, 4 is posted by nobody, and her 2 has two Images."
    @echo "Solutions have Categories, Tags and Votes of their own; 12 is under no Category, and 15 was posted together with Problem 26; she voted for 4, 12 and 20."
    @echo "Problem 1 and Solution 2 have Comments in every state, hers Hidden on 1; Problem 4 has more than a page of them, and Problem 11 one with 100 Replies; /problemas/4/comentarios/48 leads to its second page."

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
    # A fresh in-memory database, empty as production's is, and an image store as empty as its
    # bucket, so no picture outlives the rows that pointed at it. The volume is removed by name,
    # as `just db-reset` removes the database's.
    prod rm --stop --force prod prod-db
    project="$({{ compose }} config | sed -n 's/^name: //p')"
    [[ -n "${project}" ]] || { echo "prod-local: cannot read the Compose project's name" >&2; exit 1; }
    docker volume rm --force "${project}_prod-image-store" > /dev/null
    prod up --detach --wait prod-db
    # The production pre-deploy job's command (ADR 0007), in a throwaway container of the same
    # image. The `migrate` job in infra/production/main.tf runs the same `backend migrate`;
    # change both together. When it fails, `set -e` stops here and the web container never starts.
    prod run --rm --no-deps prod backend migrate
    if [[ "${seed}" == true ]]; then
        prod exec -T prod-db psql -v ON_ERROR_STOP=1 --quiet -U postgres -d problem_repo \
            < backend/seeds/dev.sql
        echo "Seeded the sample Problems, Solutions, Members, Votes and Comments."
    fi
    prod up --detach --wait --no-build prod
    url="http://localhost:$(prod port prod 8080 | cut -d: -f2)"
    echo "Ready: ${url}"
    echo "Check it with: just smoke ${url}"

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
    expect '<title>Problemas y Soluciones de la comunidad \| Problem Repository</title>' 'expected <title>'
    expect '<meta name="description" content="[^"]+"' 'meta description'
    expect '<link rel="canonical" href="https?://[^"]+"' 'canonical link'
    expect '<meta property="og:title" content="Problemas y Soluciones de la comunidad"' 'og:title'
    expect '<meta property="og:description" content="[^"]+"' 'og:description'
    expect '<meta property="og:url" content="https?://[^"]+"' 'og:url'
    expect '<meta property="og:type" content="website"' 'og:type'
    expect '<meta property="og:locale" content="es_EC"' 'og:locale'
    expect '<meta property="og:site_name" content="Problem Repository"' 'og:site_name'
    expect '<meta property="og:image" content="https?://[^"]+/og-image\.png"' 'og:image'
    expect '<meta property="og:image:alt" content="[^"]+"' 'og:image:alt'
    echo "smoke: ok: / is 200 with the expected <title> and meta tags"

    status="$(curl -sS -o /dev/null -w '%{http_code}' "${url}/og-image.png")" ||
        fail "/og-image.png did not answer"
    [[ "${status}" == 200 ]] || fail "/og-image.png answered ${status}"
    echo "smoke: ok: /og-image.png, the link preview image, is 200"

    live="$(curl -fsS "${url}/api/health/live")" || fail "/api/health/live did not answer 200"
    [[ "${live}" == *"\"version\":\"${version}\""* ]] ||
        fail "/api/health/live reports ${live}, expected version ${version}"
    echo "smoke: ok: /api/health/live reports version ${version}"

# Press the forms of the site `just prod-local --seed` started, as a browser, and follow each 303
e2e: _env
    #!/usr/bin/env bash
    # Not in `check`: it needs the production image running. CI runs it in a job of its own.
    set -euo pipefail
    port="$({{ compose }} --profile prod port prod 8080)" || {
        echo "e2e: no prod-local stack is running; start it with 'just prod-local --seed'" >&2
        exit 1
    }
    e2e/run.sh "http://localhost:${port##*:}" {{ compose }} --profile prod

# Run every check CI runs
check: check-backend check-frontend check-workflows check-infra check-docs

# Backend: no api test file writes SQL outside its shared module but the schema tests, on the
# check's allowlist (spec #387), and no api source file writes an outcome code by hand (ADR 0028),
# with shellcheck on both checks and their tests against fixtures; the database server has
# production's locale (ADR 0023), formatting, clippy with the workspace lints, tests, fresh
# `.sqlx/` offline data, dependency licenses, bans and sources (`deny.toml`), squawk on the
# migrations the branch adds.
# Clippy and the tests build offline from the committed `.sqlx/`, locally and in CI alike.
[working-directory('backend')]
check-backend: _mountpoints && _lint-new-migrations
    docker run --rm --volume "$PWD:/mnt:ro" --workdir /mnt {{ shellcheck_image }} \
        scripts/*.sh scripts/tests/run.sh
    scripts/write-sql-check.sh
    scripts/outcome-code-check.sh
    scripts/tests/run.sh
    {{ backend }} env SQLX_OFFLINE=true cargo run --locked --quiet --bin check-database-locale
    {{ backend }} cargo fmt --all --check
    {{ backend }} env SQLX_OFFLINE=true cargo clippy --workspace --all-targets --locked -- -D warnings
    {{ backend }} env SQLX_OFFLINE=true cargo test --workspace --locked
    {{ backend }} sh -c '{{ sqlx_scratch_db }} && cargo sqlx prepare --workspace --check'
    {{ backend }} cargo deny --locked check --hide-inclusion-graph licenses bans sources

# squawk on the migrations added since the branch left MIGRATIONS_BASE (default origin/main),
# committed or not. Migrations already on main are immutable (ADR 0007), so they are not linted.
[private]
[working-directory('backend')]
_lint-new-migrations:
    #!/usr/bin/env bash
    set -euo pipefail
    base_ref="${MIGRATIONS_BASE:-origin/main}"
    base="$(git merge-base "${base_ref}" HEAD)" ||
        { echo "squawk: cannot find ${base_ref}; set MIGRATIONS_BASE to the branch's base" >&2; exit 1; }
    mapfile -t migrations < <(
        {
            git diff --name-only --diff-filter=A --relative "${base}" -- migrations
            git ls-files --others --exclude-standard -- migrations
        } | grep '\.sql$' | sort -u || true
    )
    if [[ "${#migrations[@]}" -eq 0 ]]; then
        echo "squawk: no new migrations"
        exit 0
    fi
    {{ backend }} squawk "${migrations[@]}"

# RustSec advisories against `Cargo.lock`. Not in `check`: a new advisory would fail unrelated
# branches. CI runs it on pull requests that change `Cargo.lock`, and daily on main.
[working-directory('backend')]
check-advisories: _mountpoints
    {{ backend }} cargo deny --locked check advisories

# Frontend: generated API types in step with `backend/openapi.json`, no Route Handlers or Server
# Functions (ADR 0001), ESLint, Prettier, TypeScript, the production build
[working-directory('frontend')]
check-frontend: _mountpoints
    {{ frontend }} pnpm install --frozen-lockfile
    {{ frontend }} pnpm check:api
    {{ frontend }} pnpm check:render-only
    {{ frontend }} pnpm lint
    {{ frontend }} pnpm format:check
    {{ frontend }} pnpm typecheck
    {{ frontend }} pnpm build

# GitHub workflows: actionlint, then zizmor's security audits (supply-chain decision #24). zizmor
# also runs its online audits when GH_TOKEN is set, as it is in CI. Then the Renovate config:
# `renovate-config-validator --strict`, and a manager for every `# renovate:` annotation git
# tracks. Then the issue forms and the issue chooser config in .github/ISSUE_TEMPLATE/ against
# GitHub's issue-form and issue-config schemas. Last, shellcheck on the workflows' scripts under
# .github/scripts/ and their tests (pr-title.sh's title rules, renovate-check.sh against fixture
# repos, issue-forms-check.sh against fixture forms), and on the site check's scripts under e2e/,
# which CI's `e2e` job runs. docs-check.py, also under .github/scripts/, is `check-docs`'s.
check-workflows:
    docker run --rm --volume "$PWD:/repo:ro" --workdir /repo {{ actionlint_image }} -color
    docker run --rm --volume "$PWD:/repo:ro" --workdir /repo --env GH_TOKEN {{ zizmor_image }} .
    docker run --rm --volume "$PWD:/repo:ro" --workdir /repo --entrypoint bash {{ renovate_image }} \
        .github/scripts/renovate-check.sh
    CHECK_JSONSCHEMA_IMAGE={{ check_jsonschema_image }} .github/scripts/issue-forms-check.sh
    docker run --rm --volume "$PWD:/mnt:ro" --workdir /mnt {{ shellcheck_image }} \
        .github/scripts/*.sh .github/scripts/tests/run.sh e2e/*.sh
    RENOVATE_IMAGE={{ renovate_image }} CHECK_JSONSCHEMA_IMAGE={{ check_jsonschema_image }} \
        .github/scripts/tests/run.sh

# Docs: every relative link and heading anchor in the Markdown files git tracks resolves (a new
# file counts once it is staged), and every `just <recipe>` quoted in README.md, CONTRIBUTING.md
# and AGENTS.md is a recipe `just --summary` lists. External URLs are not checked: the check and
# its tests (`.github/scripts/tests/test_docs_check.py`) run in the Python image with no network.
check-docs:
    git ls-files -z | \
        docker run --rm --interactive --network none --volume "$PWD:/repo:ro" --workdir /repo \
        --env PYTHONDONTWRITEBYTECODE=1 --env RECIPES="$(just --summary)" {{ python_image }} \
        python3 .github/scripts/docs-check.py
    docker run --rm --network none --volume "$PWD:/repo:ro" --workdir /repo \
        --env PYTHONDONTWRITEBYTECODE=1 {{ python_image }} \
        python3 -m unittest discover -s .github/scripts/tests -p 'test_*.py'

# Terraform: formatting, then `validate` and `terraform test` on every root under infra/. The tests
# run against `mock_provider` blocks, so no root needs credentials or its backend. Last, shellcheck
# on infra/'s shell scripts (the workflows' steps and the bootstrap wizard) and their
# tests against fixtures.
[working-directory('infra')]
check-infra:
    #!/usr/bin/env bash
    set -euo pipefail
    # A data directory of the checks' own, under each root's git-ignored `.terraform/`: a root
    # initialized against its GCS backend (the bootstrap wizard's) records it in `.terraform/`,
    # and `init -backend=false` would then need credentials to load it.
    export TF_DATA_DIR=.terraform/check
    # CI runs Terraform natively, so check the image's tag here rather than through the image.
    [[ "{{ terraform_image }}" == "hashicorp/terraform:$(< .terraform-version)@"* ]] || {
        echo "terraform_image in the justfile is not tagged with infra/.terraform-version's version" >&2
        exit 1
    }
    {{ terraform }} fmt -check -recursive -diff
    roots="$(just _infra-roots)"
    [[ -n "${roots}" ]] || { echo "no Terraform root under infra/" >&2; exit 1; }
    for root in ${roots}; do
        echo "check-infra: ${root}"
        {{ terraform }} -chdir="${root}" init -backend=false -input=false -lockfile=readonly
        {{ terraform }} -chdir="${root}" validate
        {{ terraform }} -chdir="${root}" test
        just _infra-refused "${root}"
    done
    echo "check-infra: the infra scripts"
    docker run --rm --volume "$PWD:/mnt:ro" --workdir /mnt {{ shellcheck_image }} \
        bootstrap-wizard.sh scripts/*.sh scripts/tests/run.sh
    scripts/tests/run.sh

# `--dry-run` prints every step and runs nothing, `--from <step>` resumes, `--help` lists the steps.
# Walk through the one-time production setup (spec #32), step by step
[positional-arguments]
bootstrap-wizard *args:
    infra/bootstrap-wizard.sh "$@"

# Fail when a Sevalla CI key in infra/access/ expires within 30 days. scheduled.yml runs it weekly.
[working-directory('infra')]
check-key-expiry:
    scripts/key-expiry.sh access/main.tf

# The test files under a root's tests/refused/ must fail: each passes only when Terraform refuses
# its plan with the message on its `# refused-with:` line, as it does a destroy of a
# prevent_destroy resource. `terraform test` itself has no way to expect an error.
[private]
[working-directory('infra')]
_infra-refused root:
    #!/usr/bin/env bash
    set -euo pipefail
    shopt -s nullglob
    for file in {{ quote(root) }}/tests/refused/*.tftest.hcl; do
        expected="$(sed -n 's/^# refused-with: //p' "${file}")"
        [[ -n "${expected}" ]] || { echo "${file} has no '# refused-with:' line" >&2; exit 1; }
        echo "check-infra: ${file} must be refused with: ${expected}"
        # -json keeps each diagnostic on one line, unwrapped.
        if output="$({{ terraform }} -chdir={{ quote(root) }} test -json -test-directory=tests/refused \
            -filter="tests/refused/${file##*/}")"; then
            echo "${file} passed, but Terraform must refuse it" >&2
            exit 1
        fi
        grep -qF -- "${expected}" <<<"${output}" || {
            echo "${file} failed, but not with: ${expected}" >&2
            echo "${output}" >&2
            exit 1
        }
    done

# Rewrite every root's `.terraform.lock.hcl` from its exact provider pins, hashed for each
# platform contributors and CI run on (supply-chain decision #24). Run it after bumping a pin.
[working-directory('infra')]
lock-infra:
    #!/usr/bin/env bash
    set -euo pipefail
    roots="$(just _infra-roots)"
    [[ -n "${roots}" ]] || { echo "no Terraform root under infra/" >&2; exit 1; }
    for root in ${roots}; do
        {{ terraform }} -chdir="${root}" providers lock \
            -platform=linux_amd64 -platform=darwin_arm64 -platform=linux_arm64
    done

# The root modules: the directories directly under infra/ that hold `.tf` files.
[private]
[working-directory('infra')]
_infra-roots:
    #!/usr/bin/env bash
    set -euo pipefail
    for dir in */; do
        if compgen -G "${dir}*.tf" > /dev/null; then
            echo "${dir%/}"
        fi
    done

# Write the generated files to the checkout: `.sqlx/`, `openapi.json` and the TS API types
gen: gen-backend gen-frontend

# The `.sqlx/` offline data for sqlx's query macros, then the API contract `openapi.json`
[private]
[working-directory('backend')]
gen-backend: _mountpoints
    {{ backend }} sh -c '{{ sqlx_scratch_db }} && cargo sqlx prepare --workspace'
    {{ backend }} env SQLX_OFFLINE=true cargo run --locked --bin openapi

# The TS API types the typed client in `lib/api/client.ts` uses, from `backend/openapi.json`
[private]
[working-directory('frontend')]
gen-frontend: _mountpoints
    {{ frontend }} pnpm install --frozen-lockfile
    {{ frontend }} pnpm gen:api

# The sample pictures are cleaned as an upload is and written to the image store's volume, so
# they run in a backend container. It builds in the watcher's target dir, not `oneshot`, since
# the watcher has built everything but this one binary by the time `just dev` seeds: same
# package, profile and environment, so neither build invalidates the other.
# Load the idempotent dev seed, sample Problems, Solutions, Members, Votes, Images, an Avatar and Comments, into the migrated local database
seed:
    {{ compose }} exec -T db psql -v ON_ERROR_STOP=1 --quiet -U postgres -d problem_repo < backend/seeds/dev.sql
    {{ compose }} run --rm --no-deps backend cargo run --locked --quiet --bin seed-pictures
    @echo "Seeded the sample Problems, Solutions, Members, Votes, Categories, Tags, Images, Avatar and Comments."

# The whole volume and not only the database, so that the server is initialised again with
# compose.yaml's current POSTGRES_INITDB_ARGS: a database created on an old server takes the old
# server's locale (ADR 0023). The volume is removed by name: what `down --volumes <service>`
# removes, this one volume or every one of the project, depends on the Compose version.
# The image store is emptied rather than removed, since the backend may be running with it
# mounted; its pictures go with the rows that pointed at them.
# Erase the local database server and the pictures, and rebuild it from scratch: migrations, then the dev seed
[working-directory('backend')]
db-reset: _env _mountpoints
    #!/usr/bin/env bash
    set -euo pipefail
    {{ compose }} run --rm --no-deps --build backend find /srv/images -mindepth 1 -delete
    {{ compose }} rm --stop --force db
    project="$({{ compose }} config | sed -n 's/^name: //p')"
    [[ -n "${project}" ]] || { echo "db-reset: cannot read the Compose project's name" >&2; exit 1; }
    docker volume rm --force "${project}_db-data"
    {{ compose }} up -d --wait db
    {{ backend }} cargo run --locked --bin backend -- migrate
    just seed

[private]
_env:
    @[ -f .env ] || cp .env.example .env

# Create the directories named volumes mount over, so Docker does not create them as root.
[private]
_mountpoints:
    @mkdir -p backend/target frontend/node_modules frontend/.next
