#!/usr/bin/env bash
# The weekly key-expiry check (spec #32): fails when any Sevalla CI key in infra/access/ expires
# within 30 days, so CI never breaks on an expired key. Rotate a flagged key as main.tf says.
#
# usage: key-expiry.sh <file> [now]
#   file  infra/access/main.tf, where each key's expires_at is a literal on its own line,
#         `expires_at = "YYYY-MM-DDTHH:MM:SSZ"` (its expiry_is_a_literal test keeps it so)
#   now   an RFC 3339 UTC time like the literals; the current time when absent (the tests fix it)
#
# Plain bash, date math included, so it runs the same on Linux and macOS without Terraform.
set -euo pipefail

# shellcheck source=scripts/rfc3339.sh
source "$(dirname "${BASH_SOURCE[0]}")/rfc3339.sh"

warning_days=30
literal="\"${rfc3339}\""

usage() {
    echo "usage: key-expiry.sh <file> [now]" >&2
    exit 2
}
(($# >= 1 && $# <= 2)) || usage
file="$1"
now="${2:-$(date -u +%Y-%m-%dT%H:%M:%SZ)}"

if ! [[ "\"${now}\"" =~ ^${literal}$ ]] || ! now_epoch="$(epoch_of_match)"; then
    echo "key-expiry: now must be like 2027-01-01T00:00:00Z, got ${now}" >&2
    exit 2
fi
[[ -r "${file}" ]] || { echo "key-expiry: cannot read ${file}" >&2; exit 2; }

deadline=$((now_epoch + warning_days * 86400))
keys=0
problems=0
key="(unnamed key)"
line_number=0
while IFS= read -r line || [[ -n "${line}" ]]; do
    line_number=$((line_number + 1))
    if [[ "${line}" =~ ^resource[[:space:]]+\"[^\"]+\"[[:space:]]+\"([^\"]+)\" ]]; then
        key="${BASH_REMATCH[1]}"
    # The key's own name, when the block gives one, names it in the report.
    elif [[ "${line}" =~ ^[[:space:]]*name[[:space:]]*=[[:space:]]*\"([^\"]+)\" ]]; then
        key="${BASH_REMATCH[1]}"
    fi
    [[ "${line}" =~ ^[[:space:]]*expires_at[[:space:]]*= ]] || continue
    keys=$((keys + 1))
    if ! [[ "${line}" =~ ^[[:space:]]*expires_at[[:space:]]*=[[:space:]]*${literal}[[:space:]]*$ ]] ||
        ! expires_epoch="$(epoch_of_match)"; then
        echo "FAIL: ${file} line ${line_number} (${key}): expires_at is not an RFC 3339 literal like \"2027-01-01T00:00:00Z\"" >&2
        problems=$((problems + 1))
        continue
    fi
    expires="${line#*\"}"
    expires="${expires%%\"*}"
    days_left=$(((expires_epoch - now_epoch) / 86400))
    if ((expires_epoch <= now_epoch)); then
        echo "FAIL: ${key} expired at ${expires}; rotate it now" >&2
        problems=$((problems + 1))
    elif ((expires_epoch <= deadline)); then
        echo "FAIL: ${key} expires ${expires}, in ${days_left} days (within ${warning_days}); rotate it" >&2
        problems=$((problems + 1))
    else
        echo "ok: ${key} expires ${expires}, in ${days_left} days"
    fi
done < "${file}"

if ((keys == 0)); then
    echo "key-expiry: no expires_at line in ${file}" >&2
    exit 1
fi
if ((problems > 0)); then
    echo "key-expiry: ${problems} of ${keys} keys need attention; rotation is in infra/access/main.tf's header" >&2
    exit 1
fi
