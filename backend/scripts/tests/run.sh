#!/usr/bin/env bash
# write-sql-check.sh against fixtures: each directory under fixtures/ holds a `tests` directory
# standing in for the api crate's and the `allowlist.txt` the check reads with it.
# `just check-backend` runs it, after the check itself on the real tests and allowlist.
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

if ((failures > 0)); then
    echo "${failures} check(s) failed" >&2
    exit 1
fi
echo "every write-sql-check test passed"
