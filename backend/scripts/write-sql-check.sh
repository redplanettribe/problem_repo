#!/usr/bin/env bash
# The check on write SQL in the api crate's tests (spec #387): SQL that writes a table lives in
# the shared test module, tests/common/, so a schema change lands there once. It fails on
# `INSERT INTO`, `UPDATE ` or `DELETE FROM` anywhere in a line of a test file outside
# tests/common/, unless the allowlist names the file.
# The allowlist only shrinks: it fails too on an entry whose file is gone or holds no write SQL,
# so an entry is removed in the change that moves the file's last statement.
# `just check-backend` runs it; its tests are tests/run.sh, against fixtures/.
#
# usage: write-sql-check.sh [tests] [allowlist]
#   tests      the test directory; backend/crates/api/tests when absent
#   allowlist  one path per line, relative to `tests`, `#` comments and blank lines ignored;
#              backend/scripts/write-sql-allowlist.txt when absent
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
(($# <= 2)) || { echo "usage: write-sql-check.sh [tests] [allowlist]" >&2; exit 2; }
tests="${1:-${here}/../crates/api/tests}"
allowlist="${2:-${here}/write-sql-allowlist.txt}"
[[ -d "${tests}" ]] || { echo "write-sql-check: no directory ${tests}" >&2; exit 2; }
[[ -r "${allowlist}" ]] || { echo "write-sql-check: cannot read ${allowlist}" >&2; exit 2; }

statements='INSERT INTO|UPDATE |DELETE FROM'
# The allowlist's name as a reader finds it, from the repository's root when it is in one.
shown="${allowlist}"
if root="$(git -C "$(dirname "${allowlist}")" rev-parse --show-toplevel 2>/dev/null)"; then
    absolute="$(cd "$(dirname "${allowlist}")" && pwd)/$(basename "${allowlist}")"
    shown="${absolute#"${root}"/}"
fi

# The allowlist's entries, one per line; plain bash 3, as macOS ships it, has no associative array.
allowed="$(sed -e 's/#.*//' -e 's/[[:space:]]//g' -e '/^$/d' "${allowlist}" | sort -u)"
is_allowed() {
    grep -qxF -- "$1" <<<"${allowed}"
}

failures=0

# Every test file outside the shared module, as a path relative to `tests`.
while IFS= read -r -d '' file; do
    file="${file#./}"
    ! is_allowed "${file}" || continue
    while IFS= read -r match; do
        echo "write-sql-check: ${file}:${match%%:*} writes SQL: ${match#*:}" >&2
        failures=$((failures + 1))
    done < <(grep -nE -- "${statements}" "${tests}/${file}" || true)
done < <(cd "${tests}" && find . -path ./common -prune -o -type f -name '*.rs' -print0 | sort -z)

entries=0
while IFS= read -r file; do
    [[ -n "${file}" ]] || continue
    entries=$((entries + 1))
    if [[ ! -f "${tests}/${file}" ]]; then
        echo "write-sql-check: ${shown} names ${file}, which no longer exists; remove the entry" >&2
        failures=$((failures + 1))
    elif ! grep -qE -- "${statements}" "${tests}/${file}"; then
        echo "write-sql-check: ${shown} names ${file}, which no longer writes SQL; remove the entry" >&2
        failures=$((failures + 1))
    fi
done <<<"${allowed}"

if ((failures > 0)); then
    echo "write-sql-check: move each statement into a helper of the shared test module," \
        "tests/common/, and call it from the test; never add a file to ${shown}," \
        "which only shrinks" >&2
    exit 1
fi
echo "write-sql-check: no test file outside tests/common/ writes SQL but the ${entries} on ${shown}"
