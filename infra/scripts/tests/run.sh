#!/usr/bin/env bash
# The infra scripts against fixtures: key-expiry.sh and key-age.sh with a fixed `now`, dns-records.sh
# with a fake `dig` that answers from a zone file, image-digest.sh and require-public-image.sh with
# a fake `docker` that answers from a registry file, require-settings.sh, plan.sh and
# production-outputs.sh with a fake `terraform`, bootstrap-wizard.sh with fake terraform, gcloud,
# gh and jq.
# `just check-infra` runs it.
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

# key-age.sh: fails once the SES sending key is older than 365 days.
key_age() {
    "${scripts}/key-age.sh" "$@"
}
expect pass "a young sending key" 'created 2026-12-09T12:00:00Z, 30 days ago' -- \
    key_age 2026-12-09T12:00:00Z 2027-01-08T12:00:00Z
expect pass "a sending key exactly 365 days old" '365 days ago' -- \
    key_age 2026-12-09T12:00:00Z 2027-12-09T12:00:00Z
expect fail "a sending key 365 days and one second old" '365 days ago \(more than 365\); rotate' -- \
    key_age 2026-12-09T12:00:00Z 2027-12-09T12:00:01Z
expect fail "a sending key two years old" '730 days ago' -- \
    key_age 2026-12-09T12:00:00Z 2028-12-08T12:00:00Z
expect pass "a year with a leap day is 366 days, so 365 days end a day early" '365 days ago' -- \
    key_age 2027-12-09T12:00:00Z 2028-12-08T12:00:00Z
expect fail "a creation time that is not one" 'created must be like' -- \
    key_age 'null' 2027-01-01T00:00:00Z
expect fail "a creation time after now" 'after now' -- \
    key_age 2027-01-02T00:00:00Z 2027-01-01T00:00:00Z
expect fail "a creation date that does not exist" 'created must be like' -- \
    key_age 2027-02-30T00:00:00Z 2027-03-01T00:00:00Z
expect fail "no creation time" 'usage' -- key_age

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
printf 'MX\tbounce.login.soluciones.redplanettribe.org\t10 feedback-smtp.us-east-1.amazonses.com\n' > "${scratch}/mx.tsv"
zone 'MX bounce.login.soluciones.redplanettribe.org 10 feedback-smtp.us-east-1.amazonses.com.'
expect pass "an MX answer, priority first, with a trailing dot" 'is 10 feedback-smtp.us-east-1.amazonses.com$' -- \
    dns_records "${scratch}/mx.tsv"
zone 'MX bounce.login.soluciones.redplanettribe.org 20 feedback-smtp.us-east-1.amazonses.com.'
expect fail "an MX record with another priority" 'expected 10 feedback-smtp.us-east-1.amazonses.com, found 20 feedback' -- \
    dns_records "${scratch}/mx.tsv"
zone "${good[@]}"
expect fail "an empty dns_records output" 'no DNS records' -- \
    dns_records /dev/null
printf 'TXT\tonly-two-fields\n' > "${scratch}/bad.tsv"
expect fail "a malformed record line" 'line 1' -- \
    dns_records "${scratch}/bad.tsv"

# image-digest.sh: a fake docker answers `docker buildx imagetools inspect <ref>` from
# ${FAKE_REGISTRY}, one "<ref> <digest>" per line, and fails like the real one on any other ref.
cat > "${scratch}/bin/docker" <<'DOCKER'
#!/usr/bin/env bash
set -euo pipefail
[[ $# -ge 4 && "$1 $2 $3" == "buildx imagetools inspect" ]] || { echo "fake docker: unexpected $*" >&2; exit 2; }
echo "WARNING: a warning on stderr, as buildx may print" >&2
while IFS=' ' read -r ref digest; do
    if [[ "${ref}" == "$4" ]]; then
        printf '{"mediaType":"application/vnd.oci.image.index.v1+json","digest":"%s"}\n' "${digest}"
        exit 0
    fi
done < "${FAKE_REGISTRY}"
echo "ERROR: $4: not found" >&2
exit 1
DOCKER
chmod +x "${scratch}/bin/docker"

image_digest() {
    PATH="${scratch}/bin:${PATH}" FAKE_REGISTRY="${scratch}/registry" "${scripts}/image-digest.sh" "$@"
}

image=ghcr.io/redplanettribe/problem_repo
sha=0123456789abcdef0123456789abcdef01234567
digest="sha256:$(printf 'a%.0s' {1..64})"
printf '%s %s\n' "${image}:sha-${sha}" "${digest}" "${image}:main" "sha256:$(printf 'b%.0s' {1..64})" \
    > "${scratch}/registry"
expect pass "a SHA with an image resolves to its digest" "^digest=${digest}\$" -- \
    image_digest "${image}" "${sha}"
expect pass "an upper-case SHA is the same commit, printed in lower case" "^sha=${sha}\$" -- \
    image_digest "${image}" "$(tr a-f A-F <<<"${sha}")"
expect pass "surrounding whitespace is ignored" "^sha=${sha}\$" -- \
    image_digest "${image}" " ${sha} "
expect fail "a SHA with no image" "no image ${image}:sha-${sha%7}8; only commits" -- \
    image_digest "${image}" "${sha%7}8"
expect fail "a short SHA" 'full 40-character' -- \
    image_digest "${image}" "${sha:0:7}"
expect fail "a SHA that is not hexadecimal" 'full 40-character' -- \
    image_digest "${image}" "${sha:0:39}g"
expect fail "a tag name instead of a SHA" 'full 40-character' -- \
    image_digest "${image}" 'main'
expect fail "shell syntax in the SHA" 'full 40-character' -- \
    image_digest "${image}" "\$(touch ${scratch}/pwned)"
if [[ -e "${scratch}/pwned" ]]; then
    echo "FAIL: shell syntax in the SHA was run" >&2
    failures=$((failures + 1))
fi
printf '%s %s\n' "${image}:sha-${sha}" "not-a-digest" > "${scratch}/registry"
expect fail "a registry answer with no digest" 'no digest' -- \
    image_digest "${image}" "${sha}"

# require-public-image.sh: the same fake docker, keyed by the <image>@<digest> reference.
require_public_image() {
    PATH="${scratch}/bin:${PATH}" FAKE_REGISTRY="${scratch}/registry" "${scripts}/require-public-image.sh" "$@"
}
printf '%s %s\n' "${image}@${digest}" "${digest}" > "${scratch}/registry"
expect pass "a digest the registry answers for anonymously" "^${image}@${digest} is readable anonymously\\.\$" -- \
    require_public_image "${image}@${digest}"
other="sha256:$(printf 'c%.0s' {1..64})"
expect fail "a digest the registry refuses, in a GHCR package" \
    "^::error::If the package is private, .*github.com/redplanettribe > Packages > problem_repo > Package settings" -- \
    require_public_image "${image}@${other}"
expect fail "the refusal names the reference" "^::error::Sevalla cannot pull ${image}@${other}: " -- \
    require_public_image "${image}@${other}"
expect fail "the refusal quotes the registry's whole answer" '^ERROR: .*: not found$' -- \
    require_public_image "${image}@${other}"
expect fail "a tag instead of a digest" 'is not <registry>/<repository>@sha256' -- \
    require_public_image "${image}:main"
expect fail "shell syntax in the reference" 'is not <registry>' -- \
    require_public_image "${image}@sha256:\$(touch ${scratch}/pwned)"
expect fail "no reference" 'usage' -- require_public_image
if [[ -e "${scratch}/pwned" ]]; then
    echo "FAIL: shell syntax in the reference was run" >&2
    failures=$((failures + 1))
fi

# require-settings.sh: names every setting that is unset or empty, with its label.
require_settings() {
    env -u UNSET_SETTING SET_SETTING=value EMPTY_SETTING= "${scripts}/require-settings.sh" "$@"
}
expect pass "every setting is set" 'All settings for the test are set' -- \
    require_settings "the test" SET_SETTING
expect fail "an empty and an unset setting, with a label" \
    '^::error::Settings missing for the test: EMPTY_SETTING UNSET_SETTING \(secret\)$' -- \
    require_settings "the test" SET_SETTING EMPTY_SETTING "UNSET_SETTING (secret)"
expect fail "a setting name that is not one" "'\\\$\\(touch' is not a setting name" -- \
    require_settings "the test" "\$(touch ${scratch}/pwned)"
expect fail "no setting" 'usage' -- require_settings "the test"

# plan.sh and production-outputs.sh: a fake terraform plans with the exit status ${FAKE_PLAN_STATUS},
# saving "planned <its arguments>" as the plan, shows a plan file, and has the outputs in
# ${FAKE_OUTPUTS}, one "<name> <value>" per line, failing like the real one on any other name.
mkdir -p "${scratch}/tf-bin"
cat > "${scratch}/tf-bin/terraform" <<'TERRAFORM'
#!/usr/bin/env bash
set -euo pipefail
case "$1" in
    plan)
        for arg in "$@"; do
            [[ "${arg}" != -out=* ]] || echo "planned $*" > "${arg#-out=}"
        done
        exit "${FAKE_PLAN_STATUS}"
        ;;
    show)
        [[ "$2" == -no-color ]] || { echo "fake terraform: show without -no-color" >&2; exit 2; }
        cat "$3"
        ;;
    output)
        [[ "$2" == -raw ]] || { echo "fake terraform: output without -raw" >&2; exit 2; }
        while IFS=' ' read -r name value; do
            if [[ "${name}" == "$3" ]]; then
                printf '%s' "${value}"
                exit 0
            fi
        done < "${FAKE_OUTPUTS}"
        echo "Error: Output \"$3\" not found" >&2
        exit 1
        ;;
    *) echo "fake terraform: unexpected $*" >&2; exit 2 ;;
esac
TERRAFORM
chmod +x "${scratch}/tf-bin/terraform"

summary="${scratch}/summary.md"
# plan <status> <plan.sh arguments...>
plan() {
    local status="$1"
    shift
    : > "${summary}"
    PATH="${scratch}/tf-bin:${PATH}" FAKE_PLAN_STATUS="${status}" GITHUB_STEP_SUMMARY="${summary}" \
        "${scripts}/plan.sh" "$@"
}
expect pass "a plan with no changes" '' -- plan 0 "${scratch}/a.tfplan" plan -lock=false
if ! grep -qx '### <code>production</code> plan: No changes' "${summary}" ||
    ! grep -q '^planned plan -input=false -detailed-exitcode -out=.*a.tfplan -lock=false$' "${summary}"; then
    echo "FAIL: the summary of a plan with no changes:" >&2
    sed 's/^/    /' "${summary}" >&2
    failures=$((failures + 1))
fi
status=0
plan 2 "${scratch}/b.tfplan" apply >/dev/null 2>&1 || status=$?
if [[ "${status}" != 2 ]] || ! grep -qx '### <code>production</code> apply: Changes' "${summary}" ||
    ! grep -q '^planned plan' "${scratch}/b.tfplan"; then
    echo "FAIL: a plan with changes exits 2, saves the plan and says Changes (exit ${status}):" >&2
    sed 's/^/    /' "${summary}" >&2
    failures=$((failures + 1))
else
    echo "ok: a plan with changes exits 2, saves the plan and says Changes"
fi
expect fail "a failed plan" '^::error::terraform plan failed' -- plan 1 "${scratch}/c.tfplan" plan
if [[ -s "${summary}" ]]; then
    echo "FAIL: a failed plan wrote the job summary" >&2
    failures=$((failures + 1))
fi
expect fail "no job summary to write" 'GITHUB_STEP_SUMMARY' -- \
    env -u GITHUB_STEP_SUMMARY PATH="${scratch}/tf-bin:${PATH}" FAKE_PLAN_STATUS=0 \
    "${scripts}/plan.sh" "${scratch}/d.tfplan" plan

# production_outputs <outputs file content>
production_outputs() {
    printf '%s' "$1" > "${scratch}/outputs"
    PATH="${scratch}/tf-bin:${PATH}" FAKE_OUTPUTS="${scratch}/outputs" "${scripts}/production-outputs.sh"
}
both_outputs=$'application_id app-123\nsite_url https://example.test\n'
expect pass "both outputs, ready for GITHUB_OUTPUT" '^site-url=https://example.test$' -- \
    production_outputs "${both_outputs}"
if [[ "$(production_outputs "${both_outputs}" 2>/dev/null)" != \
    $'application-id=app-123\nsite-url=https://example.test' ]]; then
    echo "FAIL: production-outputs.sh printed more or less than its two lines" >&2
    failures=$((failures + 1))
fi
expect fail "a missing output" 'Output "site_url" not found' -- \
    production_outputs $'application_id app-123\n'
expect fail "an empty output" '^::error::infra/production/ has no application_id or site_url' -- \
    production_outputs $'application_id app-123\nsite_url\n'
if [[ -n "$(production_outputs $'application_id app-123\nsite_url\n' 2>/dev/null)" ]]; then
    echo "FAIL: production-outputs.sh printed to stdout, so GITHUB_OUTPUT, on a failure" >&2
    failures=$((failures + 1))
fi

# bootstrap-wizard.sh, copied into a scratch infra/ with fake terraform, gcloud, gh, curl and jq that
# log their arguments to ${WIZ_LOG}. Every value a fake hands out as secret (the GCP token and the key
# tokens) and the broad key carry ${WIZ_NONCE}, so a search for the nonce finds any copy on disk.
# The fake gh and curl log what they read on stdin in rot13, never in clear. The production state
# is empty until a production apply adds sevalla_application.app (the file ${WIZ_APP_STATE}), and
# holds sevalla_application_process.web once the file ${WIZ_WEB_STATE} exists, which an import
# creates. Sevalla's API lists the web process web-1 of the application app-1, two web processes
# when ${WIZ_CURL_WEB} is two, or fails when it is fail.
wiz="${scratch}/wizard"
mkdir -p "${wiz}/infra/bootstrap" "${wiz}/infra/production" "${wiz}/infra/access" "${wiz}/bin"
cp "${scripts%/scripts}/bootstrap-wizard.sh" "${scripts%/scripts}/.terraform-version" "${wiz}/infra/"
export WIZ_LOG="${wiz}/log" WIZ_NONCE="nonce$$x" WIZ_WEB_STATE="${wiz}/web-in-state" WIZ_APP_STATE="${wiz}/app-in-state" WIZ_TF_VERSION
WIZ_TF_VERSION="$(tr -d '[:space:]' < "${wiz}/infra/.terraform-version")"
broad_key="broad-key-${WIZ_NONCE}"
cat > "${wiz}/bin/terraform" <<'FAKE'
#!/usr/bin/env bash
set -euo pipefail
echo "terraform $*" >> "${WIZ_LOG}"
root=""
if [[ "$1" == -chdir=* ]]; then root="${1#-chdir=}"; shift; fi
case "$1" in
    version) printf '{\n  "terraform_version": "%s",\n  "platform": "linux_amd64"\n}\n' "${WIZ_TF_VERSION}" ;;
    output)
        if [[ "$2" == -raw && "$3" == *_token ]]; then
            printf 'tok-%s-%s' "$3" "${WIZ_NONCE}"
        elif [[ "$2" == -raw ]]; then
            printf 'val-%s' "$3"
        else
            echo '[{"type":"TXT","name":"_acme-challenge.soluciones.redplanettribe.org","host":"_acme-challenge.soluciones","value":"acme"}]'
        fi
        ;;
    state)
        if [[ "$2" == list && "${root}" == production ]]; then
            if [[ -e "${WIZ_APP_STATE}" ]]; then echo sevalla_application.app; fi
            if [[ -e "${WIZ_WEB_STATE}" ]]; then echo sevalla_application_process.web; fi
        elif [[ "$2" == list ]]; then echo google_storage_bucket.state; echo google_service_account.tf_plan
        elif [[ "${*: -1}" == sevalla_application.app ]]; then
            printf '    display_name = "problem_repo"\n    id           = "app-1"\n'
        else
            # As the real one prints it: dns_records, a JSON string, comes out as nested HCL with
            # its own `status` key.
            cat <<'DOMAIN'
# sevalla_application_domain.site:
resource "sevalla_application_domain" "site" {
    dns_records    = jsonencode(
        {
            origin       = [
                {
                    name  = "soluciones.redplanettribe.org"
                    type  = "A"
                    value = "172.66.1.228"
                },
            ]
            status       = {
                ssl          = "active"
                verification = "active"
            }
        }
    )
    is_primary     = true
    name           = "soluciones.redplanettribe.org"
    status         = "ACTIVE"
}
DOMAIN
        fi
        ;;
    apply | import)
        [[ -n "${GOOGLE_OAUTH_ACCESS_TOKEN:-}" ]] || { echo "fake terraform: no GCP token" >&2; exit 1; }
        if [[ "${root}" != bootstrap && "${SEVALLA_API_KEY:-}" != "broad-key-${WIZ_NONCE}" ]]; then
            echo "fake terraform: $1 in ${root} without the broad key" >&2
            exit 1
        fi
        if [[ "$1" == apply && "${root}" == production ]]; then touch "${WIZ_APP_STATE}"; fi
        if [[ "$1" == import ]]; then
            [[ ! -e "${WIZ_WEB_STATE}" ]] || { echo "fake terraform: $2 is already in the state" >&2; exit 1; }
            touch "${WIZ_WEB_STATE}"
        fi
        ;;
esac
FAKE
cat > "${wiz}/bin/gcloud" <<'FAKE'
#!/usr/bin/env bash
set -euo pipefail
echo "gcloud $*" >> "${WIZ_LOG}"
case "$1 $2" in
    "auth list") echo maintainer@example.com ;;
    "auth print-access-token") printf 'gcp-token-%s\n' "${WIZ_NONCE}" ;;
    "projects describe") echo "$3" ;;
    "storage buckets") exit 1 ;;
esac
FAKE
cat > "${wiz}/bin/gh" <<'FAKE'
#!/usr/bin/env bash
set -euo pipefail
# One write, after stdin is read: in a pipeline the fake terraform logs at the same time.
if [[ "$1" == secret || "$1" == variable ]]; then
    printf 'gh %s\n  stdin in rot13: %s\n' "$*" "$(tr 'a-zA-Z' 'n-za-mN-ZA-M')" >> "${WIZ_LOG}"
else
    echo "gh $*" >> "${WIZ_LOG}"
fi
FAKE
cat > "${wiz}/bin/curl" <<'FAKE'
#!/usr/bin/env bash
set -euo pipefail
printf 'curl %s\n  stdin in rot13: %s\n' "$*" "$(tr 'a-zA-Z' 'n-za-mN-ZA-M')" >> "${WIZ_LOG}"
if [[ "${WIZ_CURL_WEB:-}" == fail ]]; then echo "curl: (22) The requested URL returned error: 401" >&2; exit 22; fi
[[ "${*: -1}" == https://api.sevalla.com/v3/applications/app-1/processes* ]] || exit 22
if [[ "${WIZ_CURL_WEB:-}" == two ]]; then
    echo '{"data":[{"id":"web-1","type":"web"},{"id":"web-2","type":"web"}],"total":2}'
else
    echo '{"data":[{"id":"web-1","type":"web"},{"id":"job-1","type":"job"}],"total":2}'
fi
FAKE
cat > "${wiz}/bin/jq" <<'FAKE'
#!/usr/bin/env bash
echo "jq $*" >> "${WIZ_LOG}"
input="$(cat)"
if [[ "$*" == *'"web"'* ]]; then
    [[ "${input}" != *'"id":"web-1","type":"web"'* ]] || echo web-1
    [[ "${input}" != *'"id":"web-2","type":"web"'* ]] || echo web-2
else
    printf 'TXT\t_acme-challenge.soluciones\tacme\n'
fi
FAKE
chmod +x "${wiz}/bin/"*

wizard() {
    PATH="${wiz}/bin:${PATH}" SEVALLA_API_KEY="" "${wiz}/infra/bootstrap-wizard.sh" "$@"
}
reset_wizard() {
    : > "${WIZ_LOG}"
    rm -f "${wiz}/infra/bootstrap/backend_override.tf" "${WIZ_APP_STATE}" "${WIZ_WEB_STATE}"
    echo '{"local": "state"}' > "${wiz}/infra/bootstrap/terraform.tfstate"
}
# check <description> <command...>: passes when the command does.
check() {
    local description="$1"
    shift
    if "$@"; then
        echo "ok: ${description}"
    else
        echo "FAIL: ${description}" >&2
        failures=$((failures + 1))
    fi
}
# The step headers of a wizard output file, in order, on one line.
step_names() {
    sed -n 's/^== Step [0-9]*\/[0-9]*: \([a-z-]*\) - .*/\1/p' "$1" | tr '\n' ' '
}
# names <prefix> <file...>: the sorted names after <prefix> in the files, on one line.
names() {
    local prefix="$1"
    shift
    grep -ohE "${prefix}[A-Z_]+" "$@" | sed "s/^${prefix}//" | sort -u | tr '\n' ' '
}
absent() {
    [[ ! -e "$1" ]]
}

all_steps="preflight gcp-project bootstrap-apply bootstrap-migrate sevalla-key production-apply access-apply"
all_steps+=" dns-records domain-active domain-primary github-environment github-variables github-secrets"
all_steps+=" delete-broad-key finish "

reset_wizard
expect pass "the wizard's dry run" 'Dry run' -- wizard --dry-run --project wizard-test-1 --aws-account 123456789012
dry="${scratch}/dry"
wizard --dry-run --project wizard-test-1 --aws-account 123456789012 > "${dry}" 2>&1
check "the dry run prints every step in order" test "$(step_names "${dry}")" == "${all_steps}"
check "the dry run runs no command" test ! -s "${WIZ_LOG}"
check "the dry run keeps the local bootstrap state" test -e "${wiz}/infra/bootstrap/terraform.tfstate"
check "the dry run writes no backend override" absent "${wiz}/infra/bootstrap/backend_override.tf"
for line in \
    '+ terraform -chdir=bootstrap apply -var=project_id=wizard-test-1 -var=aws_account_id=123456789012' \
    '+ terraform -chdir=bootstrap init -input=false -migrate-state -force-copy -backend-config=bucket=wizard-test-1-tfstate' \
    '+ terraform -chdir=access apply -var=state_bucket=wizard-test-1-tfstate' \
    '+ terraform -chdir=production apply -refresh-only -auto-approve -input=false' \
    '+ gh api --method POST repos/redplanettribe/problem_repo/environments/production/deployment-branch-policies --silent -f name=main -f type=branch' \
    '>> By hand: create the GCP project' \
    '>> By hand: create a short-lived broad Sevalla key' \
    '>> By hand: add the records on Namecheap' \
    '>> By hand: make the domain primary' \
    '>> By hand: delete the broad Sevalla key' \
    '[ ] Add no CAA record that leaves out pki.goog'; do
    check "the dry run prints: ${line}" grep -qF -- "${line}" "${dry}"
done

# production-apply adopts the web process Sevalla created with the application, between a targeted
# and a full apply.
line_of() {
    { grep -nxF -- "$1" "$2" || true; } | head -1 | cut -d: -f1
}
targeted="$(line_of '+ terraform -chdir=production apply -target=sevalla_application.app' "${dry}")"
imported="$(line_of "+ terraform -chdir=production import sevalla_application_process.web '<application-id>/<web-process-id>'" "${dry}")"
full="$(line_of '+ terraform -chdir=production apply' "${dry}")"
check "the dry run prints the targeted apply (line ${targeted:-none})" test -n "${targeted}"
check "the dry run prints the web process's import (line ${imported:-none})" test -n "${imported}"
check "the dry run prints the full apply (line ${full:-none})" test -n "${full}"
check "the dry run prints the targeted apply, the import and the full apply in order" \
    test "${targeted:-0}" -lt "${imported:-0}" -a "${imported:-0}" -lt "${full:-0}"
check "the dry run prints how the web process's ID is found" \
    grep -qF 'https://api.sevalla.com/v3/applications/<application-id>/processes' "${dry}"

# The names the wizard sets are exactly the ones the workflows read.
workflows="${scripts%/infra/scripts}/.github/workflows"
wizard_secrets="$(names 'gh secret set ' "${dry}")"
wizard_variables="$(names 'gh variable set ' "${dry}")"
check "the dry run sets secrets" test -n "${wizard_secrets}"
check "the secrets the dry run sets (${wizard_secrets}) are the ones the workflows read" \
    test "${wizard_secrets}" == "$(names 'secrets\.' "${workflows}/"*.yml | sed 's/GITHUB_TOKEN //')"
check "the dry run sets variables" test -n "${wizard_variables}"
check "the variables the dry run sets (${wizard_variables}) are the ones the workflows read" \
    test "${wizard_variables}" == "$(names 'vars\.' "${workflows}/"*.yml)"
check "ci-plan is a repository secret" \
    grep -qE 'ci_plan_token \| gh secret set SEVALLA_CI_PLAN_KEY --repo [^ ]+$' "${dry}"
check "ci-apply is a production environment secret" \
    grep -qE 'ci_apply_token \| gh secret set SEVALLA_CI_APPLY_KEY --repo [^ ]+ --env production$' "${dry}"
check "ci-deploy is a production environment secret" \
    grep -qE 'ci_deploy_token \| gh secret set SEVALLA_CI_DEPLOY_KEY --repo [^ ]+ --env production$' "${dry}"

wizard --dry-run --from github-secrets --project wizard-test-1 --aws-account 123456789012 > "${scratch}/resumed" 2>&1
check "a dry run from github-secrets skips the earlier steps" \
    test "$(step_names "${scratch}/resumed")" == "github-secrets delete-broad-key finish "
for step in ${all_steps}; do
    expect pass "a dry run from ${step} without a project ID" "Step [0-9]+/15: ${step} " -- \
        wizard --dry-run --from "${step}"
done
expect fail "an unknown step" "no step named 'nope'" -- wizard --dry-run --from nope
expect fail "a malformed project ID" "is not a GCP project ID" -- wizard --dry-run --project 'Bad_Project'
expect fail "a malformed AWS account ID" "is not an AWS account ID" -- \
    wizard --dry-run --project wizard-test-1 --aws-account 1234

# A whole run against the fakes. Standard input answers the prompts in order: Enter after the GCP
# project, Enter after the Sevalla key's checklist, the key, then Enter for the rest.
wizard_live() {
    printf '\n\n%s\n\n\n\n\n\n' "${broad_key}" | wizard --project wizard-test-1 --aws-account 123456789012 "$@"
}
rot13() {
    tr 'a-zA-Z' 'n-za-mN-ZA-M' <<<"$1"
}
# piped <gh arguments> <value>: the fake gh ran with those arguments and read the value on stdin.
piped() {
    grep -qxF "  stdin in rot13: $(rot13 "$2")" < <(grep -A1 -xF "gh $1" "${WIZ_LOG}")
}
lacks() {
    ! grep -qF -- "$1" <<<"$2"
}
reset_wizard
live="$(wizard_live --from preflight 2>&1)" || echo "${live}" >&2
check "a whole run gets to the end" grep -q '^Done\.$' <<<"${live}"
check "the run migrated the bootstrap state" \
    grep -q "init -input=false -migrate-state -force-copy -backend-config=bucket=wizard-test-1-tfstate" "${WIZ_LOG}"
check "the run removed the local bootstrap state" absent "${wiz}/infra/bootstrap/terraform.tfstate"
check "the run removed the backend override" absent "${wiz}/infra/bootstrap/backend_override.tf"
for entry in \
    "secret set SEVALLA_CI_PLAN_KEY --repo redplanettribe/problem_repo|tok-ci_plan_token-${WIZ_NONCE}" \
    "secret set SEVALLA_CI_APPLY_KEY --repo redplanettribe/problem_repo --env production|tok-ci_apply_token-${WIZ_NONCE}" \
    "secret set SEVALLA_CI_DEPLOY_KEY --repo redplanettribe/problem_repo --env production|tok-ci_deploy_token-${WIZ_NONCE}" \
    "variable set TF_STATE_BUCKET --repo redplanettribe/problem_repo|val-state_bucket"; do
    check "the run piped ${entry#*|} into gh ${entry%%|*}" piped "${entry%%|*}" "${entry#*|}"
done
check "the run enabled Cloud Resource Manager, then applied infra/bootstrap/" test \
    "$(grep -E '^(gcloud services enable|terraform -chdir=bootstrap apply)' "${WIZ_LOG}" | head -2 | tr '\n' '|')" == \
    "gcloud services enable cloudresourcemanager.googleapis.com --project=wizard-test-1|terraform -chdir=bootstrap apply -var=project_id=wizard-test-1 -var=aws_account_id=123456789012|"
check "the run applied the application, imported the web process, then applied the rest" test \
    "$(grep -E '^terraform -chdir=production (apply|import)' "${WIZ_LOG}" | head -3 | tr '\n' '|')" == \
    "terraform -chdir=production apply -target=sevalla_application.app|terraform -chdir=production import sevalla_application_process.web app-1/web-1|terraform -chdir=production apply|"
check "the run gave curl the broad key on stdin only" \
    grep -qxF "  stdin in rot13: $(rot13 "Authorization: Bearer ${broad_key}")" "${WIZ_LOG}"
check "the run wrote no secret to disk" test -z "$(grep -rlF "${WIZ_NONCE}" "${scratch}" || true)"
check "the run printed no secret" lacks "${WIZ_NONCE}" "${live}"

# production-apply again, with the web process in the state: no targeted apply, no import. Standard
# input: the key, then Enter for the rest.
wizard_from_production() {
    printf '%s\n%s\n\n\n\n\n\n' "${broad_key}" "$@" | wizard --project wizard-test-1 --aws-account 123456789012 --from production-apply
}
: > "${WIZ_LOG}"
expect pass "a run resumed at production-apply with the web process in the state" 'Done\.' -- \
    wizard_from_production
check "the resumed run neither targeted nor imported" \
    test -z "$(grep -E '^terraform -chdir=production (apply -target|import)' "${WIZ_LOG}" || true)"
check "the resumed run applied production" grep -qx 'terraform -chdir=production apply' "${WIZ_LOG}"

# When Sevalla's API does not answer with one web process, the step says how to find the ID and
# reads it.
for WIZ_CURL_WEB in fail two; do
    export WIZ_CURL_WEB
    reset_wizard
    expect pass "production-apply when the API lookup gives ${WIZ_CURL_WEB}" \
        'api.sevalla.com/v3/applications/app-1/processes' -- wizard_from_production web-9
    check "the step imported the ID it read after ${WIZ_CURL_WEB}" \
        grep -qx 'terraform -chdir=production import sevalla_application_process.web app-1/web-9' "${WIZ_LOG}"
done
unset WIZ_CURL_WEB
reset_wizard
expect fail "production-apply refuses the placeholder as an ID in a live run" 'not a Sevalla process ID' -- \
    env WIZ_CURL_WEB=fail bash -c "printf '%s\n<web-process-id>\n' '${broad_key}' |
        PATH='${wiz}/bin:${PATH}' SEVALLA_API_KEY= '${wiz}/infra/bootstrap-wizard.sh' --project wizard-test-1 --aws-account 123456789012 --from production-apply"

reset_wizard
expect pass "a run resumed at github-variables" 'Step 12/15: github-variables' -- \
    wizard_live --from github-variables
check "the resumed run applied nothing and migrated nothing" \
    test -z "$(grep -E '^terraform -chdir=[a-z]+ apply|gcloud projects|migrate-state' "${WIZ_LOG}" || true)"
check "the resumed run kept the local bootstrap state" test -e "${wiz}/infra/bootstrap/terraform.tfstate"

if ((failures > 0)); then
    echo "${failures} infra script test(s) failed" >&2
    exit 1
fi
echo "All infra script tests passed."
