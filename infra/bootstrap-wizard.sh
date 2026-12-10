#!/usr/bin/env bash
# The one-time production setup of spec #32, in order: the GCP project, infra/bootstrap/ and its
# state migration, a short-lived broad Sevalla key, infra/production/ and infra/access/, the
# Namecheap records and the domain, the GitHub `production` environment, variables and secrets,
# and deleting the broad key. It runs every step it can and prints a checklist where only a human
# can act (GCP console, Sevalla dashboard, Namecheap), then waits for Enter.
#
#   infra/bootstrap-wizard.sh [--dry-run] [--from <step>] [--project <id>] [--aws-account <id>]
#                             [--repo <owner/name>]
#
# --dry-run prints every command and checklist step and runs nothing. --from resumes at a named
# step (`--help` lists them). Values pass between steps through Terraform's outputs, read again
# whenever a step needs them, so a resumed run needs only the project ID.
#
# Secrets never touch the disk here: the broad Sevalla key lives in this process's environment
# (SEVALLA_API_KEY, read hidden or inherited), the GCP access token likewise, and each CI key's
# token goes from `terraform output -raw` straight into `gh secret set` through a pipe. The only
# copies at rest are the ones Terraform keeps in the state bucket.
#
# Needs terraform (the version in infra/.terraform-version), gcloud logged in as a maintainer,
# gh logged in with admin rights on the repository, curl and jq. infra/bootstrap/ and
# infra/production/ also reach the dedicated AWS account (ADR 0016), with whatever AWS credentials
# the environment holds: start the wizard with the account's admin SSO session, e.g. AWS_PROFILE
# after `aws sso login`. Bash 3.2 compatible (macOS).
set -euo pipefail

infra="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "${infra}"

# The steps in order, and what each does (--help prints both).
steps=(
    preflight
    gcp-project
    bootstrap-apply
    bootstrap-migrate
    sevalla-key
    production-apply
    access-apply
    dns-records
    domain-active
    domain-primary
    github-environment
    github-variables
    github-secrets
    delete-broad-key
    finish
)
descriptions=(
    "check the tools the steps run"
    "create the GCP project for the Terraform state"
    "apply infra/bootstrap/ from local state"
    "migrate infra/bootstrap/'s state into the bucket it created"
    "create a short-lived broad Sevalla key"
    "apply infra/production/ with the broad key"
    "apply infra/access/ with the broad key, creating the three CI keys"
    "add the domain's DNS records on Namecheap"
    "wait for the domain to be ACTIVE, adding any record Sevalla lists late"
    "make the domain primary"
    "create the GitHub production environment, allowing only main"
    "set the repository variables the workflows read"
    "set the CI key secrets the workflows read"
    "delete the broad Sevalla key"
    "print what is left to check, before and after the merge"
)

# The GitHub names the workflows read (.github/workflows/*.yml), each from an output of
# infra/bootstrap/ (the variables) or infra/access/ (the secrets).
# A secret's name cannot contain `-`, so the ci-plan key is SEVALLA_CI_PLAN_KEY and so on.
# Change both together.
variables=(
    "GCP_WORKLOAD_IDENTITY_PROVIDER workload_identity_provider"
    "GCP_TF_PLAN_SERVICE_ACCOUNT tf_plan_service_account"
    "GCP_TF_APPLY_SERVICE_ACCOUNT tf_apply_service_account"
    "TF_STATE_BUCKET state_bucket"
    "AWS_TF_PLAN_ROLE aws_tf_plan_role"
    "AWS_TF_APPLY_ROLE aws_tf_apply_role"
)
# <secret> <output> [environment]: ci-plan is a repository secret, as pull request plans and
# the drift check run outside the environment; ci-apply and ci-deploy live in `production` (ADR 0004).
secrets=(
    "SEVALLA_CI_PLAN_KEY ci_plan_token"
    "SEVALLA_CI_APPLY_KEY ci_apply_token production"
    "SEVALLA_CI_DEPLOY_KEY ci_deploy_token production"
)

domain="soluciones.redplanettribe.org"
sevalla_api="https://api.sevalla.com/v3"

usage() {
    cat <<EOF
usage: infra/bootstrap-wizard.sh [--dry-run] [--from <step>] [--project <id>] [--aws-account <id>]
                                 [--repo <owner/name>]

  --dry-run           print every command and checklist step; run nothing
  --from <step>       resume at <step>, skipping the ones before it
  --project <id>      the GCP project ID (asked for when a step needs it)
  --aws-account <id>  the dedicated AWS account's ID (asked for when a step needs it)
  --repo <owner/name> the GitHub repository (default redplanettribe/problem_repo)

Steps, in order:
EOF
    local i
    for i in "${!steps[@]}"; do
        printf '  %-19s %s\n' "${steps[$i]}" "${descriptions[$i]}"
    done
}

dry_run=false
from="${steps[0]}"
project_id=""
aws_account_id=""
repo="redplanettribe/problem_repo"
while (($# > 0)); do
    case "$1" in
        --dry-run) dry_run=true ;;
        --from | --project | --aws-account | --repo)
            (($# >= 2)) || { usage >&2; exit 2; }
            case "$1" in
                --from) from="$2" ;;
                --project) project_id="$2" ;;
                --aws-account) aws_account_id="$2" ;;
                --repo) repo="$2" ;;
            esac
            shift
            ;;
        -h | --help) usage; exit 0 ;;
        *) usage >&2; exit 2 ;;
    esac
    shift
done
known=false
for step in "${steps[@]}"; do
    [[ "${step}" == "${from}" ]] && known=true
done
if [[ "${known}" != true ]]; then
    echo "bootstrap-wizard: no step named '${from}'" >&2
    usage >&2
    exit 2
fi

current=""
trap 'status=$?; if ((status != 0)) && [[ -n "${current}" ]]; then
    echo "bootstrap-wizard: stopped in step ${current}; fix the cause, then resume with --from ${current}" >&2
fi' EXIT

dry() {
    [[ "${dry_run}" == true ]]
}

say() {
    printf '%s\n' "$*"
}

die() {
    echo "bootstrap-wizard: $*" >&2
    exit 1
}

# The command as one shell line, quoting only the arguments that need it.
quote() {
    local plain='^[A-Za-z0-9_./:=@,+%-]+$' arg words=()
    for arg in "$@"; do
        if [[ "${arg}" =~ ${plain} ]]; then
            words+=("${arg}")
        else
            words+=("'${arg//"'"/"'\\''"}'")
        fi
    done
    printf '%s' "${words[*]}"
}

trace() {
    printf '+ %s\n' "$(quote "$@")"
}

# run <command...>: print the command, then run it unless this is a dry run.
run() {
    trace "$@"
    dry || "$@"
}

# capture <placeholder> <command...>: the command's output, or the placeholder in a dry run.
capture() {
    local placeholder="$1"
    shift
    trace "$@" >&2
    if dry; then
        printf '%s\n' "${placeholder}"
    else
        "$@"
    fi
}

# checklist <title> <item...>: what the maintainer does by hand.
checklist() {
    say ""
    say "  >> By hand: $1"
    shift
    local item
    for item in "$@"; do
        say "     [ ] ${item}"
    done
}

# human <title> <item...>: the checklist, then Enter.
human() {
    checklist "$@"
    if ! dry; then
        read -r -p "     Press Enter when done. " _ || die "no answer on standard input"
    fi
}

# Terraform reaches the state bucket and the google provider with a short-lived access token of the
# maintainer's gcloud login, kept in this process's environment and refreshed every half hour, so
# no application-default credentials file is written.
token_at=""
google_token() {
    if [[ -n "${token_at}" ]] && ((SECONDS - token_at < 1800)); then
        return
    fi
    # shellcheck disable=SC2016 # printed, not expanded
    say '+ export GOOGLE_OAUTH_ACCESS_TOKEN="$(gcloud auth print-access-token)"'
    if ! dry; then
        GOOGLE_OAUTH_ACCESS_TOKEN="$(gcloud auth print-access-token)"
        export GOOGLE_OAUTH_ACCESS_TOKEN
    fi
    token_at="${SECONDS}"
}

# tf <root> <terraform args...>, run from infra/.
tf() {
    local root="$1"
    shift
    google_token
    run terraform -chdir="${root}" "$@"
}

# tf_capture <placeholder> <root> <terraform args...>
tf_capture() {
    local placeholder="$1" root="$2"
    shift 2
    google_token >&2
    capture "${placeholder}" terraform -chdir="${root}" "$@"
}

need_project() {
    if [[ -z "${project_id}" ]]; then
        if dry; then
            project_id="<project-id>"
        else
            read -r -p "     The GCP project ID: " project_id || die "no project ID on standard input"
        fi
    fi
    # GCP's rule: 6 to 30 lowercase letters, digits and hyphens, starting with a letter.
    if [[ "${project_id}" != "<project-id>" && ! "${project_id}" =~ ^[a-z][a-z0-9-]{4,28}[a-z0-9]$ ]]; then
        die "'${project_id}' is not a GCP project ID"
    fi
    # infra/bootstrap/main.tf names the bucket so; change both together.
    bucket="${project_id}-tfstate"
}

# infra/bootstrap/ refuses to apply with credentials for any other AWS account.
need_aws_account() {
    if [[ -z "${aws_account_id}" ]]; then
        if dry; then
            aws_account_id="<aws-account-id>"
        else
            read -r -p "     The dedicated AWS account's ID: " aws_account_id || die "no AWS account ID on standard input"
        fi
    fi
    if [[ "${aws_account_id}" != "<aws-account-id>" && ! "${aws_account_id}" =~ ^[0-9]{12}$ ]]; then
        die "'${aws_account_id}' is not an AWS account ID"
    fi
}

# The roots after the bootstrap keep their state in the bucket.
init_remote() {
    need_project
    tf "$1" init -input=false -reconfigure -backend-config="bucket=${bucket}"
}

# The broad key, from the environment or read hidden; never written anywhere.
need_broad_key() {
    if dry; then
        say "+ read -s SEVALLA_API_KEY  # the broad key, unless already in the environment; kept in memory only"
        return
    fi
    if [[ -z "${SEVALLA_API_KEY:-}" ]]; then
        read -r -s -p "     Paste the broad Sevalla key (hidden): " SEVALLA_API_KEY ||
            die "no key on standard input"
        echo
    fi
    [[ -n "${SEVALLA_API_KEY}" ]] || die "the broad Sevalla key is empty"
    export SEVALLA_API_KEY
}

# from_output <root> <output> <command...>: the output's value piped straight into the command,
# so a token is never in an argument, a variable or a file.
from_output() {
    local root="$1" output="$2"
    shift 2
    google_token
    printf '+ %s | %s\n' "$(quote terraform -chdir="${root}" output -raw "${output}")" "$(quote "$@")"
    dry || terraform -chdir="${root}" output -raw "${output}" | "$@"
}

# The records Sevalla lists, one "<type> <host> <value>" row each.
dns_rows() {
    local json
    json="$(tf_capture '[]' production output -json dns_records)"
    if dry; then
        trace jq -r '.[] | [.type, .host, .value] | @tsv' >&2
        return
    fi
    jq -r '.[] | [.type, .host, .value] | @tsv' <<<"${json}"
}

print_dns_rows() {
    if dry; then
        say "     (the dns_records output as a table: type, host, value)"
        return
    fi
    if [[ -z "$1" ]]; then
        say "     Sevalla lists no records yet."
        return
    fi
    printf '     %-6s %-32s %s\n' TYPE HOST VALUE
    local type host value
    while IFS=$'\t' read -r type host value; do
        printf '     %-6s %-32s %s\n' "${type}" "${host}" "${value}"
    done <<<"$1"
}

namecheap_items=(
    "Namecheap > Domain List > redplanettribe.org > Manage > Advanced DNS > Host Records."
    "Add each record above with ADD NEW RECORD: its type, host and value exactly (a TXT value without quotes), TTL Automatic."
    "Add them one by one and keep every other record: never replace the zone's records in bulk (no OVERWRITE mode)."
    "Add no CAA record that leaves out pki.goog, and check none is there: Sevalla's certificates come from Google Trust Services."
)

# state_attribute <placeholder> <address> <attribute>: one attribute of a resource in the
# production state, e.g. the domain's status or is_primary.
state_attribute() {
    if dry; then
        tf_capture "" production state show -no-color "$2" > /dev/null
        printf '%s\n' "$1"
        return
    fi
    # Only the resource's own attributes, indented four spaces: state show prints a JSON string
    # attribute, such as the domain's dns_records, as nested HCL with keys of its own (`status`).
    tf_capture "" production state show -no-color "$2" |
        sed -n "s/^    $3 *= *\"\{0,1\}\([^\"]*\)\"\{0,1\}\$/\1/p"
}

# One attribute of the domain, e.g. status or is_primary.
domain_attribute() {
    state_attribute "" sevalla_application_domain.site "$1"
}

# The web process Sevalla created with the application <id>: its ID, asked of Sevalla's API with
# the broad key, which goes to curl on stdin, never in an argument. Empty when the API does not
# answer with exactly one web process.
web_process_id() {
    local url="${sevalla_api}/applications/$1/processes?limit=100"
    local select='.data[] | select(.type == "web") | .id'
    # shellcheck disable=SC2016 # printed, not expanded
    printf '+ %s | %s | %s\n' "printf 'Authorization: Bearer %s\n' \"\$SEVALLA_API_KEY\"" \
        "$(quote curl -fsS --proto =https -H @- "${url}")" "$(quote jq -r "${select}")" >&2
    if dry; then
        printf '%s\n' "<web-process-id>"
        return
    fi
    local ids
    ids="$(printf 'Authorization: Bearer %s\n' "${SEVALLA_API_KEY}" |
        curl -fsS --proto =https -H @- "${url}" | jq -r "${select}")" || ids=""
    if [[ -n "${ids}" && "${ids}" != *$'\n'* ]]; then
        printf '%s\n' "${ids}"
    fi
}

step_preflight() {
    local tool want version
    for tool in terraform gcloud gh curl jq; do
        run command -v "${tool}" || die "${tool} is not installed"
    done
    want="$(tr -d '[:space:]' < .terraform-version)"
    version="$(capture "{\"terraform_version\": \"${want}\"}" terraform version -json |
        sed -n 's/.*"terraform_version": *"\([^"]*\)".*/\1/p')"
    [[ "${version}" == "${want}" ]] || die "terraform is ${version}; the roots need ${want} (infra/.terraform-version)"
    local account
    account="$(capture "<account>" gcloud auth list --filter=status:ACTIVE --format='value(account)')"
    [[ -n "${account}" ]] || die "gcloud is not logged in; run 'gcloud auth login' with a maintainer account"
    run gh auth status --hostname github.com || die "gh is not logged in; run 'gh auth login'"
}

step_gcp_project() {
    human "create the GCP project" \
        "In the Google Cloud console, https://console.cloud.google.com/projectcreate, create a project for the Terraform state and note its ID." \
        "Link it to a billing account (Billing > Link a billing account); the state stays in the free tier, but a bucket needs one." \
        "Make sure your gcloud account is an Owner of it."
    need_project
    run gcloud projects describe "${project_id}" --format='value(projectId)' ||
        die "gcloud cannot see project ${project_id}"
}

step_bootstrap_apply() {
    need_project
    need_aws_account
    # The google provider bills the API calls to the new project, as a user login needs.
    say "+ export GOOGLE_BILLING_PROJECT=$(quote "${project_id}") USER_PROJECT_OVERRIDE=true"
    export GOOGLE_BILLING_PROJECT="${project_id}" USER_PROJECT_OVERRIDE=true
    # So billed, google_project_service needs Cloud Resource Manager on in the new project, which
    # a project made in the console lacks; Terraform cannot turn on the API it reads the others with.
    run gcloud services enable cloudresourcemanager.googleapis.com --project="${project_id}"
    if ! dry && [[ ! -e bootstrap/terraform.tfstate ]] &&
        gcloud storage buckets describe "gs://${bucket}" --format='value(name)' > /dev/null 2>&1; then
        say "The bucket ${bucket} exists and there is no local state: the state is in the bucket already."
        run rm -f bootstrap/backend_override.tf
        init_remote bootstrap
        tf bootstrap apply -var="project_id=${project_id}" -var="aws_account_id=${aws_account_id}"
        return
    fi
    say "The first apply runs from local state, through the git-ignored backend_override.tf"
    say "(infra/bootstrap/versions.tf). Once the bucket exists, this step applies from the bucket instead."
    say "+ printf 'terraform {\\n  backend \"local\" {}\\n}\\n' > bootstrap/backend_override.tf"
    dry || printf 'terraform {\n  backend "local" {}\n}\n' > bootstrap/backend_override.tf
    tf bootstrap init -input=false -reconfigure
    tf bootstrap apply -var="project_id=${project_id}" -var="aws_account_id=${aws_account_id}"
}

step_bootstrap_migrate() {
    need_project
    run rm -f bootstrap/backend_override.tf
    tf bootstrap init -input=false -migrate-state -force-copy -backend-config="bucket=${bucket}"
    local listed
    listed="$(tf_capture google_storage_bucket.state bootstrap state list)"
    grep -qx google_storage_bucket.state <<<"${listed}" ||
        die "the state in gs://${bucket}/bootstrap has no google_storage_bucket.state; the local state is kept"
    say "The state is in the bucket; the local copy goes."
    run rm -f bootstrap/terraform.tfstate bootstrap/terraform.tfstate.backup
}

step_sevalla_key() {
    human "create a short-lived broad Sevalla key" \
        "In the Sevalla dashboard, open the company's API keys and create one named bootstrap." \
        "Give it full access: the applies create the app, the database, the domain and the three CI keys." \
        "Pick the shortest expiry offered; the delete-broad-key step deletes it anyway." \
        "Copy its token for the next prompt. Do not save it anywhere."
    need_broad_key
}

# Sevalla creates the web process with the application, so on a first setup the application is
# applied alone and its web process imported as sevalla_application_process.web before the full
# apply; otherwise the full apply would try to create a second one (infra/production/main.tf).
# Once the process is in the state, a re-run goes straight to the full apply.
step_production_apply() {
    need_broad_key
    init_remote production
    local listed
    # Terraform fails to list a state that does not exist yet; that is a first setup too. Were the
    # process there after all, the import below would refuse it and stop the step.
    listed="$(tf_capture "" production state list)" || listed=""
    if grep -qx sevalla_application_process.web <<<"${listed}"; then
        say "sevalla_application_process.web is in the state already: no targeted apply, no import."
    else
        say "First the application alone; Sevalla creates its web process with it, which is then imported."
        tf production apply -target=sevalla_application.app
        local app_id process_id
        app_id="$(state_attribute "<application-id>" sevalla_application.app id)"
        [[ -n "${app_id}" ]] || die "no sevalla_application.app id in the production state"
        process_id="$(web_process_id "${app_id}")"
        if dry; then
            say "Should the API not answer with exactly one web process, the step says how to find its ID and asks for it."
        elif [[ -z "${process_id}" ]]; then
            # shellcheck disable=SC2016 # printed, not expanded
            checklist "find the web process's ID" \
                "Sevalla's API did not answer with exactly one web process (see any error above). In another shell, read the broad key with" \
                '`read -rs SEVALLA_API_KEY`, then list the application'"'"'s processes:' \
                "printf 'Authorization: Bearer %s\\n' \"\$SEVALLA_API_KEY\" | curl -fsS --proto =https -H @- ${sevalla_api}/applications/${app_id}/processes?limit=100" \
                'Its "data" lists the processes; note the "id" of the one whose "type" is "web".'
            read -r -p "     The web process ID: " process_id || die "no web process ID on standard input"
        fi
        [[ "${process_id}" =~ ^[A-Za-z0-9-]+$ ]] || { dry && [[ "${process_id}" == "<web-process-id>" ]]; } ||
            die "'${process_id}' is not a Sevalla process ID"
        tf production import sevalla_application_process.web "${app_id}/${process_id}"
    fi
    tf production apply
}

step_access_apply() {
    need_broad_key
    init_remote access
    tf access apply -var="state_bucket=${bucket}"
    say "The tokens stay in the access state; github-secrets copies them from there into GitHub."
}

step_dns_records() {
    init_remote production
    local rows
    rows="$(dns_rows)"
    say "The records the domain needs, from infra/production/'s dns_records output:"
    print_dns_rows "${rows}"
    human "add the records on Namecheap" "${namecheap_items[@]}" \
        "Sevalla may list the A record only once the TXT records verify the domain; the next step waits for it."
}

step_domain_active() {
    need_broad_key
    init_remote production
    if dry; then
        tf production apply -refresh-only -auto-approve -input=false
        domain_attribute status > /dev/null
        dns_rows > /dev/null
        say "Repeats while the status is not ACTIVE. When Sevalla lists a record it did not list before"
        say "(the A record, after verification), it prints the records and asks for them on Namecheap:"
        human "add the new records on Namecheap" "${namecheap_items[@]}"
        return
    fi
    local shown rows status
    shown="$(dns_rows)"
    while true; do
        tf production apply -refresh-only -auto-approve -input=false
        rows="$(dns_rows)"
        if [[ "${rows}" != "${shown}" ]]; then
            say "Sevalla now lists these records:"
            print_dns_rows "${rows}"
            human "add the new records on Namecheap" "${namecheap_items[@]}"
            shown="${rows}"
        fi
        status="$(domain_attribute status)"
        case "${status}" in
            ACTIVE)
                say "${domain} is ACTIVE."
                break
                ;;
            TIMED_OUT)
                human "restart the verification" \
                    "Check each record above on Namecheap, e.g. dig +short TXT _acme-challenge.${domain}." \
                    "In the Sevalla dashboard, the problem_repo application > Domains, verify ${domain} again."
                ;;
            *)
                say "${domain} is ${status:-in an unknown state}; DNS changes take minutes to verify."
                read -r -p "     Press Enter to check again. " _ || die "no answer on standard input"
                ;;
        esac
    done
}

step_domain_primary() {
    human "make the domain primary" \
        "In the Sevalla dashboard, the problem_repo application > Domains, make ${domain} the primary domain." \
        "Leave the *.sevalla.app domain enabled: it is disabled after the first deploy (spec #32's after-merge checklist)."
    need_broad_key
    init_remote production
    tf production apply -refresh-only -auto-approve -input=false
    local primary
    primary="$(domain_attribute is_primary)"
    dry || [[ "${primary}" == true ]] || die "${domain} is not primary yet"
}

step_github_environment() {
    run gh api --method PUT "repos/${repo}/environments/production" --silent \
        -F 'deployment_branch_policy[protected_branches]=false' \
        -F 'deployment_branch_policy[custom_branch_policies]=true'
    local policies others
    policies="$(capture "" gh api "repos/${repo}/environments/production/deployment-branch-policies" \
        --jq '.branch_policies[] | .type + ":" + .name')"
    if ! grep -qx 'branch:main' <<<"${policies}"; then
        run gh api --method POST "repos/${repo}/environments/production/deployment-branch-policies" \
            --silent -f name=main -f type=branch
    fi
    others="$(grep -vx 'branch:main' <<<"${policies}" || true)"
    [[ -z "${others}" ]] || die "the production environment also allows ${others//$'\n'/, };" \
        "remove them under Settings > Environments > production, then resume"
}

step_github_variables() {
    init_remote bootstrap
    local entry name output
    for entry in "${variables[@]}"; do
        read -r name output <<<"${entry}"
        from_output bootstrap "${output}" gh variable set "${name}" --repo "${repo}"
    done
}

step_github_secrets() {
    init_remote access
    local entry name output environment
    for entry in "${secrets[@]}"; do
        read -r name output environment <<<"${entry}"
        if [[ -n "${environment}" ]]; then
            from_output access "${output}" gh secret set "${name}" --repo "${repo}" --env "${environment}"
        else
            from_output access "${output}" gh secret set "${name}" --repo "${repo}"
        fi
    done
}

step_delete_broad_key() {
    human "delete the broad Sevalla key" \
        "In the Sevalla dashboard's API keys, delete the bootstrap key." \
        "From now on CI uses the three scoped keys; a later maintainer-local apply creates its own short-lived key."
    say "+ unset SEVALLA_API_KEY"
    unset SEVALLA_API_KEY
}

step_finish() {
    say "Left to check (spec #32's human checklist):"
    say "     [ ] The pull request's infra job shows an empty plan; re-run it now that its settings exist."
    say "  After the merge:"
    say "     [ ] The first deploy's build-push creates the GHCR package private: make it public under the package's"
    say "         settings (github.com/${repo%%/*} > Packages > ${repo#*/} > Package settings > Change visibility),"
    say "         then re-run the deploy's failed jobs."
    say "     [ ] The first deploy goes green, smoke included, and the apply did not redeploy on its own."
    say "     [ ] Disable the *.sevalla.app domain in the Sevalla dashboard."
    say "     [ ] Create the UptimeRobot monitors on / and /api/health/live, and turn on Sevalla's failed-deploy email."
    say "     [ ] Record the instance's idle RSS."
    say "     [ ] Once SES shows login.${domain} verified, file the SES production access request in us-east-1 (ADR 0016)."
}

if dry; then
    say "Dry run: every command and checklist step, in order; nothing runs."
fi
started=false
for i in "${!steps[@]}"; do
    step="${steps[$i]}"
    [[ "${step}" == "${from}" ]] && started=true
    [[ "${started}" == true ]] || continue
    current="${step}"
    say ""
    say "== Step $((i + 1))/${#steps[@]}: ${step} - ${descriptions[$i]}"
    "step_${step//-/_}"
done
current=""
say ""
say "Done."
