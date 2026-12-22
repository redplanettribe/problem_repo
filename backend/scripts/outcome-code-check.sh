#!/usr/bin/env bash
# The check on outcome codes written by hand in the api crate (spec #388, ADR 0028): the redirect
# helper, http/redirect.rs, alone writes `error=` and `aviso=`, from the enum of the page's set, so
# every code sent is one a set lists. It fails on either anywhere else in the source,
# outside comments and `#[cfg(test)]` items, whose assertions keep the addresses written out.
# It has no allowlist.
# `just check-backend` runs it; its tests are tests/run.sh, against fixtures/outcome-codes/.
#
# usage: outcome-code-check.sh [src]
#   src  the source directory; backend/crates/api/src when absent
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
(($# <= 1)) || { echo "usage: outcome-code-check.sh [src]" >&2; exit 2; }
src="${1:-${here}/../crates/api/src}"
[[ -d "${src}" ]] || { echo "outcome-code-check: no directory ${src}" >&2; exit 2; }

# Prints `<line>:<text>` for each literal of one file. It leans on the format rustfmt gives, which
# `just check-backend` holds: a comment follows a space or starts the line, an item with a
# body ends on the line that closes it, indented as its attribute is, and one without ends at its
# `;`, however deep a wrapped one leaves it. A comment sign after a space inside a string is read as
# a comment.
# shellcheck disable=SC2016 # awk's fields, not the shell's
scan='
function indentation(text) {
    match(text, /^[ \t]*/)
    return RLENGTH
}
# `text` without its comments; one left open goes on in `in_comment`.
function code(text,    kept, end) {
    kept = ""
    while (text != "") {
        if (in_comment) {
            end = index(text, "*/")
            if (!end) return kept
            text = substr(text, end + 2)
            in_comment = 0
        } else if (match(text, /(^|[ \t])\/[\/*]/)) {
            kept = kept substr(text, 1, RSTART + RLENGTH - 3)
            if (substr(text, RSTART + RLENGTH - 1, 1) == "/") return kept
            text = substr(text, RSTART + RLENGTH)
            in_comment = 1
        } else {
            return kept text
        }
    }
    return kept
}
{
    line = code($0)
    sub(/[ \t]+$/, "", line)
    if (line == "") next
    if (in_test) {
        if (indentation(line) != test_indentation) {
            if (!in_body && line ~ /;$/) in_test = 0
        } else if (line ~ /^[ \t]*\)\]$/) {
            in_body = 0 # The end of an attribute over several lines; the item follows.
        } else if (line ~ /[{(\[]$/) {
            in_body = 1
        } else if (in_body ? line ~ /^[ \t]*[})\]]/ : line ~ /[;},]$/) {
            in_test = 0
        }
        next
    }
    if (line ~ /^[ \t]*#\[cfg\(test\)\]$/) {
        in_test = 1
        in_body = 0
        test_indentation = indentation(line)
        next
    }
    if (line ~ /(error|aviso)=/) print FNR ":" $0
}
'

scanned="$(cd "${src}" && find . -type f -name '*.rs' ! -path ./http/redirect.rs -print |
    sed 's|^\./||' | sort)"
[[ -n "${scanned}" ]] || { echo "outcome-code-check: no Rust file in ${src}" >&2; exit 2; }

failures=0
while IFS= read -r file; do
    found="$(awk "${scan}" "${src}/${file}")"
    [[ -n "${found}" ]] || continue
    while IFS= read -r match; do
        echo "outcome-code-check: ${file}:${match%%:*} writes an outcome code by hand: ${match#*:}" >&2
        failures=$((failures + 1))
    done <<<"${found}"
done <<<"${scanned}"

if ((failures > 0)); then
    echo "outcome-code-check: send the code with see_other_with_code() or with_code() of" \
        "http/redirect.rs, as a variant of the page's set in the feature's http/outcome_codes.rs;" \
        "ARCHITECTURE.md, \"Outcome codes\", says how to add one" >&2
    exit 1
fi
echo "outcome-code-check: only the redirect helper writes an outcome code into an address"
