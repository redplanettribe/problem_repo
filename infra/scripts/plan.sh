#!/usr/bin/env bash
# The plan of infra/production/ every Terraform job shows in its job summary (spec #32): ci.yml's
# `infra` plan, scheduled.yml's `drift` and deploy.yml's `apply`. Run in an initialised root.
#
# usage: plan.sh <plan file> <title> [<terraform plan option>...]
#   plan file  where the plan is saved, so an apply applies exactly what the summary shows
#   title      the summary heading's subject, as in "plan" or "apply"
#   options    passed on to `terraform plan`, as in -lock=false for a read-only plan
#
# Appends "### `production` <title>: No changes" or ": Changes" and the `terraform show` of the plan
# to $GITHUB_STEP_SUMMARY. Exits like `terraform plan -detailed-exitcode`: 0 with no changes, 2 with
# changes, 1 with an error annotation when the plan failed. Sensitive values stay redacted.
set -euo pipefail

(($# >= 2)) || { echo "usage: plan.sh <plan file> <title> [<terraform plan option>...]" >&2; exit 2; }
plan="$1"
title="$2"
shift 2
: "${GITHUB_STEP_SUMMARY:?plan.sh writes the job summary, so GITHUB_STEP_SUMMARY must be set}"

status=0
terraform plan -input=false -detailed-exitcode -out="${plan}" "$@" || status=$?
case "${status}" in
    0) heading="No changes" ;;
    2) heading="Changes" ;;
    *)
        echo "::error::terraform plan failed; its output is in this step's log."
        exit 1
        ;;
esac
{
    printf '### %s %s: %s\n\n<details open><summary>terraform show</summary>\n\n~~~text\n' \
        "<code>production</code>" "${title}" "${heading}"
    terraform show -no-color "${plan}"
    printf '~~~\n\n</details>\n'
} >> "${GITHUB_STEP_SUMMARY}"
exit "${status}"
