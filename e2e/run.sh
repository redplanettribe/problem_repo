#!/usr/bin/env bash
# The site check, `just e2e`: presses the forms of the running site as a browser would, and
# checks where each 303 sends it and what the page then shows. It runs against the stack
# `just prod-local --seed` started, since it reads the Login code from the `prod` container's
# log; it cannot run against production, where codes are emailed.
#
# Each run logs in a fresh Member, with a fresh address and Username, so a run never depends on
# the one before on the same stack, and asks for one Login code, under the login limits.
#
# A change that adds a form the browser posts adds at least one check here that presses it from
# the rendered page (read_form, fill, press) and follows the 303 (follow). The helpers are in
# e2e/lib.sh.
#
# Usage: e2e/run.sh <url> <command that prints the prod container's log...>
set -euo pipefail

[[ $# -ge 2 ]] || {
    echo "usage: e2e/run.sh <url> <command that prints the prod container's log...>" >&2
    exit 2
}

# shellcheck source=e2e/lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

E2E_URL="${1%/}"
shift
E2E_LOGS=("$@")

# Unique per run: the clock to the second, then a random number for two runs in one second. The
# Username is at most 20 characters and starts with a letter (ADR 0013).
run="$(date +%s)$(printf '%05d' "${RANDOM}")"
email="e2e-${run}@example.test"
username="e2e_${run}"

check "the site answers"
request GET /api/health/ready
[[ "${E2E_STATUS}" == 200 ]] ||
    fail "/api/health/ready answered ${E2E_STATUS}; start the stack with 'just prod-local --seed'"
pass

check "a new Member logs in through /entrar with a Login code read from the log"
log_in_new_member "${email}" "${username}"
[[ "${E2E_PAGE}" == "/?aviso=bienvenida" ]] ||
    fail "becoming a Member landed on ${E2E_PAGE}, not on the welcome at /?aviso=bienvenida"
expect_page "<a href=\"/perfil\">${username}</a>" "link to /perfil named ${username}"
pass

check "a Member posts a Problem from the form on /publicar and lands on its page"
title="Prueba del sitio ${run}"
open_page /publicar
[[ "${E2E_PAGE}" == /publicar ]] || fail "/publicar sent a logged-in Member to ${E2E_PAGE}"
read_form title
fill title "${title}"
fill description "Una prueba automática del sitio: publica un problema desde el formulario."
fill place "Quito"
press
expect_location "^/problemas/[1-9][0-9]*-prueba-del-sitio-${run}\\?aviso=publicado$"
problem="${E2E_LOCATION%%\?*}"
follow
[[ "${E2E_PAGE}" == "${problem}"* ]] || fail "the Problem's address redirected to ${E2E_PAGE}"
expect_page "<h1>${title}</h1>" "<h1> with the posted title"
expect_page 'Quito' 'place it was posted with'
pass

echo "e2e: every check passed"
