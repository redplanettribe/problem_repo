#!/usr/bin/env bash
# Validates a directory of issue templates as GitHub reads .github/ISSUE_TEMPLATE/: config.yml
# (the issue chooser) against the issue-config schema, and every other .yml or .yaml file (the
# issue forms) against the issue-form schema. The schemas are SchemaStore's, vendored in
# check-jsonschema, so the check runs with no network.
# Usage: issue-forms-check.sh [dir], dir defaulting to .github/ISSUE_TEMPLATE, with
# CHECK_JSONSCHEMA_IMAGE set to the justfile's pinned check-jsonschema image.
# Not caught: what the schemas do not describe, such as two fields of a form sharing an id, or
# a label that does not exist in the repo.
set -euo pipefail

dir="${1:-.github/ISSUE_TEMPLATE}"

fail() {
    echo "issue-forms-check: $*" >&2
    exit 1
}

[[ -n "${CHECK_JSONSCHEMA_IMAGE:-}" ]] || { echo "issue-forms-check: CHECK_JSONSCHEMA_IMAGE is not set" >&2; exit 2; }
[[ -d "${dir}" ]] || fail "${dir} is not a directory"
dir="$(cd "${dir}" && pwd)"

shopt -s nullglob
forms=()
config=()
for file in "${dir}"/*.yml "${dir}"/*.yaml; do
    name="${file##*/}"
    case "${name}" in
        config.yml | config.yaml) config+=("${name}") ;;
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
