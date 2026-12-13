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
# The checks of the list's pill read the sample Problems the seed posts before any Member logs
# in, and the Member this run logs in is Blocked at its end, with `backend member block` run in
# the `prod` container.
#
# Usage: e2e/run.sh <url> <Compose command that reaches the prod container...>
set -euo pipefail

[[ $# -ge 2 ]] || {
    echo "usage: e2e/run.sh <url> <Compose command that reaches the prod container...>" >&2
    exit 2
}

# shellcheck source=e2e/lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

E2E_URL="${1%/}"
shift
E2E_COMPOSE=("$@")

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

# Every pill on the page fetched last is a link to login at $1: none is a form, and none leads
# elsewhere.
every_pill_links_to() {
    local pills links
    pills="$(grep -oE 'class="vote-pill( vote-pill-voted)?"' <<<"${E2E_BODY}" | wc -l)"
    links="$(grep -oE '<a class="vote-pill"[^>]*>' <<<"${E2E_BODY}" | grep -cF " href=\"$1\"" || true)"
    [[ "${pills}" -gt 0 ]] || fail "${E2E_PAGE} shows no pill; seed the stack with 'just prod-local --seed'"
    [[ "${links}" == "${pills}" ]] || fail "${links} of the ${pills} pills on ${E2E_PAGE} link to $1"
}

check "logged out, every pill on the list newest first links to /entrar"
open_page /
every_pill_links_to /entrar
pass

check "logged out, every pill on the list by Votes links to /entrar?destino=mas-votados"
open_page "/?orden=votos"
every_pill_links_to "/entrar?destino=mas-votados"
pass

check "the order links mark the list's current order"
open_page /
expect_page '<a aria-current="page" href="/">Más recientes</a>' '"Más recientes" marked current'
expect_page '<a href="/?orden=votos">Más votados</a>' '"Más votados" unmarked'
open_page "/?orden=votos"
expect_page '<a href="/">Más recientes</a>' '"Más recientes" unmarked'
expect_page '<a aria-current="page" href="/?orden=votos">Más votados</a>' '"Más votados" marked current'
open_page "/?orden=otra"
expect_page '<a aria-current="page" href="/">Más recientes</a>' '"Más recientes" marked current for an unknown order'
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

number="${problem#/problemas/}"
number="${number%%-*}"
card="id=\"problema-${number}\""

# Narrows the page fetched last to the card of the Problem this run posted, and checks its pill
# is in the state $1 names, "Votar" or "Quitar mi voto", with the accessible name $2.
expect_pill() {
    look_within "${card}" '</article>' "card of Problem ${number}, ${card}"
    if [[ "$1" == "Quitar mi voto" ]]; then
        expect_page "<button type=\"submit\" class=\"vote-pill vote-pill-voted\" aria-label=\"$2\"" "filled pill named \"$2\""
    else
        expect_page "<button type=\"submit\" class=\"vote-pill\" aria-label=\"$2\"" "outlined pill named \"$2\""
    fi
}

# Presses the pill of the Problem this run posted on the list at $1, whose form names it $2 in
# `desde`, and expects to land back at its card of that list.
press_pill() {
    local page="$1" desde="$2"
    read_form desde
    form_has desde
    [[ "${E2E_FORM_VALUES[${E2E_FIELD}]}" == "${desde}" ]] ||
        fail "the pill on ${page} sends desde=${E2E_FORM_VALUES[${E2E_FIELD}]}, not ${desde}"
    press
    [[ "${E2E_LOCATION}" == "${page}#problema-${number}" ]] ||
        fail "the 303 went to ${E2E_LOCATION}, not back to ${page}#problema-${number}"
    follow
}

for page in / "/?orden=votos"; do
    if [[ "${page}" == / ]]; then desde=lista; else desde=mas-votados; fi

    check "a Member casts a Vote from the pill on ${page} and lands back at the card, filled"
    open_page "${page}"
    expect_pill Votar "Votar (0 votos)"
    press_pill "${page}" "${desde}"
    expect_pill "Quitar mi voto" "Quitar mi voto (1 voto)"
    pass

    check "a Member withdraws the Vote from the pill on ${page} and lands back at the card, outlined"
    open_page "${page}"
    expect_pill "Quitar mi voto" "Quitar mi voto (1 voto)"
    press_pill "${page}" "${desde}"
    expect_pill Votar "Votar (0 votos)"
    pass
done

check "a Blocked Member's press of a pill on the list is refused, and the list says so"
"${E2E_COMPOSE[@]}" exec -T prod backend member block --username "${username}" --reason spam >/dev/null ||
    fail "'backend member block' failed in the prod container"
open_page /
look_within "${card}" '</article>' "card of Problem ${number}"
read_form desde
press
[[ "${E2E_LOCATION}" == "/?error=voto-bloqueado#problema-${number}" ]] ||
    fail "the 303 went to ${E2E_LOCATION}, not /?error=voto-bloqueado#problema-${number}"
follow
expect_page "No se contó tu voto: tu acceso para publicar y votar está bloqueado." "notice that the Vote was not counted"
expect_pill Votar "Votar (0 votos)"
pass

echo "e2e: every check passed"
