#!/usr/bin/env bash
# The checks of this directory's parent against fixtures. For write-sql-check.sh, each directory
# under fixtures/ but outcome-codes/ holds a `tests` directory standing in for the api crate's and
# the `allowlist.txt` the check reads with it. For outcome-code-check.sh, each directory under
# fixtures/outcome-codes/ stands in for the api crate's `src`.
# `just check-backend` runs it, after the checks themselves on the real crate.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
scripts="${here%/tests}"
fixtures="${here}/fixtures"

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

# check <fixture>: write-sql-check.sh on the fixture's tests and allowlist.
check() {
    "${scripts}/write-sql-check.sh" "${fixtures}/$1/tests" "${fixtures}/$1/allowlist.txt"
}

# What a failure tells the contributor to do, and the allowlist it names.
advice='move each statement into a helper of the shared test module, tests/common/.*backend/scripts/tests/fixtures/[a-z-]+/allowlist.txt'

expect pass "the shared module and an allowlisted file write, another only reads" \
    'but the 1 on backend/scripts/tests/fixtures/clean/allowlist.txt' -- \
    check clean
expect fail "an INSERT INTO in a file not on the allowlist" \
    'new.rs:2 writes SQL:     query\("INSERT INTO problems' -- \
    check insert
expect fail "an UPDATE in a file not on the allowlist" 'new.rs:2 writes SQL: .*UPDATE sessions' -- \
    check update
expect fail "a DELETE FROM in a file not on the allowlist" 'new.rs:2 writes SQL: .*DELETE FROM votes' -- \
    check delete
expect fail "a statement in the middle of a line" 'new.rs:1 writes SQL: let sql = format!\("WITH gone AS \(DELETE FROM' -- \
    check mid-line
expect fail "a statement in a directory under the tests" 'hosts/new.rs:1 writes SQL' -- \
    check nested
for fixture in insert update delete mid-line nested; do
    expect fail "the failure of ${fixture} says where the statement goes and names the allowlist" \
        "${advice}" -- check "${fixture}"
done
expect fail "an allowlist entry whose file is gone" \
    'allowlist.txt names moved.rs, which no longer exists; remove the entry' -- \
    check gone
expect fail "an allowlist entry whose file no longer writes SQL" \
    'allowlist.txt names reads.rs, which no longer writes SQL; remove the entry' -- \
    check no-longer-writes
expect fail "an allowlist entry in the shared module" \
    'names common/mod.rs, which the check never reads; remove the entry' -- \
    check unread
expect fail "an allowlist entry outside the tests" \
    'names ../outside.rs, which the check never reads; remove the entry' -- \
    check unread
if grep -q 'listed.rs' <<<"$(check unread 2>&1 || true)"; then
    echo "FAIL: an entry written with ./ and spaces does not hold its file" >&2
    failures=$((failures + 1))
else
    echo "ok: an entry written with ./ and spaces holds its file"
fi
expect fail "a test directory that does not exist" 'no directory' -- \
    "${scripts}/write-sql-check.sh" "${fixtures}/none/tests" "${fixtures}/clean/allowlist.txt"

# codes <fixture>: outcome-code-check.sh on the fixture's source.
codes() {
    "${scripts}/outcome-code-check.sh" "${fixtures}/outcome-codes/$1"
}

expect pass "codes in the redirect helper, in comments and in tests" \
    'only the redirect helper writes an outcome code' -- \
    codes clean
expect fail "an error= written by hand" \
    'problems/new.rs:2 writes an outcome code by hand: .*error=titulo' -- \
    codes error
expect fail "an aviso= written by hand" \
    'problems/new.rs:2 writes an outcome code by hand: .*aviso=publicado' -- \
    codes notice
expect fail "a redirect.rs that is not the shared one" \
    'problems/http/redirect.rs:1 writes an outcome code by hand' -- \
    codes other-redirect
for fixture in error notice; do
    expect fail "the failure of ${fixture} names the redirect helper and the page's set" \
        "see_other_with_code\\(\\) or with_code\\(\\) .*the page's set .*http/outcome_codes.rs" -- \
        codes "${fixture}"
done
for line in 1 2 4; do
    expect fail "a code beside a comment, after an address or an image/*, on line ${line}" \
        "new.rs:${line} writes an outcome code by hand" -- codes after-comments
done
for line in 4 12 20 26 40; do
    expect fail "a code after an item of the tests, on line ${line}" \
        "new.rs:${line} writes an outcome code by hand" -- codes after-tests
done
if grep -q 'error=prueba' <<<"$(codes after-tests 2>&1 || true)"; then
    echo "FAIL: a code inside an item of the tests is refused" >&2
    failures=$((failures + 1))
else
    echo "ok: a code inside an item of the tests is not refused"
fi
expect fail "a source directory that does not exist" 'no directory' -- codes none

if ((failures > 0)); then
    echo "${failures} check(s) failed" >&2
    exit 1
fi
echo "every test of the backend's check scripts passed"
