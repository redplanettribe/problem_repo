#!/usr/bin/env bash
# The .github scripts against fixed inputs: pr-title.sh with titles that must pass and titles
# that must fail with the rule they break, and renovate-check.sh against fixture repos.
# `just check-workflows` runs it, with RENOVATE_IMAGE set to the justfile's pinned Renovate image.
# docs-check.py's tests are test_docs_check.py, which `just check-docs` runs.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
scripts="${here%/tests}"

[[ -n "${RENOVATE_IMAGE:-}" ]] || { echo "run.sh: RENOVATE_IMAGE is not set" >&2; exit 2; }

failures=0

# expect <pass|fail> <description> <output pattern> -- <command...>
expect() {
    local want="$1" description="$2" pattern="$3"
    [[ "$4" == -- ]] || { echo "expect: '${description}' has no -- before its command" >&2; exit 2; }
    shift 4
    local got=pass output
    output="$("$@" 2>&1)" || got=fail
    if [[ "${got}" != "${want}" ]]; then
        echo "FAIL: ${description}: expected the check to ${want}, it did ${got}:" >&2
        printf '    %s\n' "${output//$'\n'/$'\n'    }" >&2
        failures=$((failures + 1))
    elif ! grep -qE -- "${pattern}" <<<"${output}"; then
        echo "FAIL: ${description}: output has no match for /${pattern}/:" >&2
        printf '    %s\n' "${output//$'\n'/$'\n'    }" >&2
        failures=$((failures + 1))
    else
        echo "ok: ${description}"
    fi
}

pr_title() {
    PR_TITLE="$1" "${scripts}/pr-title.sh"
}

# pr-title.sh: every allowed type, without a scope and with each allowed scope.
for type in feat fix docs refactor test chore ci build perf; do
    expect pass "type ${type} without a scope" 'is a Conventional Commit' -- \
        pr_title "${type}: add the Problem list"
    for scope in backend frontend infra docs deps; do
        expect pass "type ${type} with scope ${scope}" 'is a Conventional Commit' -- \
            pr_title "${type}(${scope}): add the Problem list"
    done
done
expect pass "a breaking change marker" 'is a Conventional Commit' -- \
    pr_title "feat(backend)!: drop the old Problem route"
expect pass "a breaking change marker without a scope" 'is a Conventional Commit' -- \
    pr_title "refactor!: rename the Solution table"

# Any other type or scope fails, naming the rule it breaks.
expect fail "an unknown type" "^::error title=PR title::.*type 'feature' is not one of: feat, fix, docs, refactor, test, chore, ci, build, perf" -- \
    pr_title "feature: add the Problem list"
expect fail "a type in capitals" "type 'Fix' is not one of" -- \
    pr_title "Fix: the Problem list"
expect fail "an unknown scope" "^::error title=PR title::.*scope 'api' is not one of: backend, frontend, infra, docs, deps" -- \
    pr_title "fix(api): the Problem list"
expect fail "two scopes" "scope 'backend,frontend' is not one of" -- \
    pr_title "fix(backend,frontend): the Problem list"
expect fail "an empty scope" "scope '' is not one of" -- \
    pr_title "fix(): the Problem list"
expect fail "an unknown type and scope" "type 'feature' is not one of.*" -- \
    pr_title "feature(api): add the Problem list"
expect fail "a percent sign in the annotation" "^::error title=PR title::'fix\(100%25\): done' .*scope '100%25'" -- \
    pr_title "fix(100%): done"

# The shape: `<type>(<scope>): <subject>`.
expect fail "no type at all" "must read '<type>\(<scope>\): <subject>'" -- \
    pr_title "Add the Problem list"
expect fail "no space after the colon" "must read '<type>\(<scope>\): <subject>'" -- \
    pr_title "feat:add the Problem list"
expect fail "an empty subject" "must read '<type>\(<scope>\): <subject>'" -- \
    pr_title "feat: "
expect fail "a blank subject" "must read '<type>\(<scope>\): <subject>'" -- \
    pr_title "feat:    "
expect fail "a space before the colon" "must read '<type>\(<scope>\): <subject>'" -- \
    pr_title "feat : add the Problem list"
expect fail "an empty title" "must read '<type>\(<scope>\): <subject>'" -- \
    pr_title ""
expect fail "no PR_TITLE at all" 'PR_TITLE' -- \
    env -u PR_TITLE "${scripts}/pr-title.sh"

# renovate-check.sh in the Renovate image, against fixture repos: each a git repo with a
# Dockerfile pin under a `# renovate:` annotation and the config <config> as .github/renovate.json5.
fixtures="$(mktemp -d)"
trap 'rm -rf "${fixtures}"' EXIT

# renovate_fixture <name> <config> [untracked]: a fixture repo, its config untracked when asked.
renovate_fixture() {
    local repo="${fixtures}/$1"
    mkdir -p "${repo}/.github"
    printf '%s\n' 'FROM debian:trixie' \
        '# renovate: datasource=github-releases depName=casey/just' \
        'ARG JUST_VERSION=1.59.0' >"${repo}/Dockerfile"
    printf '%s\n' "$2" >"${repo}/.github/renovate.json5"
    git -C "${repo}" init --quiet
    git -C "${repo}" add Dockerfile
    [[ "${3:-}" == untracked ]] || git -C "${repo}" add .github/renovate.json5
}

renovate_check() {
    docker run --rm --volume "${fixtures}/$1:/repo:ro" --volume "${scripts}:/scripts:ro" \
        --workdir /repo --entrypoint bash "${RENOVATE_IMAGE}" /scripts/renovate-check.sh
}

renovate_fixture matched "{ extends: ['customManagers:dockerfileVersions'] }"
expect pass "a config whose manager matches every annotation" 'matches all 1 .# renovate:. annotations' -- \
    renovate_check matched

renovate_fixture invalid "{ extends: ['customManagers:dockerfileVersions'], notAnOption: true }"
expect fail "an invalid config" 'notAnOption' -- \
    renovate_check invalid

renovate_fixture migrate "{ extends: ['customManagers:dockerfileVersions'], dependencyDashboard: true }"
expect fail "a config Renovate would migrate" 'migration' -- \
    renovate_check migrate

renovate_fixture unmatched "{}"
expect fail "an annotation no manager matches" '^    Dockerfile casey/just$' -- \
    renovate_check unmatched

renovate_fixture untracked "{ extends: ['customManagers:dockerfileVersions'] }" untracked
expect fail "a config git does not track" 'did not read .github/renovate.json5' -- \
    renovate_check untracked

if ((failures > 0)); then
    echo "${failures} check(s) failed" >&2
    exit 1
fi
echo "Every .github script check passed."
