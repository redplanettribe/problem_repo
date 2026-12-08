#!/usr/bin/env bash
# The infra scripts against fixtures: key-expiry.sh with a fixed `now`, dns-records.sh
# with a fake `dig` that answers from a zone file, image-digest.sh with a fake `docker` that
# answers from a registry file, bootstrap-wizard.sh with fake terraform, gcloud, gh and jq.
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

# bootstrap-wizard.sh, copied into a scratch infra/ with fake terraform, gcloud, gh and jq that log
# their arguments to ${WIZ_LOG}. Every value a fake hands out as secret (the GCP token and the key
# tokens) and the broad key carry ${WIZ_NONCE}, so a search for the nonce finds any copy on disk.
# The fake gh logs what it reads on stdin in rot13, never in clear.
wiz="${scratch}/wizard"
mkdir -p "${wiz}/infra/bootstrap" "${wiz}/infra/production" "${wiz}/infra/access" "${wiz}/bin"
cp "${scripts%/scripts}/bootstrap-wizard.sh" "${scripts%/scripts}/.terraform-version" "${wiz}/infra/"
export WIZ_LOG="${wiz}/log" WIZ_NONCE="nonce$$x" WIZ_TF_VERSION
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
        if [[ "$2" == list ]]; then echo google_storage_bucket.state; echo google_service_account.tf_plan
        else printf '    is_primary  = true\n    name        = "soluciones.redplanettribe.org"\n    status      = "ACTIVE"\n'
        fi
        ;;
    apply)
        [[ -n "${GOOGLE_OAUTH_ACCESS_TOKEN:-}" ]] || { echo "fake terraform: no GCP token" >&2; exit 1; }
        if [[ "${root}" != bootstrap && "${SEVALLA_API_KEY:-}" != "broad-key-${WIZ_NONCE}" ]]; then
            echo "fake terraform: apply in ${root} without the broad key" >&2
            exit 1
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
cat > "${wiz}/bin/jq" <<'FAKE'
#!/usr/bin/env bash
echo "jq $*" >> "${WIZ_LOG}"
cat > /dev/null
printf 'TXT\t_acme-challenge.soluciones\tacme\n'
FAKE
chmod +x "${wiz}/bin/"*

wizard() {
    PATH="${wiz}/bin:${PATH}" SEVALLA_API_KEY="" "${wiz}/infra/bootstrap-wizard.sh" "$@"
}
reset_wizard() {
    : > "${WIZ_LOG}"
    rm -f "${wiz}/infra/bootstrap/backend_override.tf"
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
expect pass "the wizard's dry run" 'Dry run' -- wizard --dry-run --project wizard-test-1
dry="${scratch}/dry"
wizard --dry-run --project wizard-test-1 > "${dry}" 2>&1
check "the dry run prints every step in order" test "$(step_names "${dry}")" == "${all_steps}"
check "the dry run runs no command" test ! -s "${WIZ_LOG}"
check "the dry run keeps the local bootstrap state" test -e "${wiz}/infra/bootstrap/terraform.tfstate"
check "the dry run writes no backend override" absent "${wiz}/infra/bootstrap/backend_override.tf"
for line in \
    '+ terraform -chdir=bootstrap apply -var=project_id=wizard-test-1' \
    '+ terraform -chdir=bootstrap init -input=false -migrate-state -force-copy -backend-config=bucket=wizard-test-1-tfstate' \
    '+ terraform -chdir=production apply' \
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

wizard --dry-run --from github-secrets --project wizard-test-1 > "${scratch}/resumed" 2>&1
check "a dry run from github-secrets skips the earlier steps" \
    test "$(step_names "${scratch}/resumed")" == "github-secrets delete-broad-key finish "
for step in ${all_steps}; do
    expect pass "a dry run from ${step} without a project ID" "Step [0-9]+/15: ${step} " -- \
        wizard --dry-run --from "${step}"
done
expect fail "an unknown step" "no step named 'nope'" -- wizard --dry-run --from nope
expect fail "a malformed project ID" "is not a GCP project ID" -- wizard --dry-run --project 'Bad_Project'

# A whole run against the fakes. Standard input answers the prompts in order: Enter after the GCP
# project, Enter after the Sevalla key's checklist, the key, then Enter for the rest.
wizard_live() {
    printf '\n\n%s\n\n\n\n\n\n' "${broad_key}" | wizard --project wizard-test-1 "$@"
}
rot13() {
    tr 'a-zA-Z' 'n-za-mN-ZA-M' <<<"$1"
}
# piped <gh arguments> <value>: the fake gh ran with those arguments and read the value on stdin.
piped() {
    grep -A1 -xF "gh $1" "${WIZ_LOG}" | grep -qxF "  stdin in rot13: $(rot13 "$2")"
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
check "the run wrote no secret to disk" test -z "$(grep -rlF "${WIZ_NONCE}" "${scratch}" || true)"
check "the run printed no secret" lacks "${WIZ_NONCE}" "${live}"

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
