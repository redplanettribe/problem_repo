#!/usr/bin/env bash
# The application ID and site URL deploy.yml's `deploy` and `smoke` jobs follow, read from the
# state of infra/production/ rather than copied, by its `apply` and `rollback` jobs (spec #32).
# Run in the initialised root.
#
# usage: production-outputs.sh
#
# Prints `application-id=<id>` and `site-url=<url>` on stdout, ready to append to $GITHUB_OUTPUT.
# Fails with an error annotation on stderr when either output is missing or empty, printing nothing.
set -euo pipefail

(($# == 0)) || { echo "usage: production-outputs.sh" >&2; exit 2; }

# Assigned first, so a failing `terraform output` fails the script instead of printing "".
application_id="$(terraform output -raw application_id)"
site_url="$(terraform output -raw site_url)"
if [[ -z "${application_id}" || -z "${site_url}" ]]; then
    echo "::error::infra/production/ has no application_id or site_url output." >&2
    exit 1
fi
echo "application-id=${application_id}"
echo "site-url=${site_url}"
