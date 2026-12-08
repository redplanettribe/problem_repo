#!/usr/bin/env bash
# The settings check every job that reaches production runs first (spec #32): ci.yml's `infra`
# plan, scheduled.yml's `drift` and deploy.yml's `apply` and `rollback`. The bootstrap wizard sets
# them: the variables from infra/bootstrap/'s outputs, the secrets from infra/access/'s tokens.
# Checked before any credential is minted, so a missing one fails with its name, not with an
# authentication error further down.
#
# usage: require-settings.sh <purpose> <setting>...
#   purpose  what the settings are for, as in "the drift check"
#   setting  a GitHub variable or secret, passed to the step's environment under its own name;
#            text after the name, as in "SEVALLA_CI_PLAN_KEY (secret)", is only shown when missing
#
# Fails with a GitHub error annotation naming every setting that is unset or empty.
set -euo pipefail

(($# >= 2)) || { echo "usage: require-settings.sh <purpose> <setting>..." >&2; exit 2; }
purpose="$1"
shift

missing=()
for setting in "$@"; do
    name="${setting%% *}"
    if [[ ! "${name}" =~ ^[A-Z_][A-Z0-9_]*$ ]]; then
        echo "require-settings: '${name}' is not a setting name" >&2
        exit 2
    fi
    [[ -n "${!name:-}" ]] || missing+=("${setting}")
done
if ((${#missing[@]} > 0)); then
    echo "::error::Settings missing for ${purpose}: ${missing[*]}"
    exit 1
fi
echo "All settings for ${purpose} are set."
