#!/usr/bin/env bash
# The weekly drift check's DNS half (spec #32): every record infra/production/'s `dns_records`
# output lists must be live at Namecheap with exactly the output's values, so a deleted
# `_acme-challenge` record is caught before Sevalla's certificate renewal fails.
#
# usage: dns-records.sh <records.tsv>
#   records.tsv  one record per line, `<type>\t<name>\t<value>`, from
#                terraform output -json dns_records | jq -r '.[] | [.type, .name, .value] | @tsv'
#
# Each distinct type and name is queried once with `dig +short`; its answers must be the
# output's values for it, no more and no fewer. TXT answers are unquoted and their chunks joined;
# a trailing dot (dig prints `target.` for a CNAME) is dropped on both sides.
set -euo pipefail

(($# == 1)) || { echo "usage: dns-records.sh <records.tsv>" >&2; exit 2; }
file="$1"

records=()
line_number=0
while IFS= read -r line || [[ -n "${line}" ]]; do
    line_number=$((line_number + 1))
    [[ -n "${line}" ]] || continue
    IFS=$'\t' read -r type name value extra <<<"${line}"
    if [[ -z "${type}" || -z "${name}" || -z "${value}" || -n "${extra:-}" ]]; then
        echo "dns-records: ${file} line ${line_number} is not <type>, <name> and <value> separated by tabs" >&2
        exit 2
    fi
    records+=("${type}"$'\t'"${name}"$'\t'"${value%.}")
done < "${file}"

if ((${#records[@]} == 0)); then
    echo "FAIL: dns_records lists no DNS records, so there is nothing to compare; Sevalla returned none for the domain" >&2
    exit 1
fi

# One value per line, sorted, without duplicates.
sorted() {
    LC_ALL=C sort -u
}

# `dig +short` prints a TXT record as one or more quoted chunks: "abc" "def" is abcdef.
unquote_txt() {
    sed -e 's/^"//' -e 's/"$//' -e 's/" "//g'
}

# A name or host answer with its trailing dot dropped, as the output writes it.
without_trailing_dot() {
    sed -e 's/\.$//'
}

problems=0
# The type/name pairs already queried, space-separated: bash 3.2 (macOS) has no associative arrays.
checked=" "
for record in "${records[@]}"; do
    IFS=$'\t' read -r type name _ <<<"${record}"
    [[ "${checked}" != *" ${type}/${name} "* ]] || continue
    checked+="${type}/${name} "

    expected="$(for other in "${records[@]}"; do
        IFS=$'\t' read -r other_type other_name other_value <<<"${other}"
        if [[ "${other_type}" == "${type}" && "${other_name}" == "${name}" ]]; then
            echo "${other_value}"
        fi
    done | sorted)"
    answers="$(dig +short +tries=3 +time=5 "${type}" "${name}")" ||
        { echo "FAIL: dig ${type} ${name} failed" >&2; problems=$((problems + 1)); continue; }
    if [[ "${type}" == TXT ]]; then
        answers="$(unquote_txt <<<"${answers}")"
    else
        answers="$(without_trailing_dot <<<"${answers}")"
    fi
    found="$(sed '/^$/d' <<<"${answers}" | sorted)"

    if [[ "${found}" == "${expected}" ]]; then
        echo "ok: ${type} ${name} is ${expected//$'\n'/, }"
    else
        [[ -n "${found}" ]] || found=nothing
        echo "FAIL: ${type} ${name}: expected ${expected//$'\n'/, }, found ${found//$'\n'/, }" >&2
        problems=$((problems + 1))
    fi
done

if ((problems > 0)); then
    echo "dns-records: ${problems} record(s) differ from the dns_records output; restore them on Namecheap as the README's \"Weekly checks\" says" >&2
    exit 1
fi
