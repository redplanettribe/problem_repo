#!/usr/bin/env bash
# The `pr-title` check (spec #33, CI decision #23): a pull request's title is a Conventional
# Commit, so the squashed history on main stays readable. pr-title.yml runs it on every pull
# request; `.github/scripts/tests/run.sh` tests it.
#
# usage: PR_TITLE=<title> pr-title.sh
#
# The title reads `<type>(<scope>)!: <subject>`; the scope and the `!` of a breaking change are
# optional. Fails with a GitHub error annotation naming the rule the title breaks.
set -euo pipefail

types=(feat fix docs refactor test chore ci build perf)
scopes=(backend frontend infra docs deps)

[[ -v PR_TITLE ]] || { echo "pr-title: PR_TITLE is not set" >&2; exit 2; }
title="${PR_TITLE}"

fail() {
    local message="'${title}' is not a Conventional Commit: $1"
    # A workflow command reads %25 as a literal %.
    echo "::error title=PR title::${message//%/%25}"
    exit 1
}

# one of <word> <list...>
one_of() {
    local word="$1" item
    shift
    for item in "$@"; do
        [[ "${word}" == "${item}" ]] && return 0
    done
    return 1
}

# Joins the list with ", ".
listed() {
    local IFS=,
    local joined="$*"
    echo "${joined//,/, }"
}

shape='^([^():! ]+)(\(([^()]*)\))?!?: (.*[^[:space:]].*)$'
[[ "${title}" =~ ${shape} ]] ||
    fail "the title must read '<type>(<scope>): <subject>', with an optional scope and a '!' before the colon for a breaking change."
type="${BASH_REMATCH[1]}"
has_scope="${BASH_REMATCH[2]}"
scope="${BASH_REMATCH[3]}"

one_of "${type}" "${types[@]}" ||
    fail "the type '${type}' is not one of: $(listed "${types[@]}")."
if [[ -n "${has_scope}" ]]; then
    one_of "${scope}" "${scopes[@]}" ||
        fail "the scope '${scope}' is not one of: $(listed "${scopes[@]}"). Leave the scope out when none fits."
fi
echo "'${title}' is a Conventional Commit."
