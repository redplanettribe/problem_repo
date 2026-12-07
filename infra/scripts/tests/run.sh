#!/usr/bin/env bash
# The weekly checks' scripts against fixtures: key-expiry.sh with a fixed `now`, dns-records.sh
# with a fake `dig` that answers from a zone file. `just check-infra` runs it.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
scripts="${here%/tests}"
fixtures="${here}/fixtures"
access="${scripts%/scripts}/access/main.tf"

failures=0
scratch="$(mktemp -d)"
trap 'rm -rf "${scratch}"' EXIT

# expect <pass|fail> <description> <output pattern> -- <command...>
expect() {
    local want="$1" description="$2" pattern="$3"
    [[ "$4" == -- ]] || { echo "expect: '${description}' has no -- before its command" >&2; exit 2; }
    shift 4
    local got=pass output
    output="$("$@" 2>&1)" || got=fail
    if [[ "${got}" != "${want}" ]]; then
        echo "FAIL: ${description}: expected the check to ${want}, it did ${got}:" >&2
        echo "${output}" | sed 's/^/    /' >&2
        failures=$((failures + 1))
    elif ! grep -qE -- "${pattern}" <<<"${output}"; then
        echo "FAIL: ${description}: output has no match for /${pattern}/:" >&2
        echo "${output}" | sed 's/^/    /' >&2
        failures=$((failures + 1))
    else
        echo "ok: ${description}"
    fi
}

key_expiry() {
    "${scripts}/key-expiry.sh" "$@"
}

# key-expiry.sh: fails when any key expires within 30 days of now, passes otherwise.
expect pass "every key is more than 30 days out" 'ci-plan.*2027-03-01' -- \
    key_expiry "${fixtures}/keys.tf" 2027-01-01T00:00:00Z
expect pass "30 days and one second before the first expiry" 'ci-plan' -- \
    key_expiry "${fixtures}/keys.tf" 2027-01-29T23:59:59Z
expect fail "exactly 30 days before an expiry" 'ci-plan.*expires 2027-03-01T00:00:00Z' -- \
    key_expiry "${fixtures}/keys.tf" 2027-01-30T00:00:00Z
expect fail "a week before an expiry, across a month end" 'ci-apply' -- \
    key_expiry "${fixtures}/keys.tf" 2027-05-25T12:00:00Z
expect fail "a key already expired" 'ci-plan.*expired' -- \
    key_expiry "${fixtures}/keys.tf" 2027-03-02T00:00:00Z
expect pass "a leap day is a real date" 'ci-deploy.*2028-02-29' -- \
    key_expiry "${fixtures}/keys.tf" 2026-01-01T00:00:00Z
expect fail "the near-expiry leap-day key, 29 days before" 'ci-deploy' -- \
    key_expiry "${fixtures}/keys.tf" 2028-01-31T00:00:00Z
expect fail "a file with no expires_at" 'no expires_at' -- \
    key_expiry "${fixtures}/no-keys.tf" 2027-01-01T00:00:00Z
expect fail "an expires_at that is not a literal" 'line 9 .*ci-apply.*not an RFC 3339 literal' -- \
    key_expiry "${fixtures}/not-a-literal.tf" 2027-01-01T00:00:00Z
expect fail "a malformed now" 'now' -- \
    key_expiry "${fixtures}/keys.tf" yesterday
# The real file: the check reads every key there, whatever the dates.
expect pass "infra/access/main.tf has three readable keys" 'ci-plan.*' -- \
    key_expiry "${access}" 2000-01-01T00:00:00Z
if [[ "$(key_expiry "${access}" 2000-01-01T00:00:00Z | grep -c '^ok:')" != 3 ]]; then
    echo "FAIL: infra/access/main.tf: expected three keys checked" >&2
    failures=$((failures + 1))
fi

# dns-records.sh: a fake dig answers `dig +short <type> <name>` from ${FAKE_ZONE}, one
# "<type> <name> <answer>" per line, as dig prints answers (TXT quoted, maybe in chunks).
mkdir -p "${scratch}/bin"
cat > "${scratch}/bin/dig" <<'DIG'
#!/usr/bin/env bash
set -euo pipefail
args=()
for arg in "$@"; do
    [[ "${arg}" == +* ]] || args+=("${arg}")
done
while IFS=' ' read -r type name answer; do
    if [[ "${type}" == "${args[0]}" && "${name}" == "${args[1]}" ]]; then
        echo "${answer}"
    fi
done < "${FAKE_ZONE}"
DIG
chmod +x "${scratch}/bin/dig"

zone() {
    printf '%s\n' "$@" > "${scratch}/zone"
}
dns_records() {
    PATH="${scratch}/bin:${PATH}" FAKE_ZONE="${scratch}/zone" "${scripts}/dns-records.sh" "$@"
}

good=(
    'TXT _cf-custom-hostname.soluciones.redplanettribe.org "ownership-token"'
    'TXT _acme-challenge.soluciones.redplanettribe.org "acme-token"'
    'A soluciones.redplanettribe.org 203.0.113.10'
)
zone "${good[@]}"
expect pass "every record matches the output" '_acme-challenge.*acme-token' -- \
    dns_records "${fixtures}/dns-records.tsv"
zone "${good[0]}" 'TXT _acme-challenge.soluciones.redplanettribe.org "acme-" "token"' "${good[2]}"
expect pass "a TXT answer split into chunks" '_acme-challenge' -- \
    dns_records "${fixtures}/dns-records.tsv"
zone "${good[0]}" "${good[2]}"
expect fail "the _acme-challenge record is deleted" '_acme-challenge.*expected acme-token, found nothing' -- \
    dns_records "${fixtures}/dns-records.tsv"
zone "${good[0]}" "${good[1]}" 'A soluciones.redplanettribe.org 198.51.100.7'
expect fail "the A record points elsewhere" 'soluciones.redplanettribe.org.*198.51.100.7' -- \
    dns_records "${fixtures}/dns-records.tsv"
zone "${good[@]}" 'A soluciones.redplanettribe.org 198.51.100.7'
expect fail "an extra A record next to the expected one" 'soluciones.redplanettribe.org.*198.51.100.7' -- \
    dns_records "${fixtures}/dns-records.tsv"
printf 'CNAME\twww.redplanettribe.org\ttarget.example.net.\n' > "${scratch}/cname.tsv"
zone 'CNAME www.redplanettribe.org target.example.net.'
expect pass "a CNAME answer and value with trailing dots" 'www.redplanettribe.org is target.example.net$' -- \
    dns_records "${scratch}/cname.tsv"
zone 'CNAME www.redplanettribe.org other.example.net.'
expect fail "a CNAME pointing elsewhere" 'expected target.example.net, found other.example.net' -- \
    dns_records "${scratch}/cname.tsv"
zone "${good[@]}"
expect fail "an empty dns_records output" 'no DNS records' -- \
    dns_records /dev/null
printf 'TXT\tonly-two-fields\n' > "${scratch}/bad.tsv"
expect fail "a malformed record line" 'line 1' -- \
    dns_records "${scratch}/bad.tsv"

if ((failures > 0)); then
    echo "${failures} weekly check test(s) failed" >&2
    exit 1
fi
echo "All weekly check tests passed."
