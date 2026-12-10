#!/usr/bin/env bash
# The weekly check on the SES sending key (ADR 0016): fails once the key is older than 365 days,
# so its yearly rotation is not forgotten. Rotate a flagged key, in a maintainer-local apply, with
# `terraform apply -replace=aws_iam_access_key.ses_sender` in infra/production/.
#
# usage: key-age.sh <created> [now]
#   created  when the key was created, an RFC 3339 UTC time like 2026-12-09T12:00:00Z:
#            infra/production/'s ses_sender_key_created_at output
#   now      a time of the same form; the current time when absent (the tests fix it)
set -euo pipefail

# shellcheck source=scripts/rfc3339.sh
source "$(dirname "${BASH_SOURCE[0]}")/rfc3339.sh"

max_days=365

(($# >= 1 && $# <= 2)) || { echo "usage: key-age.sh <created> [now]" >&2; exit 2; }
created="$1"
now="${2:-$(date -u +%Y-%m-%dT%H:%M:%SZ)}"

if ! created_epoch="$(epoch_of "${created}")"; then
    echo "key-age: created must be like 2026-12-09T12:00:00Z, got ${created}" >&2
    exit 2
fi
if ! now_epoch="$(epoch_of "${now}")"; then
    echo "key-age: now must be like 2026-12-09T12:00:00Z, got ${now}" >&2
    exit 2
fi

if ((created_epoch > now_epoch)); then
    echo "key-age: the key cannot have been created at ${created}, after now (${now})" >&2
    exit 2
fi

age_days=$(((now_epoch - created_epoch) / 86400))
if ((now_epoch - created_epoch > max_days * 86400)); then
    echo "FAIL: the SES sending key was created ${created}, ${age_days} days ago (more than ${max_days}); rotate it as the README's \"Weekly checks\" says" >&2
    exit 1
fi
echo "ok: the SES sending key was created ${created}, ${age_days} days ago"
