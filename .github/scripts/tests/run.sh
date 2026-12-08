#!/usr/bin/env bash
# The .github scripts against fixed inputs: pr-title.sh with titles that must pass and titles
# that must fail with the rule they break. `just check-workflows` runs it.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
scripts="${here%/tests}"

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

if ((failures > 0)); then
    echo "${failures} check(s) failed" >&2
    exit 1
fi
echo "Every .github script check passed."
