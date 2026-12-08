#!/usr/bin/env bash
# The Renovate check (spec #33, ticket #60): .github/renovate.json5 is a valid Renovate config,
# and a manager of that config matches every `# renovate:` annotation in the repo, so every pin
# the annotations mark gets its update PRs. `just check-workflows` runs it inside the pinned
# Renovate image, which carries renovate, renovate-config-validator, git and jq;
# `.github/scripts/tests/run.sh` tests it.
#
# usage: renovate-check.sh, from the root of the repo to check
#
# Renovate runs on the local platform with `--dry-run=extract`: it reads the files git tracks
# and resolves nothing over the network.
set -euo pipefail

config=.github/renovate.json5
[[ -f "${config}" ]] || { echo "renovate-check: no ${config}" >&2; exit 1; }

# The checkout belongs to the host user, not to the image's; git refuses it otherwise.
export GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=safe.directory GIT_CONFIG_VALUE_0='*'

# --strict also fails on warnings and on a config Renovate would migrate.
renovate-config-validator --strict --no-global "${config}"

work="$(mktemp -d)"
trap 'rm -rf "${work}"' EXIT

# Every annotation, as `<file> <depName>`, one line per annotation.
{ git grep -E '^[[:space:]]*# renovate: datasource=' || true; } |
    sed -E 's/^([^:]+):.*[[:space:]]depName=([^[:space:]]+).*/\1 \2/' |
    sort >"${work}/annotated"

# What the custom managers extract, as `<file> <depName>`. The annotations are only ever read by
# the custom (`regex`) managers, so a built-in manager's match does not count.
if ! LOG_LEVEL=debug LOG_FORMAT=json RENOVATE_BASE_DIR="${work}/renovate" \
    renovate --platform=local --dry-run=extract --onboarding=false --require-config=required \
    >"${work}/log" 2>&1; then
    # Renovate's warnings and errors; any line that is not JSON is printed as it is.
    jq -R -r '(fromjson? // {level: 50, msg: .}) | select(.level >= 40) | .msg' "${work}/log" >&2
    echo "renovate-check: Renovate failed to extract the dependencies" >&2
    exit 1
fi
# Renovate reads the config git tracks; without it, it would extract with its defaults.
if ! jq -e --arg config "${config}" 'select(.msg == "Repository config" and .fileName == $config)' \
    "${work}/log" >/dev/null; then
    echo "renovate-check: Renovate did not read ${config}; is it tracked by git?" >&2
    exit 1
fi
jq -r 'select(.msg == "Extracted dependencies") | .packageFiles.regex // [] | .[]
    | .packageFile as $file | .deps[] | "\($file) \(.depName)"' "${work}/log" |
    sort >"${work}/extracted"

# comm on sorted input counts repeated lines, so two annotations of one dep in one file need two
# matches.
unmatched="$(comm -23 "${work}/annotated" "${work}/extracted")"
if [[ -n "${unmatched}" ]]; then
    echo "renovate-check: no manager in ${config} matches these \`# renovate:\` annotations (file, depName):" >&2
    printf '    %s\n' "${unmatched//$'\n'/$'\n'    }" >&2
    exit 1
fi
echo "renovate-check: ${config} is valid and matches all $(wc -l <"${work}/annotated") \`# renovate:\` annotations"
