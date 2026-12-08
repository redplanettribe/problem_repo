#!/usr/bin/env bash
# The issue forms check (spec #33, ticket #63): a directory of issue templates is what GitHub
# reads from .github/ISSUE_TEMPLATE/. config.yml (the issue chooser) passes the issue-config
# schema, every other .yml or .yaml file (an issue form) passes the issue-form schema, and there
# is at least one form. `just check-workflows` runs it, with CHECK_JSONSCHEMA_IMAGE set to the
# justfile's pinned check-jsonschema image; `.github/scripts/tests/run.sh` tests it.
#
# usage: issue-forms-check.sh [dir], dir defaulting to .github/ISSUE_TEMPLATE
#
# The schemas are SchemaStore's, vendored in check-jsonschema, so the check runs with no network.
# Not caught: what the schemas do not describe, such as two fields of a form sharing an id, or
# a label that does not exist in the repo.
set -euo pipefail

dir="${1:-.github/ISSUE_TEMPLATE}"

# fail <message> [status]: 1 for a failed check, 2 for a misuse.
fail() {
    echo "issue-forms-check: $1" >&2
    exit "${2:-1}"
}

[[ -n "${CHECK_JSONSCHEMA_IMAGE:-}" ]] || fail "CHECK_JSONSCHEMA_IMAGE is not set" 2
[[ -d "${dir}" ]] || fail "${dir} is not a directory"
dir="$(cd "${dir}" && pwd)"

shopt -s nullglob
forms=()
config=()
for file in "${dir}"/*.yml "${dir}"/*.yaml; do
    name="${file##*/}"
    case "${name}" in
        config.yml) config+=("${name}") ;;
        # GitHub reads the chooser only from config.yml, so a config.yaml would be ignored.
        config.yaml) fail "${dir}/config.yaml is ignored by GitHub; name it config.yml" ;;
        *) forms+=("${name}") ;;
    esac
done
[[ "${#forms[@]}" -gt 0 ]] || fail "no issue form in ${dir}"
[[ "${#config[@]}" -gt 0 ]] || fail "no config.yml in ${dir}"

# The image is published for linux/amd64 only; Docker on arm64 hosts runs it under emulation.
check_jsonschema() {
    docker run --rm --platform linux/amd64 --network none --volume "${dir}:/templates:ro" \
        --workdir /templates "${CHECK_JSONSCHEMA_IMAGE}" "$@"
}

status=0
echo "issue-forms-check: the issue forms in ${dir}"
check_jsonschema --builtin-schema vendor.github-issue-forms "${forms[@]}" || status=1
echo "issue-forms-check: the issue chooser config in ${dir}"
check_jsonschema --builtin-schema vendor.github-issue-config "${config[@]}" || status=1
exit "${status}"
