#!/usr/bin/env bash
# RFC 3339 UTC times as seconds since the epoch, for key-expiry.sh and key-age.sh, which source
# this file. Plain bash, so both run the same on Linux and macOS: `date` cannot parse a time
# portably.

# shellcheck disable=SC2034 # read by the scripts that source this file
rfc3339='([0-9]{4})-([0-9]{2})-([0-9]{2})T([0-9]{2}):([0-9]{2}):([0-9]{2})Z'

# Days from 1970-01-01 to a proleptic Gregorian date (Howard Hinnant's days_from_civil).
days_from_civil() {
    local y=$(($1 - ($2 <= 2))) m=$2 d=$3
    local era=$((y / 400))
    local yoe=$((y - era * 400))
    local doy=$(((153 * (m > 2 ? m - 3 : m + 9) + 2) / 5 + d - 1))
    local doe=$((yoe * 365 + yoe / 4 - yoe / 100 + doy))
    echo $((era * 146097 + doe - 719468))
}

# epoch_of <time>: seconds since the epoch of an RFC 3339 UTC time, or failure when it is not one.
epoch_of() {
    [[ "$1" =~ ^${rfc3339}$ ]] && epoch_of_match
}

# Seconds since the epoch of the time `rfc3339` last matched, in BASH_REMATCH[1..6], or failure
# when it names no real time (2027-02-30, 24:00:00).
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
