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
# The logged-out checks of the pill read the sample Problems and Votes the seed adds, before any
# Member logs in, and the run logs in through the pill of the seed's most voted Problem. The
# Member this run logs in is Blocked near its end, with `backend member block` run in the `prod`
# container, and the Problem it posted is then Hidden with `backend problem hide`.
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

# How many pills the page fetched last shows, in E2E_PILLS.
count_pills() {
    E2E_PILLS="$({ grep -oE 'class="vote-pill( vote-pill-spelled)?( vote-pill-voted)?"' <<<"${E2E_BODY}" || true; } | wc -l)"
}

# Every pill on the page fetched last is a link to login at $1: none is a form, and none leads
# elsewhere.
every_pill_links_to() {
    local links
    count_pills
    links="$(grep -oE '<a class="vote-pill( vote-pill-spelled)?"[^>]*>' <<<"${E2E_BODY}" | grep -cF " href=\"$1\"" || true)"
    [[ "${E2E_PILLS}" -gt 0 ]] || fail "${E2E_PAGE} shows no pill; seed the stack with 'just prod-local --seed'"
    [[ "${links}" == "${E2E_PILLS}" ]] || fail "${links} of the ${E2E_PILLS} pills on ${E2E_PAGE} link to $1"
}

# "1 voto" or "<n> votos", as the pill's accessible name counts.
votes_of() {
    if [[ "$1" == 1 ]]; then printf '1 voto'; else printf '%s votos' "$1"; fi
}

# The two parts of a Problem's page that hold a pill, as `look_within` takes them.
HEADING=('<header class="page-header">' '</header>' "heading of the Problem")
LINE=('<div class="vote-line">' '</div>' "line under the description")

# On a Problem's page fetched last, both pills, beside the title and under the description, are
# buttons in the state $1 names, "Votar" or "Quitar mi voto", for the count $2, and the line
# under the description reads $3.
expect_problem_pills() {
    local body="${E2E_BODY}" class="vote-pill vote-pill-spelled" votes pill
    [[ "$1" == "Quitar mi voto" ]] && class+=" vote-pill-voted"
    votes="$(votes_of "$2")"
    pill="<button type=\"submit\" class=\"${class}\" aria-label=\"$1 (${votes})\">"
    look_within "${HEADING[@]}"
    expect_page "${pill}" "pill beside the title, ${pill}"
    E2E_BODY="${body}"
    look_within "${LINE[@]}"
    expect_page "${pill}" "pill under the description, ${pill}"
    expect_page "<p>$3</p>" "line \"$3\""
    E2E_BODY="${body}"
}

INVITE="¿También te pasa? Vota para que se note."
INVITE_FIRST="¿También te pasa? Sé la primera persona en votar."
VOTED="Votaste por este Problema."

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

# The seed's most voted Problem, the first card of the list by Votes.
open_page "/?orden=votos"
[[ "${E2E_BODY}" =~ id=\"problema-([1-9][0-9]*)\" ]] ||
    fail "the list by Votes shows no Problem; seed the stack with 'just prod-local --seed'"
seeded="${BASH_REMATCH[1]}"
seeded_login="/entrar?destino=problema-${seeded}"

check "logged out, both pills on a Problem's page link to ${seeded_login}"
open_page "/problemas/${seeded}"
seeded_page="${E2E_PAGE}"
every_pill_links_to "${seeded_login}"
[[ "${E2E_PILLS}" == 2 ]] || fail "${seeded_page} shows ${E2E_PILLS} pills, not 2"
[[ "${E2E_BODY}" =~ aria-label=\"Votar\ \(([0-9]+)\ votos?\)\" ]] || fail "${seeded_page}'s pill names no count"
seeded_votes="${BASH_REMATCH[1]}"
[[ "${seeded_votes}" -gt 0 ]] || fail "the most voted Problem has no Vote; seed the stack with 'just prod-local --seed'"
look_within "${LINE[@]}"
expect_page "<p>${INVITE}</p>" "line \"${INVITE}\""
pass

# A login with no destination lands on the welcome at /?aviso=bienvenida, which the router's
# tests check; this run spends its one Login code on the way back from a pill.
check "a new Member logs in through the pill on a Problem's page and lands back on it, having cast nothing"
log_in_new_member "${email}" "${username}" "${seeded_login}"
[[ "${E2E_PAGE}" == "${seeded_page}" ]] ||
    fail "logging in from ${seeded_login} landed on ${E2E_PAGE}, not on ${seeded_page}"
expect_page "<a href=\"/perfil\">${username}</a>" "link to /perfil named ${username}"
expect_problem_pills Votar "${seeded_votes}" "${INVITE}"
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
    expect_location "^${page//\?/\\?}#problema-${number}\$"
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

# Presses the pill of the Problem this run posted from its page, the one in the part of the page
# from $1 to $2, which $3 describes, and expects to land back on that page.
press_problem_pill() {
    look_within "$1" "$2" "$3"
    read_form
    press
    expect_location "^${problem}\$"
    follow
}

# The page's description and Open Graph tags, one per line.
metadata() {
    grep -oE '<meta (name|property)="(description|og:[a-z:]+)" content="[^"]*"' <<<"${E2E_BODY}" || true
}

check "the pills on the page of a Problem nobody voted for invite the first Vote"
open_page "${problem}"
expect_problem_pills Votar 0 "${INVITE_FIRST}"
metadata_at_0="$(metadata)"
[[ "${metadata_at_0}" == *'<meta name="description"'* ]] || fail "${problem} has no description"
pass

check "a press of a pill on a page left open after the session ended answers 303 to /entrar?destino=problema-${number}"
look_within "${HEADING[@]}"
read_form
press_without_cookies
expect_location "^/entrar\\?destino=problema-${number}\$"
pass

check "a Member casts a Vote from the pill beside a Problem's title and lands back on its page, filled"
open_page "${problem}"
press_problem_pill "${HEADING[@]}"
expect_problem_pills "Quitar mi voto" 1 "${VOTED}"
pass

check "the page's description and Open Graph tags do not carry the count"
[[ "$(metadata)" == "${metadata_at_0}" ]] ||
    fail "the description or an Open Graph tag of ${problem} changed when its count went from 0 to 1"
pass

check "a Member withdraws the Vote from the pill under a Problem's description and lands back on its page, outlined"
open_page "${problem}"
press_problem_pill "${LINE[@]}"
expect_problem_pills Votar 0 "${INVITE_FIRST}"
pass

check "a Member casts a Vote from the pill under a Problem's description and withdraws it from the one beside the title"
open_page "${problem}"
press_problem_pill "${LINE[@]}"
expect_problem_pills "Quitar mi voto" 1 "${VOTED}"
press_problem_pill "${HEADING[@]}"
expect_problem_pills Votar 0 "${INVITE_FIRST}"
pass

check "a Blocked Member's press of a pill on the list is refused, and the list says so"
"${E2E_COMPOSE[@]}" exec -T prod backend member block --username "${username}" --reason spam >/dev/null ||
    fail "'backend member block' failed in the prod container"
open_page /
look_within "${card}" '</article>' "card of Problem ${number}"
read_form desde
press
expect_location "^/\\?error=voto-bloqueado#problema-${number}\$"
follow
expect_page "No se contó tu voto: tu acceso para publicar y votar está bloqueado." "notice that the Vote was not counted"
expect_pill Votar "Votar (0 votos)"
pass

check "a Blocked Member's press of a pill on a Problem's page is refused, and the page says so above the back link"
open_page "${problem}"
look_within "${HEADING[@]}"
read_form
press
expect_location "^${problem}\\?error=voto-bloqueado\$"
follow
before_back_link="${E2E_BODY%%<p class=\"back-link\">*}"
[[ "${before_back_link}" == *"No se contó tu voto: tu acceso para publicar y votar está bloqueado."* ]] ||
    fail "${E2E_PAGE} shows no notice that the Vote was not counted above the back link"
[[ "${E2E_BODY}" =~ \<link\ rel=\"canonical\"\ href=\"([^\"]*)\" && "${BASH_REMATCH[1]}" == *"${problem}" ]] ||
    fail "${E2E_PAGE}'s canonical link is not ${problem}, with no outcome code"
expect_problem_pills Votar 0 "${INVITE_FIRST}"
pass

check "a Hidden Problem's page, read by its poster, shows no pill and no line"
"${E2E_COMPOSE[@]}" exec -T prod backend problem hide --number "${number}" --reason spam >/dev/null ||
    fail "'backend problem hide' failed in the prod container"
open_page "${problem}"
expect_page "Este problema fue ocultado por el equipo del sitio." "notice that the Problem is Hidden"
count_pills
[[ "${E2E_PILLS}" == 0 ]] || fail "${problem}, Hidden, shows ${E2E_PILLS} pills"
[[ "${E2E_BODY}" != *'class="vote-line"'* ]] || fail "${problem}, Hidden, shows the line under the description"
pass

echo "e2e: every check passed"
