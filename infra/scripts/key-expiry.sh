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

warning_days=30
literal='"([0-9]{4})-([0-9]{2})-([0-9]{2})T([0-9]{2}):([0-9]{2}):([0-9]{2})Z"'

usage() {
    echo "usage: key-expiry.sh <file> [now]" >&2
    exit 2
}
(($# >= 1 && $# <= 2)) || usage
file="$1"
now="${2:-$(date -u +%Y-%m-%dT%H:%M:%SZ)}"

# Days from 1970-01-01 to a proleptic Gregorian date (Howard Hinnant's days_from_civil).
days_from_civil() {
    local y=$(($1 - ($2 <= 2))) m=$2 d=$3
    local era=$((y / 400))
    local yoe=$((y - era * 400))
    local doy=$(((153 * (m > 2 ? m - 3 : m + 9) + 2) / 5 + d - 1))
    local doe=$((yoe * 365 + yoe / 4 - yoe / 100 + doy))
    echo $((era * 146097 + doe - 719468))
}

# Seconds since the epoch of the RFC 3339 literal in BASH_REMATCH[1..6], or failure when it names
# no real time (2027-02-30, 24:00:00).
epoch_of_match() {
    local y=$((10#${BASH_REMATCH[1]})) m=$((10#${BASH_REMATCH[2]})) d=$((10#${BASH_REMATCH[3]}))
    local hh=$((10#${BASH_REMATCH[4]})) mm=$((10#${BASH_REMATCH[5]})) ss=$((10#${BASH_REMATCH[6]}))
    local month_days=(0 31 28 31 30 31 30 31 31 30 31 30 31)
    if ((y % 4 == 0 && (y % 100 != 0 || y % 400 == 0))); then
        month_days[2]=29
    fi
    ((m >= 1 && m <= 12 && d >= 1 && d <= month_days[m] && hh < 24 && mm < 60 && ss < 60)) || return 1
    echo $(($(days_from_civil "${y}" "${m}" "${d}") * 86400 + hh * 3600 + mm * 60 + ss))
}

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
