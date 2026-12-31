#!/usr/bin/env bash
# The site check, `just e2e`: presses the forms of the running site as a browser would, and
# checks where each 303 sends it and what the page then shows. It runs against the stack
# `just prod-local --seed` started, since it reads the Login code from the `prod` container's
# log; it cannot run against production, where codes are emailed.
#
# Each run logs in a fresh Member, with a fresh address and Username, so a run never depends on
# the one before on the same stack, and a second fresh Member to see a Problem it did not post
# and the first one's Public page as someone else. It also logs in the seed's vecina, to read the
# sample Solution that is Hidden as its poster, and the seed's tendera, on the way from "Publicar una
# Solución" to its first step, and the seed's ciclista, through the pill of a Solution's card: five
# Login codes per run, under the login limits (ADR 0015). Their
# addresses are the same in every run, so a run starts by forgetting, in the `prod-db` container, the
# codes an earlier one had sent to them, which would refuse another within a minute.
#
# A change that adds a form the browser posts adds at least one check here that presses it from
# the rendered page (read_form, fill, press) and follows the 303 (follow). The helpers are in
# e2e/lib.sh.
#
# The logged-out checks of the pill read the sample Problems and Votes the seed adds, before any
# Member logs in, and the run logs in through the pill of the seed's most voted Problem. The
# Member this run logs in is Blocked near its end, with `backend member block` run in the `prod`
# container, and the Problem it posted is then Hidden with `backend problem hide`, then removed by
# its poster from its confirmation page, which is the run's last use of it, with its consent moved
# back to an older Privacy notice in the `prod-db` container for that removal and its Solution's,
# which comes after it, so that its Public page is read with a Solution and no Problem in between.
#
# The Problem the run posts gets its Images from the form its page links to: a text file and a
# file over 8 MB come back refused, then a JPEG of the repository is added, which its page then
# shows, then two more, after which the form says the Problem holds three; its poster then
# deletes the third from its confirmation page. Once it is Hidden, an Image's address answers
# its poster alone, who may still delete it.
#
# The Member this run logs in sets an Avatar from /perfil, which their Public page then shows,
# changes it, removes it and sets it again, the third of the day, so /perfil then says the
# daily cap; once Blocked, they remove it. An `error` /perfil does not know shows one generic
# line at its top, and an `aviso` it does not know shows nothing.
#
# "Soluciones" on a Problem's page is read from the seed's Problem 1, which three sample Solutions
# address, and 5, which none does. The second Member logs in through the block "Proponer una
# Solución" of the run's Problem, pastes the addresses of the sample Repositories there, which the
# backend answers for without a network (CONTRIBUTING.md lists them), and, once they are needed
# for nothing else, spends the rest of their 20 checks of the day. The first Member posts one sample
# Repository as a Solution for the seed's Problem 5, says that it addresses 6 too and undoes that,
# after one press in vain while `backend solution hide` has the Solution Hidden. Posting and saying so
# leaves the block closed to them for a minute, so it is not the one who spends checks; the run
# starts by removing that Solution, with `backend solution remove` in the `prod` container, when
# an earlier run that failed on the same stack left it.
#
# The second Member also gives those addresses at /publicar/solucion, where posting a Solution starts
# from its Repository. tendera, on whom no later check counts a limit, goes on from there and posts
# another sample Repository for the seed's Problem 2, found by the search in the form, then for 9, hers,
# which the new Problem she writes in the form repeats, and then with a new one; each of those
# Solutions is removed at once, as at the start of a run, and so is the new Problem. The poster reads the posting cap there, then the block, and the second Member
# the limit of checks.
#
# The block "¿Atiende otro Problema?" is walked on that Solution's page by the second Member, who
# searches the seed's Problems, says that it addresses 2 too and undoes it on that one's page; vecina
# logs in through the block of the sample Solution 2.
#
# The Votes on Solutions are cast by the first Member on the seed's Solutions 12, under no Category, 4 and
# 1, and withdrawn; those an earlier run that failed left are forgotten when a run starts, since the
# lists by Votes are read in the seed's order.
#
# Those on Comments are cast by the first Member on the Comment 1, the Reply 2 and the Comments 48 and
# 29, which are on the second page of their thread most voted first and newest first, and withdrawn, and
# are forgotten when a run starts in the same way, since a thread is read in the order of its Votes. A
# Member logs in from the pill of the Reply 2.
#
# The cards of both kinds are read from the seed's Solutions 1, 2 and 3 and Problems 1, 4 and 5, one
# check storing for a moment that 2 addresses 5 and hiding the Problem 1 and the Solution 3.
#
# A Solution's page is read from the seed's Solutions, logged out, and from the one the run posts,
# which its Problem links to, as its poster and as another Member. Its poster edits that one, and
# removes it from its confirmation page near the end, Blocked and on an older consent. The
# confirmations that count more are read as vecina, of her sample posts, and never pressed.
#
# Nobody logged in reports that Solution, the run's Problem and the seed's Comment 48. One client
# may send three Reports an hour, which those are, so a run starts by forgetting, in the `prod-db`
# container, which client sent the earlier ones, as the hourly cleanup does after a day.
#
# The threads of Comments, the lines of removed and Hidden ones included, are read logged out from
# the seed's, tendera having an Avatar for one read, and the address of a Comment is followed into
# its page. Two Members of their own log in from "Entra para comentar" and from "Responder", on
# their first login and on a later one, and write nothing. The Comment 1 is Hidden for a moment with
# `backend comment hide`, and vecina reads her own Hidden ones. The run's first Member writes theirs
# on the Problem the run posts, and edits two, before they are Blocked, and those are removed from
# the thread or with `backend comment remove` within the same checks. A Comment and a Reply more are
# written from the second page of the seed's Problem 4, newest first, and deleted in the same check, or
# when a run starts if an earlier one failed within it. Three more are written in the
# `prod-db` container for a moment, one for a read of the edit page under a Hidden Solution, one that
# a Blocked Member may not edit and removes, and one under somebody else's Hidden Solution, which
# they remove from the list of their own Comments. Before the block, their consent is moved back to an
# older Privacy notice, to read the threads of the Problem and the Solution they posted, with a Comment
# of theirs stored under each for that check, and they
# accept the one in force; Blocked, and on an older consent again, they accept it once more, from
# the page that asks for it. vecina's list is read, and nothing removed from it.
#
# The Privacy notice and the Posting rules are read logged out, for what they say of Comments.
#
# The search's checks run logged out before any Member logs in, on the words the seed's comments
# name, and then read the `prod` container's log for those words; the Problem the run posts is
# searched for by its poster once before it is Hidden and once after, and the Solution the run
# posts once it is posted.
#
# Usage: e2e/run.sh <url> <Compose command that reaches the prod and prod-db containers...>
set -euo pipefail

[[ $# -ge 2 ]] || {
    echo "usage: e2e/run.sh <url> <Compose command that reaches the prod and prod-db containers...>" >&2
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
other_email="e2e-${run}-otra@example.test"
other_username="e2f_${run}"
# The poster's Public page: the Username this run picked is already in its folded form.
public_page="/miembros/${username}"

check "the site answers"
request GET /api/health/ready
[[ "${E2E_STATUS}" == 200 ]] ||
    fail "/api/health/ready answered ${E2E_STATUS}; start the stack with 'just prod-local --seed'"
pass

# Runs the statement $1 in the prod-db container, which $2 describes, and prints what it answers.
run_sql() {
    "${E2E_COMPOSE[@]}" exec -T prod-db psql -U postgres -d problem_repo -v ON_ERROR_STOP=1 -qtA -c "$1" ||
        fail "$2 failed in the prod-db container"
}

# Removes the Solution of the Repository at the address $1, with no scheme, if there is one, which
# frees it to be posted again.
remove_solution_of() {
    local posted
    posted="$(run_sql "SELECT number FROM solutions WHERE host || '/' || path = '$1'" "looking for the Solution of $1")"
    [[ -z "${posted}" ]] ||
        "${E2E_COMPOSE[@]}" exec -T prod backend solution remove --number "${posted}" --reason spam >/dev/null ||
        fail "'backend solution remove' failed in the prod container"
}

# The sample Repositories this run posts as Solutions, the first with no licence: those an earlier
# run on this stack posted of them are removed first, and what tendera posted then no longer counts
# toward their limits.
NEW_REPOSITORY="github.com/minka-ec/farmacias-de-turno"
STANDALONE_REPOSITORY="gitlab.com/minka-ec/salud/turnos-medicos"
remove_solution_of "${NEW_REPOSITORY}"
remove_solution_of "${STANDALONE_REPOSITORY}"
# Forgets the removed posts of the kind $1, `solution` or `problem`, that count toward tendera's limits.
forget_what_tendera_posted() {
    run_sql "DELETE FROM removed_posts USING members
             WHERE posted_by = members.id AND username = 'tendera' AND kind = '$1'" "forgetting what tendera posted"
}
forget_what_tendera_posted solution

# Removes the Problem that tendera's Solution was posted with, which an earlier run that failed on this
# stack may have left: the only one of hers this titled.
NEW_PROBLEM_TITLE="Nadie sabe a qué hora pasa la basura"
remove_the_new_problem() {
    local posted
    posted="$(run_sql "SELECT number FROM problems WHERE title LIKE '${NEW_PROBLEM_TITLE}%'" "looking for tendera's Problem")"
    [[ -z "${posted}" ]] ||
        "${E2E_COMPOSE[@]}" exec -T prod backend problem remove --number "${posted}" --reason spam >/dev/null ||
        fail "'backend problem remove' failed in the prod container"
    forget_what_tendera_posted problem
}
remove_the_new_problem

# Undoes what the check of the cards' counts stores and hides: at its end, and here in case an
# earlier run on this stack failed within it, since the checks before it read those posts.
restore_the_pairing() {
    "${E2E_COMPOSE[@]}" exec -T prod-db psql -U postgres -d problem_repo -v ON_ERROR_STOP=1 -qtA \
        -c "DELETE FROM solution_addresses_problem USING solutions, problems
            WHERE solutions.id = solution_id AND problems.id = problem_id
              AND solutions.number = 2 AND problems.number = 5" ||
        fail "deleting that Solution 2 addresses Problem 5 failed in the prod-db container"
    # Each refuses a post that is not Hidden, which is what this is for.
    "${E2E_COMPOSE[@]}" exec -T prod backend problem unhide --number 1 >/dev/null 2>&1 || true
    "${E2E_COMPOSE[@]}" exec -T prod backend solution unhide --number 3 >/dev/null 2>&1 || true
}
restore_the_pairing
# And the Problems 2 and 9, which the walk of the form at /publicar/solucion/formulario hides for a moment.
"${E2E_COMPOSE[@]}" exec -T prod backend problem unhide --number 2 >/dev/null 2>&1 || true
"${E2E_COMPOSE[@]}" exec -T prod backend problem unhide --number 9 >/dev/null 2>&1 || true
# And the Solution 2, which a check of the Reports on Comments hides for a moment.
"${E2E_COMPOSE[@]}" exec -T prod backend solution unhide --number 2 >/dev/null 2>&1 || true
# And the Comment 1, which a check of the threads hides for a moment.
"${E2E_COMPOSE[@]}" exec -T prod backend comment unhide --number 1 >/dev/null 2>&1 || true

"${E2E_COMPOSE[@]}" exec -T prod-db psql -U postgres -d problem_repo -v ON_ERROR_STOP=1 -qtA \
    -c "DELETE FROM sent_login_codes WHERE address IN ('vecina@example.test', 'tendera@example.test', 'ciclista@example.test')" ||
    fail "forgetting the Login codes sent to vecina, tendera and ciclista failed in the prod-db container"

run_sql "DELETE FROM solution_votes USING members
         WHERE member_id = members.id AND username LIKE 'e2e%'" "forgetting the Votes of earlier runs on Solutions"
run_sql "DELETE FROM comment_votes USING members
         WHERE member_id = members.id AND username LIKE 'e2e%'" "forgetting the Votes of earlier runs on Comments"

# Deletes what the runs' Members wrote in the seed's long thread, on the Problem 4, whose pages the checks
# read: at the end of the check that writes there, and here in case an earlier run failed within it.
forget_long_thread_writing() {
    run_sql "DELETE FROM comments USING problems, members
             WHERE problem_id = problems.id AND problems.number = 4
               AND comments.posted_by = members.id AND username LIKE 'e2e%'" "deleting the runs' Comments on the Problem 4"
}
forget_long_thread_writing

"${E2E_COMPOSE[@]}" exec -T prod-db psql -U postgres -d problem_repo -v ON_ERROR_STOP=1 -qtA \
    -c "UPDATE reports SET client = NULL WHERE client IS NOT NULL" ||
    fail "forgetting the client of the Reports already sent failed in the prod-db container"

# A search carries the words searched in its query string, so both request logs record the path
# alone, for every route (spec #268). The request id, unique to the run, picks this request's
# lines out of the `prod` container's log. /entrar calls the API with no query string, so this
# holds Node's log; the router's tests hold Rust's.
check "the request log holds the path of a request and never its query string"
log_id="e2e-${run}-path"
request GET "/entrar?destino=mas-votados" -H "x-request-id: ${log_id}"
[[ "${E2E_STATUS}" == 200 ]] || fail "/entrar?destino=mas-votados answered ${E2E_STATUS}"
received=""
for _ in $(seq 10); do
    lines="$(prod_log_lines "\"request_id\":\"${log_id}\"")"
    received="$(grep -F '"message":"request received"' <<<"${lines}" || true)"
    [[ -n "${received}" ]] && break
    sleep 1
done
[[ -n "${received}" ]] || fail "the prod container's log has no \"request received\" line for request ${log_id}"
[[ "${received}" == *'"uri":"/entrar"'* ]] || fail "the request log does not hold the path /entrar: ${received}"
[[ "${lines}" != *destino* && "${lines}" != *mas-votados* ]] ||
    fail "a line of the prod container's log holds the query string: ${lines}"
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

# The field $1 of the form read last holds $2.
expect_field() {
    form_has "$1" || fail "the form on ${E2E_PAGE} has no field named $1"
    [[ "${E2E_FORM_VALUES[${E2E_FIELD}]}" == "$2" ]] ||
        fail "the field $1 on ${E2E_PAGE} holds \"${E2E_FORM_VALUES[${E2E_FIELD}]}\", not \"$2\""
}

# The search's checks read the words the seed's comments name (backend/seeds/dev.sql): `árboles`
# typed without its accent, `semafaro` for "Semáforo", a word nothing holds, and `barrio`, which
# more than 20 Problems hold; and of Solutions, `mercado`, held by one of each kind, `decibeles`,
# held by a Solution alone, `brújula` typed without its accent, `yachay`, the name of a Repository
# alone, `virtal` for "Fila virtual", and `minka`, which more than 20 Solutions hold and no
# Problem. None of them is in an address the run opens otherwise but a Solution's slug, so the
# check of the log below can tell they were never logged.
SEARCHED=(arboles semafaro xilofono barrio mercado decibeles brujula yachay virtal minka)
NOINDEX='<meta name="robots" content="noindex, follow"/>'
NO_WORDS_BOX='<form class="search-page-form"'

# The canonical link of the page fetched last; empty when it has none.
canonical() {
    if [[ "${E2E_BODY}" =~ \<link\ rel=\"canonical\"\ href=\"([^\"]*)\" ]]; then
        printf '%s' "${BASH_REMATCH[1]}"
    fi
}

# The page fetched last has the canonical link of the list of every Problem.
expect_problem_list_canonical() {
    [[ "$(canonical)" == "${site_origin}/problemas" ]] ||
        fail "${E2E_PAGE}'s canonical link is \"$(canonical)\", not the list of Problems', ${site_origin}/problemas"
}

# The page fetched last, a state of /buscar, is noindex with the canonical link of the list of Problems.
expect_search_metadata() {
    expect_page "${NOINDEX}" 'noindex, follow'
    expect_problem_list_canonical
}

# The site's origin as its canonical links write it, which the home page's is.
open_page /
site_origin="$(canonical)"
site_origin="${site_origin%/}"
[[ -n "${site_origin}" ]] || fail "/ has no canonical link"

# The page fetched last, /buscar for the words $1, shows the line of counts "Problemas ($2) ·
# Soluciones ($3)", each a link to its kind's results, and marks the one it shows, $4, `problems`
# or `solutions`. The words are typed as they go in an address.
expect_search_counts() {
    local problems="href=\"/buscar?q=$1&amp;tipo=problemas\">Problemas ($2)</a>"
    local solutions="href=\"/buscar?q=$1&amp;tipo=soluciones\">Soluciones ($3)</a>"
    case "$4" in
        problems) problems="aria-current=\"page\" ${problems}" ;;
        solutions) solutions="aria-current=\"page\" ${solutions}" ;;
    esac
    expect_page "<p class=\"list-counts\"><a ${problems} · <a ${solutions}</p>" "counts \"Problemas ($2) · Soluciones ($3)\", the $4 marked"
}

# The page fetched last is the Public page at $1: its line of counts links to both its lists, with
# $2 Problems and $3 Solutions, and marks the one it shows, $4, `problems` or `solutions`.
expect_public_page_counts() {
    local problems="href=\"$1\">Problemas ($2)</a>" solutions="href=\"$1/soluciones\">Soluciones ($3)</a>"
    case "$4" in
        problems) problems="aria-current=\"page\" ${problems}" ;;
        solutions) solutions="aria-current=\"page\" ${solutions}" ;;
    esac
    expect_page "<p class=\"list-counts\"><a ${problems} · <a ${solutions}</p>" "counts \"Problemas ($2) · Soluciones ($3)\", the $4 marked"
}

# The site's name, as every page's title and footer write it.
SITE_NAME="Problem Repository"

# The links and forms of the site header of the page fetched last, in the header's order, one per
# line: a link as its address and its text, starting with `*` when it carries
# aria-current="page", and a form as `form` and its action. The Member menu opens with `menu` and
# closes with `end menu`; within it the Username, plain text, is `text` and the Username, and the
# rule is `rule`.
header_parts() {
    local header tag href text
    header="${E2E_BODY#*<header class=\"site-header\">}"
    [[ "${header}" != "${E2E_BODY}" ]] || fail "${E2E_PAGE} shows no site header"
    header="${header%%</header>*}"
    while IFS= read -r tag; do
        case "${tag}" in
            '<form '*)
                printf 'form %s\n' "$(attribute "${tag}" action)"
                continue
                ;;
            '<details '* | '<details>') printf 'menu\n'; continue ;;
            '</details>') printf 'end menu\n'; continue ;;
            '<hr'*) printf 'rule\n'; continue ;;
            '<p '*)
                text="${tag%</p>}"
                printf 'text %s\n' "${text##*>}"
                continue
                ;;
        esac
        href="$(attribute "${tag%%>*}>" href)"
        text="${tag%</a>}"
        text="${text##*>}"
        [[ "${tag%%>*}" != *' aria-current="page"'* ]] || href="*${href}"
        printf '%s %s\n' "${href}" "${text}"
    done < <(grep -oE '<a [^>]*>[^<]*</a>|<form [^>]*>|<details( [^>]*)?>|</details>|<hr[^>]*>|<p class="member-menu-username">[^<]*</p>' <<<"${header}")
}

# The site header of the page fetched last holds the links and forms $1 lists, as header_parts
# writes them, in that order and nothing else among them, and not the site's name, which the
# footer holds.
expect_header() {
    local parts header
    header="${E2E_BODY#*<header class=\"site-header\">}"
    [[ "${header%%</header>*}" != *"${SITE_NAME}"* ]] || fail "the header of ${E2E_PAGE} holds the site's name"
    parts="$(header_parts)"
    [[ "${parts}" == "$1" ]] || fail "the header of ${E2E_PAGE} holds \"${parts//$'\n'/ | }\", expected \"${1//$'\n'/ | }\""
}

# "Problemas" and "Soluciones" as header_parts writes them, the one whose address is $1 marked as
# the current page; $1 may be empty.
header_lists() {
    local problems="/problemas Problemas" solutions="/soluciones Soluciones"
    [[ "$1" != /problemas ]] || problems="*${problems}"
    [[ "$1" != /soluciones ]] || solutions="*${solutions}"
    printf '%s\n%s' "${problems}" "${solutions}"
}

# The header of the page fetched last, logged out, holding "Problemas", "Soluciones", the search
# box and "Entrar", and neither way to post; $1 names the link marked as the current page,
# by its address, or is empty.
expect_logged_out_header() {
    expect_header "$(header_lists "$1")"$'\n''form /buscar'$'\n''/entrar Entrar'
}

# The header of the page fetched last, logged in as ${username} or as $3, holding "Problemas", "Soluciones",
# the search box and the Member menu, and nothing outside the menu after the search box: within
# it, the Username as text, "Publicar un Problema", "Publicar una Solución", "Mi perfil", "Mi página
# pública", a rule and "Salir". $1 names the link marked as the current page, or is empty. The menu's control, named
# with the Username alone, is the Avatar at the address $2 or, when $2 is empty, the circle with
# the Username's first letter in capitals. The run's Usernames are already in their folded form.
expect_member_header() {
    local member="${3:-${username}}"
    expect_header "$(header_lists "$1")"$'\n''form /buscar'$'\n''menu'$'\n'"text ${member}"$'\n''/publicar Publicar un Problema'$'\n''/publicar/solucion Publicar una Solución'$'\n''/perfil Mi perfil'$'\n'"/miembros/${member} Mi página pública"$'\n''rule'$'\n''form /api/v1/session/logout'$'\n''end menu'
    local body="${E2E_BODY}" letter="${member:0:1}"
    local control="<summary class=\"member-menu-control\"><span class=\"visually-hidden\">${member}</span>"
    if [[ -n "$2" ]]; then
        control+="<img class=\"avatar-circle\" src=\"$2\" alt=\"\" width=\"256\" height=\"256\"/></summary>"
    else
        control+="<span class=\"avatar-circle avatar-circle-letter\" aria-hidden=\"true\">${letter^^}</span></summary>"
    fi
    look_within '<header class="site-header">' '</header>' 'site header'
    local row="${E2E_BODY%%<details*}"
    [[ "${row}" != *">${member}<"* && "${row}" != *'>Salir<'* ]] ||
        fail "the header of ${E2E_PAGE} shows the Username or \"Salir\" outside the Member menu"
    expect_page "${control}" "Member menu's control for ${member}${2:+ showing the Avatar $2}"
    expect_page '<form action="/api/v1/session/logout" method="post">' 'log-out form POSTing to the API in the Member menu'
    E2E_BODY="${body}"
}

# The page fetched last has the site's name in its title and, leading home, in its footer.
expect_site_name() {
    [[ "${E2E_BODY}" =~ \<title\>[^\<]*"${SITE_NAME}"\</title\> ]] || fail "the title of ${E2E_PAGE} does not hold the site's name"
    local footer="${E2E_BODY#*<footer class=\"site-footer\">}"
    [[ "${footer}" != "${E2E_BODY}" ]] || fail "${E2E_PAGE} shows no site footer"
    footer="${footer%%</footer>*}"
    [[ "${footer}" == *"<a href=\"/\">${SITE_NAME}</a>"* ]] || fail "the footer of ${E2E_PAGE} does not hold the site's name as a link to /"
}

# A Public page fetched last shows the sentence $1 in place of a list.
expect_empty_list() {
    expect_page "<div class=\"public-page-empty\"><p>$1</p>" "sentence \"$1\" in place of a list"
}

# The page fetched last links to the outside address $1 with the text $2, vouching for nothing.
expect_outside_link() {
    local link
    link="$(grep -oE '<a [^>]*>[^<]*</a>' <<<"${E2E_BODY}" | grep -F " href=\"$1\"" | grep -F ">$2</a>" || true)"
    [[ -n "${link}" ]] || fail "${E2E_PAGE} shows no link to $1 named \"$2\""
    [[ "${link}" == *' rel="nofollow ugc noopener"'* ]] || fail "the link to $1 has no rel=\"nofollow ugc noopener\": ${link}"
}

# Narrows a list of Solutions fetched last to the card of the one at the address $1, named $2.
look_within_solution_card() {
    local number="${1#/soluciones/}"
    look_within "<article class=\"solution-card\" id=\"solucion-${number%%-*}\"><div class=\"solution-head\"><h2><a href=\"$1\">$2</a>" \
        '</article>' "card of the Solution at $1"
}

# The numbers of the Problems whose cards the page fetched last shows, one per line, in order.
card_numbers() {
    grep -oE 'id="problema-[0-9]+"' <<<"${E2E_BODY}" | grep -oE '[0-9]+' || true
}

check "the header's search box, filled with a seeded word typed without its accent, opens its results"
open_page /
read_form q
fill q arboles
press
[[ "${E2E_PAGE}" == "/buscar?q=arboles" ]] || fail "the header's box opened ${E2E_PAGE}, not /buscar?q=arboles"
expect_page '<h1>Resultados para «arboles»</h1>' 'heading "Resultados para «arboles»"'
[[ "${E2E_BODY}" =~ \>Problemas\ \(([1-9][0-9]*)\)\</a\> ]] || fail "${E2E_PAGE} shows no count of Problems found"
arboles_count="${BASH_REMATCH[1]}"
expect_search_counts arboles "${arboles_count}" 0 problems
expect_page '>Árboles caídos que nadie retira</a>' 'card of "Árboles caídos que nadie retira"'
expect_search_metadata
read_form q
expect_field q arboles
pass

# A result's pill sends no `desde` (spec #268): the Vote returns to the Problem's page.
check "logged out, a result's pill links to the login that comes back to its Problem"
card_number="${E2E_BODY%%>Árboles caídos que nadie retira</a>*}"
card_number="${card_number##*id=\"problema-}"
card_number="${card_number%%\"*}"
look_within "id=\"problema-${card_number}\"" '</article>' 'card of "Árboles caídos que nadie retira"'
every_pill_links_to "/entrar?destino=problema-${card_number}"
pass

check "a typo shows similar Problems under their line, with a count of 0 and no page links"
open_page "/buscar?q=semafaro"
expect_page '<p class="search-similar">No encontramos «semafaro». Resultados parecidos:</p>' 'line "Resultados parecidos"'
expect_page '>Semáforo apagado en la avenida principal</a>' 'card of "Semáforo apagado en la avenida principal"'
expect_search_counts semafaro 0 0 problems
[[ "${E2E_BODY}" != *'class="page-links"'* ]] || fail "${E2E_PAGE} shows page links under similar Problems"
expect_search_metadata
pass

check "a word nothing holds shows the fruitless sentences and a link to /publicar, on either kind"
for page in "/buscar?q=xilofono" "/buscar?q=xilofono&tipo=soluciones"; do
    open_page "${page}"
    kind=problems
    [[ "${page}" == *soluciones ]] && kind=solutions
    expect_search_counts xilofono 0 0 "${kind}"
    look_within '<div class="search-nothing">' '</div>' 'fruitless search'
    expect_page 'No encontramos ningún Problema ni ninguna Solución con «xilofono».' 'sentence that nothing of either kind holds «xilofono»'
    expect_page 'publica el Problema: desde su página, cualquiera puede proponer una Solución.' 'sentence that a Solution is proposed from a Problem'
    expect_page '<a class="button" href="/publicar">Publicar un Problema</a>' '"Publicar un Problema" linking to /publicar'
done
pass

check "a word both kinds hold shows both counts as links and opens on the Problems, and tipo=soluciones shows the Solutions as a Public page's cards"
open_page "/buscar?q=mercado"
expect_search_counts mercado 1 1 problems
expect_page '>Baños públicos cerrados en el mercado</a>' 'card of the Problem "Baños públicos cerrados en el mercado"'
[[ "${E2E_BODY}" != *'class="solution-card"'* ]] || fail "${E2E_PAGE} shows a Solution's card among the Problems"
open_page "/buscar?q=mercado&tipo=soluciones"
expect_search_counts mercado 1 1 solutions
[[ "${E2E_BODY}" != *'class="problem-card"'* ]] || fail "${E2E_PAGE} shows a Problem's card among the Solutions"
look_within_solution_card /soluciones/20-llaves-del-mercado "Llaves del mercado"
expect_outside_link https://github.com/minka-ec/llaves-del-mercado github.com/minka-ec/llaves-del-mercado
expect_page 'Publicada por <a href="/miembros/tendera">tendera</a> el <time' 'line "Publicada por tendera"'
open_page "/buscar?q=mercado&tipo=problemas"
expect_search_counts mercado 1 1 problems
pass

check "a word only Solutions hold opens on them with no tipo, and the Problems' side says so, links to them and invites to post"
open_page "/buscar?q=decibeles"
expect_search_counts decibeles 0 1 solutions
look_within_solution_card /soluciones/12-hora-de-dormir "Hora de dormir"
open_page "/buscar?q=decibeles&tipo=problemas"
expect_search_counts decibeles 0 1 problems
look_within '<div class="search-nothing">' '</div>' 'side of the Problems with none'
expect_page 'Ningún Problema coincide con «decibeles». <a href="/buscar?q=decibeles&amp;tipo=soluciones">Ver 1 Solución</a>' 'sentence that no Problem matches, linking to the Solution'
expect_page '<p>Si es un Problema que nadie ha contado, <a href="/publicar">publícalo</a>.</p>' 'invitation to post the Problem'
pass

check "a word only Problems hold shows on the Solutions' side that none matches and links to the Problems, with no invitation to post"
open_page "/buscar?q=arboles&tipo=soluciones"
expect_search_counts arboles "${arboles_count}" 0 solutions
look_within '<div class="search-nothing">' '</div>' 'side of the Solutions with none'
expect_page "Ninguna Solución coincide con «arboles». <a href=\"/buscar?q=arboles&amp;tipo=problemas\">Ver ${arboles_count} Problema" 'sentence that no Solution matches, linking to the Problems'
[[ "${E2E_BODY}" != *'/publicar'* ]] || fail "the Solutions' side of ${E2E_PAGE} invites to post a Problem"
pass

check "a Solution is found by a word of its description typed without its accent, and by its Repository's name alone"
open_page "/buscar?q=brujula"
expect_search_counts brujula 0 1 solutions
look_within_solution_card /soluciones/11-calles-con-nombre "Calles con nombre"
open_page "/buscar?q=yachay"
expect_search_counts yachay 0 1 solutions
look_within_solution_card /soluciones/8-tareas-sin-conexion "Tareas sin conexión"
pass

check "a mistyped Solution's name offers similar Solutions, with a count of 0 and no page links, and with no tipo the Problems' side links to them"
open_page "/buscar?q=virtal&tipo=soluciones"
expect_search_counts virtal 0 0 solutions
expect_page '<p class="search-similar">No encontramos «virtal». Resultados parecidos:</p>' 'line "Resultados parecidos"'
look_within_solution_card /soluciones/5-fila-virtual "Fila virtual"
[[ "${E2E_BODY}" != *'class="page-links"'* ]] || fail "${E2E_PAGE} shows page links under similar Solutions"
open_page "/buscar?q=virtal"
expect_search_counts virtal 0 0 problems
look_within '<div class="search-nothing">' '</div>' 'side of the Problems with none'
expect_page 'Ningún Problema coincide con «virtal». <a href="/buscar?q=virtal&amp;tipo=soluciones">Ver Soluciones parecidas</a>' 'sentence that no Problem matches, linking to the similar Solutions'
pass

check "/buscar with no words answers 200 with the wide box, which searches both kinds"
for page in /buscar "/buscar?q=" "/buscar?q=+++" "/buscar?tipo=soluciones"; do
    open_page "${page}"
    [[ "${E2E_PAGE}" == "${page}" ]] || fail "${page} redirected to ${E2E_PAGE}"
    expect_page '<h1>Buscar</h1>' 'heading "Buscar"'
    expect_page '<p>Busca entre los Problemas y las Soluciones publicados.</p>' 'sentence "Busca entre los Problemas y las Soluciones publicados."'
    expect_page "${NO_WORDS_BOX}" 'wide search box'
    expect_page '<label class="visually-hidden" for="search-page-words">Buscar Problemas y Soluciones</label>' 'hidden label "Buscar Problemas y Soluciones"'
    expect_search_metadata
done
pass

check "a word more than 20 Problems hold shows page links, and its second page other cards"
open_page "/buscar?q=barrio"
first_page="$(card_numbers)"
[[ "$(wc -l <<<"${first_page}")" == 20 ]] || fail "${E2E_PAGE} shows $(wc -l <<<"${first_page}") cards, not 20"
[[ "${E2E_BODY}" =~ \<span\ aria-current=\"page\"\>Página\ 1\ de\ ([2-9]|[1-9][0-9]+)\</span\> ]] ||
    fail "${E2E_PAGE} shows no page links; seed the stack with 'just prod-local --seed'"
last="${BASH_REMATCH[1]}"
expect_page '<a class="page-links-next" href="/buscar?q=barrio&amp;tipo=problemas&amp;pagina=2">' '"Siguiente" linking to /buscar?q=barrio&tipo=problemas&pagina=2'
open_page "/buscar?q=barrio&pagina=1"
[[ "$(card_numbers)" == "${first_page}" ]] || fail "${E2E_PAGE} is not the page with no pagina"
open_page "/buscar?q=barrio&pagina=2"
second_page="$(card_numbers)"
[[ -n "${second_page}" ]] || fail "${E2E_PAGE} shows no card"
[[ -z "$(comm -12 <(sort <<<"${first_page}") <(sort <<<"${second_page}"))" ]] ||
    fail "${E2E_PAGE} repeats cards of the first page"
expect_page '<a class="page-links-previous" href="/buscar?q=barrio&amp;tipo=problemas">' '"Anterior" linking to /buscar?q=barrio&tipo=problemas'
open_page "/buscar?q=barrio&tipo=problemas&pagina=2"
[[ "$(card_numbers)" == "${second_page}" ]] || fail "${E2E_PAGE} is not the second page of /buscar?q=barrio"
pass

# The numbers of the Solutions whose cards the page fetched last shows, as `card_numbers`.
solution_cards() {
    grep -oE '<article class="solution-card" id="solucion-[0-9]+"' <<<"${E2E_BODY}" | grep -oE '[0-9]+' || true
}

check "a word more than 20 Solutions hold opens on them with page links that keep the words and the tipo, and its second page other cards"
open_page "/buscar?q=minka"
[[ "${E2E_BODY}" =~ \>Soluciones\ \((2[1-9]|[3-9][0-9])\)\</a\> ]] || fail "${E2E_PAGE} counts fewer than 21 Solutions; seed the stack with 'just prod-local --seed'"
minka_count="${BASH_REMATCH[1]}"
expect_search_counts minka 0 "${minka_count}" solutions
first_page="$(solution_cards)"
[[ "$(wc -l <<<"${first_page}")" == 20 ]] || fail "${E2E_PAGE} shows $(wc -l <<<"${first_page}") Solutions, not 20"
expect_page '<span aria-current="page">Página 1 de 2</span>' '"Página 1 de 2"'
expect_page '<a class="page-links-next" href="/buscar?q=minka&amp;tipo=soluciones&amp;pagina=2">' '"Siguiente" linking to /buscar?q=minka&tipo=soluciones&pagina=2'
open_page "/buscar?q=minka&tipo=soluciones&pagina=2"
expect_search_counts minka 0 "${minka_count}" solutions
second_page="$(solution_cards)"
[[ -n "${second_page}" ]] || fail "${E2E_PAGE} shows no Solution"
[[ -z "$(comm -12 <(sort <<<"${first_page}") <(sort <<<"${second_page}"))" ]] ||
    fail "${E2E_PAGE} repeats Solutions of the first page"
expect_page '<a class="page-links-previous" href="/buscar?q=minka&amp;tipo=soluciones">' '"Anterior" linking to /buscar?q=minka&tipo=soluciones'
pass

check "a pagina that is not a number from 1, or past the last page, answers 404"
for page in "/buscar?q=barrio&pagina=0" "/buscar?q=barrio&pagina=abc" "/buscar?q=barrio&pagina=$((last + 1))" \
    "/buscar?q=semafaro&pagina=2" "/buscar?q=xilofono&pagina=2" "/buscar?pagina=2" \
    "/buscar?q=minka&tipo=soluciones&pagina=3" "/buscar?q=minka&tipo=problemas&pagina=2" \
    "/buscar?q=barrio&tipo=soluciones&pagina=2" "/buscar?q=virtal&tipo=soluciones&pagina=2"; do
    request GET "${page}"
    [[ "${E2E_STATUS}" == 404 ]] || fail "${page} answered ${E2E_STATUS}, not 404"
done
pass

check "the sitemap lists no search"
request GET /sitemap.xml
[[ "${E2E_STATUS}" == 200 ]] || fail "/sitemap.xml answered ${E2E_STATUS}"
[[ "${E2E_BODY}" != *'/buscar'* ]] || fail "/sitemap.xml lists /buscar"
pass

# The words reach the site in the address, and the API in its query string; both logs record the
# path alone (spec #268). A last search with an id unique to the run shows the log has caught up.
check "the prod container's log holds none of the words searched"
log_id="e2e-${run}-search"
request GET "/buscar?q=xilofono" -H "x-request-id: ${log_id}"
received=""
for _ in $(seq 10); do
    received="$(prod_log_lines "\"request_id\":\"${log_id}\"" | grep -F '"message":"request received"' || true)"
    [[ -n "${received}" ]] && break
    sleep 1
done
[[ -n "${received}" ]] || fail "the prod container's log has no \"request received\" line for request ${log_id}"
[[ "${received}" == *'"uri":"/buscar"'* ]] || fail "the request log does not hold the path /buscar: ${received}"
# A result's slug holds words of its title or name, so a browser that opens or prefetches it logs
# them in a post's path; that path is left out, and the word anywhere else fails the check.
for word in "${SEARCHED[@]}"; do
    lines="$(prod_log_lines "${word}" | sed -E 's#"uri":"/(problemas|soluciones)/[1-9][0-9]*-[a-z0-9-]*"##' | grep -F "${word}" || true)"
    [[ -z "${lines}" ]] || fail "the prod container's log holds the word searched ${word}: ${lines}"
done
pass

# "1 voto" or "<n> votos", as the pill's accessible name counts.
votes_of() {
    if [[ "$1" == 1 ]]; then printf '1 voto'; else printf '%s votos' "$1"; fi
}

# The two parts of a Problem's page that hold a pill, the first of which a Solution's has too, as `look_within` takes them.
HEADING=('<header class="page-header">' '</header>' "heading of the post")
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

check "logged out, the pill of each Problem on the list newest first links to the login that comes back to it"
open_page /problemas
count_pills
[[ "${E2E_PILLS}" == 20 ]] || fail "${E2E_PAGE} shows ${E2E_PILLS} pills, not 20"
for listed in $(card_numbers); do
    expect_page "href=\"/entrar?destino=problema-${listed}\"" "pill of Problem ${listed}"
done
pass

check "logged out, every pill on the list by Votes links to /entrar?destino=mas-votados"
open_page "/problemas?orden=votos"
every_pill_links_to "/entrar?destino=mas-votados"
pass

check "the order links mark the list's current order"
open_page /problemas
expect_page '<a aria-current="page" href="/problemas">Más recientes</a>' '"Más recientes" marked current'
expect_page '<a href="/problemas?orden=votos">Más votados</a>' '"Más votados" unmarked'
open_page "/problemas?orden=votos"
expect_page '<a href="/problemas">Más recientes</a>' '"Más recientes" unmarked'
expect_page '<a aria-current="page" href="/problemas?orden=votos">Más votados</a>' '"Más votados" marked current'
open_page "/problemas?orden=otra"
expect_page '<a aria-current="page" href="/problemas">Más recientes</a>' '"Más recientes" marked current for an unknown order'
pass

check "the list of more than 20 Problems shows page links, and its second page other cards"
open_page /problemas
first_page="$(card_numbers)"
[[ "$(wc -l <<<"${first_page}")" == 20 ]] || fail "${E2E_PAGE} shows $(wc -l <<<"${first_page}") cards, not 20"
[[ "${E2E_BODY}" =~ \<span\ aria-current=\"page\"\>Página\ 1\ de\ ([2-9]|[1-9][0-9]+)\</span\> ]] ||
    fail "${E2E_PAGE} shows no page links; seed the stack with 'just prod-local --seed'"
last_page="${BASH_REMATCH[1]}"
expect_page '<a class="page-links-next" href="/problemas?pagina=2">' '"Siguiente" linking to /problemas?pagina=2'
open_page "/problemas?pagina=2"
second_page="$(card_numbers)"
[[ -n "${second_page}" ]] || fail "${E2E_PAGE} shows no card"
[[ -z "$(comm -12 <(sort <<<"${first_page}") <(sort <<<"${second_page}"))" ]] ||
    fail "${E2E_PAGE} repeats cards of the first page"
expect_page '<a class="page-links-previous" href="/problemas">' '"Anterior" linking to /problemas'
expect_page '<a aria-current="page" href="/problemas">Más recientes</a>' '"Más recientes" linking to /problemas with no pagina'
expect_page '<a href="/problemas?orden=votos">Más votados</a>' '"Más votados" linking to /problemas?orden=votos with no pagina'
expect_problem_list_canonical
pass

check "the page links of the list by Votes keep orden=votos"
open_page "/problemas?orden=votos"
expect_page '<a class="page-links-next" href="/problemas?orden=votos&amp;pagina=2">' '"Siguiente" linking to /problemas?orden=votos&pagina=2'
open_page "/problemas?orden=votos&pagina=2"
expect_page '<a class="page-links-previous" href="/problemas?orden=votos">' '"Anterior" linking to /problemas?orden=votos'
expect_page '<a href="/problemas">Más recientes</a>' '"Más recientes" linking to /problemas with no pagina'
expect_page '<a aria-current="page" href="/problemas?orden=votos">Más votados</a>' '"Más votados" linking to /problemas?orden=votos with no pagina'
expect_problem_list_canonical
pass

check "a pagina on the list of Problems that is not a number from 1, or past the last page, answers 404"
for page in "/problemas?pagina=0" "/problemas?pagina=abc" "/problemas?pagina=$((last_page + 1))" "/problemas?orden=votos&pagina=$((last_page + 1))"; do
    request GET "${page}"
    [[ "${E2E_STATUS}" == 404 ]] || fail "${page} answered ${E2E_STATUS}, not 404"
done
pass

# Narrows the home page fetched last to its section of $1, `problems` or `solutions`.
look_within_home_section() {
    look_within "<section aria-labelledby=\"home-$1\">" '</section>' "section of the $1"
}

# The six most voted of each kind, as the first six cards of its list by Votes, whose order the
# checks of that list hold.
check "the home page shows the six most voted Problems and the six most voted Solutions, each section with its link and its post button, and marks no list as current"
open_page "/problemas?orden=votos"
most_voted_problems="$(card_numbers | head -n 6)"
open_page "/soluciones?orden=votos"
most_voted_solutions="$(solution_cards | head -n 6)"
[[ "$(paste -sd ' ' - <<<"${most_voted_solutions}")" == "4 12 2 20 15 8" ]] ||
    fail "${E2E_PAGE} starts with the Solutions $(paste -sd ' ' - <<<"${most_voted_solutions}")"
open_page /
home="${E2E_BODY}"
[[ "${E2E_PAGE}" == / ]] || fail "/ redirected to ${E2E_PAGE}"
expect_page '<title>Problemas y Soluciones de la comunidad | Problem Repository</title>' 'title "Problemas y Soluciones de la comunidad"'
expect_page '<a href="/problemas">Problemas</a>' '"Problemas" in the header, unmarked'
look_within_home_section problems
[[ "$(card_numbers)" == "${most_voted_problems}" && "$(wc -l <<<"${most_voted_problems}")" == 6 ]] ||
    fail "the home page shows the Problems $(card_numbers | paste -sd ' ' -), not $(paste -sd ' ' - <<<"${most_voted_problems}")"
[[ -z "$(solution_cards)" ]] || fail "the section of the Problems shows a Solution"
expect_page '<h2 id="home-problems">Problemas</h2><a class="button" href="/publicar">Publicar un Problema</a>' '"Problemas" with "Publicar un Problema"'
expect_page '<a href="/problemas">Ver todos los Problemas</a>' '"Ver todos los Problemas" linking to /problemas'
E2E_BODY="${home}"
look_within_home_section solutions
[[ "$(solution_cards)" == "${most_voted_solutions}" ]] ||
    fail "the home page shows the Solutions $(solution_cards | paste -sd ' ' -), not $(paste -sd ' ' - <<<"${most_voted_solutions}")"
[[ -z "$(card_numbers)" ]] || fail "the section of the Solutions shows a Problem"
expect_page '<h2 id="home-solutions">Soluciones</h2><a class="button" href="/publicar/solucion">Publicar una Solución</a>' '"Soluciones" with "Publicar una Solución"'
expect_page '<a href="/soluciones">Ver todas las Soluciones</a>' '"Ver todas las Soluciones" linking to /soluciones'
pass

check "logged out, the pill of each card on the home page links to the login that comes back to its post"
E2E_BODY="${home}"
count_pills
[[ "${E2E_PILLS}" == 12 ]] || fail "/ shows ${E2E_PILLS} pills, not 12"
for listed in ${most_voted_problems}; do
    expect_page "href=\"/entrar?destino=problema-${listed}\"" "pill of Problem ${listed}"
done
for listed in ${most_voted_solutions}; do
    expect_page "href=\"/entrar?destino=solucion-${listed}\"" "pill of Solution ${listed}"
done
pass

# The seed's most voted Problem, the first card of the list by Votes.
open_page "/problemas?orden=votos"
[[ "${E2E_BODY}" =~ id=\"problema-([1-9][0-9]*)\" ]] ||
    fail "the list by Votes shows no Problem; seed the stack with 'just prod-local --seed'"
seeded="${BASH_REMATCH[1]}"
seeded_login="/entrar?destino=problema-${seeded}"

check "logged out, both pills on a Problem's page link to ${seeded_login}"
open_page "/problemas/${seeded}"
seeded_page="${E2E_PAGE}"
# Without its thread, whose pills lead each to its Comment.
E2E_BODY="${E2E_BODY%%<section class=\"comment-thread\"*}"
every_pill_links_to "${seeded_login}"
[[ "${E2E_PILLS}" == 2 ]] || fail "${seeded_page} shows ${E2E_PILLS} pills, not 2"
[[ "${E2E_BODY}" =~ aria-label=\"Votar\ \(([0-9]+)\ votos?\)\" ]] || fail "${seeded_page}'s pill names no count"
seeded_votes="${BASH_REMATCH[1]}"
[[ "${seeded_votes}" -gt 0 ]] || fail "the most voted Problem has no Vote; seed the stack with 'just prod-local --seed'"
look_within "${LINE[@]}"
expect_page "<p>${INVITE}</p>" "line \"${INVITE}\""
pass

check "a Problem with no Image shows none, and its link preview is the site's picture"
open_page "${seeded_page}"
[[ "${E2E_BODY}" != *'class="post-images"'* ]] || fail "${seeded_page}, with no Image, shows Images"
expect_page "<meta property=\"og:image\" content=\"${E2E_URL}/og-image.png\"/>" "Open Graph image at ${E2E_URL}/og-image.png"
pass

# The seed's Problem 1 is addressed by the sample Solutions 2, 3 and 4, said in that order: 2 has a
# licence and Where to use it, 3 a licence alone, and 4 no licence, posted by nobody. They have 2, 0
# and 3 Votes. 5 has none.
SOLUTIONS_PROBLEM="/problemas/1-horarios-de-buses-en-tiempo-real"

# Narrows the page fetched last to the row of the sample Solution whose address is $1.
look_within_solution() {
    look_within "<li><div class=\"solution-line\"><a class=\"solution-name\" href=\"$1\">" '</li>' "row of the Solution at $1"
}

check "a Problem's page lists its Solutions between the line under the description and the links at its foot, most voted first, each with its count"
open_page "${SOLUTIONS_PROBLEM}"
page="${E2E_BODY}"
[[ "${page}" == *'class="vote-line"'*'<h2 id="soluciones">Soluciones</h2>'*'id="proponer"'*'class="post-actions"'* ]] ||
    fail "${E2E_PAGE} does not show the line of the pill, \"Soluciones\", the block and the links at its foot in that order"
names="$(grep -oE '<a class="solution-name"[^>]*>[^<]*' <<<"${page}" | sed -E 's/.*>//' | paste -sd '|' -)"
[[ "${names}" == "Rutas a pie|Buses en vivo|Paradas de Quito" ]] || fail "${E2E_PAGE} lists \"${names}\""
for row in "/soluciones/4-rutas-a-pie 3" "/soluciones/2-buses-en-vivo 2" "/soluciones/3-paradas-de-quito 0"; do
    E2E_BODY="${page}"
    look_within_solution "${row% *}"
    expect_page ">▲ ${row#* }</span><span class=\"visually-hidden\">$(votes_of "${row#* }")</span>" "count of ${row#* } in the row"
done
E2E_BODY="${page}"
pass

check "a Solution's row shows its name, licence, Repository, excerpt, where to use it and who posted it, with rel=\"nofollow ugc noopener\" on its outside links"
look_within_solution /soluciones/2-buses-en-vivo
expect_page '>Buses en vivo</a><span class="licence-badge">AGPL-3.0</span>' 'licence AGPL-3.0 beside the name'
expect_outside_link https://github.com/minka-ec/buses-en-vivo github.com/minka-ec/buses-en-vivo
expect_page '<p class="solution-excerpt">Muestra en un mapa por dónde va cada bus,' 'excerpt'
expect_outside_link https://buses.example.org/quito "Úsala en buses.example.org"
expect_page 'Publicada por <a href="/miembros/vecina">vecina</a> el <time' 'line "Publicada por vecina"'
pass

check "a Solution's row leaves out the licence or where to use it when it has none, and names nobody once its poster left the site"
E2E_BODY="${page}"
look_within_solution /soluciones/3-paradas-de-quito
expect_page '<span class="licence-badge">GPL-3.0</span>' 'licence GPL-3.0'
expect_outside_link https://gitlab.com/minka-ec/movilidad/paradas gitlab.com/minka-ec/movilidad/paradas
[[ "${E2E_BODY}" != *'Úsala en'* ]] || fail "Solution 3 says where to use it"
E2E_BODY="${page}"
look_within_solution /soluciones/4-rutas-a-pie
[[ "${E2E_BODY}" != *'licence-badge'* ]] || fail "Solution 4 shows a licence"
expect_outside_link https://codeberg.org/minka-ec/rutas-a-pie codeberg.org/minka-ec/rutas-a-pie
expect_outside_link https://rutas.example.org "Úsala en rutas.example.org"
expect_page 'Publicada por alguien que dejó el sitio el <time' 'line "Publicada por alguien que dejó el sitio"'
pass

check "a Problem with no Solution says so"
open_page /problemas/5
expect_page '<p>Todavía nadie propuso una Solución para este Problema.</p>' 'sentence that nobody proposed a Solution'
[[ "${E2E_BODY}" != *'class="solution-line"'* ]] || fail "${E2E_PAGE} lists a Solution"
pass

# The Open Graph tag $1 of the page fetched last holds $2.
expect_open_graph() {
    expect_page "<meta property=\"og:$1\" content=\"$2\"/>" "Open Graph $1 \"$2\""
}

# The Solution's page fetched last shows, under the name $1 in its sheet of facts, $2.
expect_fact() {
    [[ "${E2E_BODY}" == *"<dt>$1</dt><dd"*"$2"* ]] || fail "${E2E_PAGE} has no $1 in its sheet"
    local fact="${E2E_BODY#*"<dt>$1</dt><dd"}"
    [[ "${fact%%</dd>*}" == *"$2"* ]] || fail "${E2E_PAGE} does not show \"$2\" as $1"
}

# The Solution's page fetched last lists under Atiende the Problem at $1, with its count of Votes, $2.
expect_addressed() {
    local page="${E2E_BODY}"
    look_within "<li><a href=\"$1\">" '</li>' "Problem at $1 under Atiende"
    expect_page ">▲ $2</span><span class=\"visually-hidden\">$(votes_of "$2")</span>" "count of $2 beside the Problem at $1"
    E2E_BODY="${page}"
}

# The block on a Solution's page that says it addresses another Problem, as `look_within` takes it.
ADDRESSING=('<section id="otro-problema"' '</section>' 'block "¿Atiende otro Problema?"')

# The block narrowed to, or the page fetched last, shows no field to search a Problem and none to
# pick, which $1 describes the reader of.
expect_no_problem_search() {
    look_within "${ADDRESSING[@]}"
    [[ "${E2E_BODY}" != *'<form'* ]] || fail "${E2E_PAGE} shows $1 the search of another Problem"
}

check "logged out, a Solution's page opens from its Problem and shows its name, its facts, each Problem it addresses with its count of Votes, and its description"
open_page /problemas/18
addressed_page="${E2E_PAGE}"
[[ "${E2E_BODY}" =~ aria-label=\"Votar\ \(([0-9]+)\ votos?\)\" ]] || fail "${addressed_page}'s pill names no count"
addressed_votes="${BASH_REMATCH[1]}"
open_page "${SOLUTIONS_PROBLEM}"
[[ "${E2E_BODY}" =~ aria-label=\"Votar\ \(([0-9]+)\ votos?\)\" ]] || fail "${SOLUTIONS_PROBLEM}'s pill names no count"
first_votes="${BASH_REMATCH[1]}"
look_within_solution /soluciones/2-buses-en-vivo
[[ "${E2E_BODY}" =~ \<a\ class=\"solution-name\"\ href=\"([^\"]*)\" ]] || fail "the row of Solution 2 links nowhere"
open_page "${BASH_REMATCH[1]}"
[[ "${E2E_PAGE}" == /soluciones/2-buses-en-vivo ]] || fail "the row of Solution 2 led to ${E2E_PAGE}"
expect_page '<a href="/soluciones">← Soluciones</a>' 'link back to the list of Solutions'
expect_page '<h1>Buses en vivo</h1>' "<h1> with the Solution's name"
expect_outside_link https://github.com/minka-ec/buses-en-vivo github.com/minka-ec/buses-en-vivo
expect_fact Repositorio github.com/minka-ec/buses-en-vivo
expect_outside_link https://buses.example.org/quito buses.example.org/quito
expect_fact "Dónde usarla" buses.example.org/quito
expect_fact Licencia AGPL-3.0
expect_fact Publicada 'Publicada por <a href="/miembros/vecina">vecina</a> el <time'
[[ "${E2E_BODY}" != *'<span>Editado el'* ]] || fail "${E2E_PAGE} says it was edited"
expect_addressed "${SOLUTIONS_PROBLEM}" "${first_votes}"
expect_addressed "${addressed_page}" "${addressed_votes}"
expect_page 'desde su teléfono.</p><p>También avisa cuando el bus está a dos paradas' 'description in two paragraphs'
pass

check "a Solution's page is indexed, canonical to itself, with its own Open Graph tags and the site's picture"
[[ "${E2E_BODY}" != *'<meta name="robots"'* ]] || fail "${E2E_PAGE} carries a robots tag"
[[ "$(canonical)" == "${E2E_URL}/soluciones/2-buses-en-vivo" ]] || fail "${E2E_PAGE}'s canonical link is \"$(canonical)\""
expect_open_graph url "${E2E_URL}/soluciones/2-buses-en-vivo"
expect_open_graph type article
expect_open_graph title "Buses en vivo"
[[ "${E2E_BODY}" == *'<meta property="og:description" content="Muestra en un mapa por dónde va cada bus,'* ]] ||
    fail "${E2E_PAGE}'s Open Graph description is not its excerpt"
expect_open_graph image "${E2E_URL}/og-image.png"
pass

check "logged out, a Solution's page shows \"Reportar esta Solución\" alone at its foot"
look_within '<p class="post-actions">' '</p>' "line of links at the foot"
expect_page '<a href="/soluciones/2-buses-en-vivo/reportar">Reportar esta Solución</a>' '"Reportar esta Solución"'
[[ "${E2E_BODY}" != *'>Editar</a>'* && "${E2E_BODY}" != *'>Eliminar</a>'* ]] || fail "${E2E_PAGE} offers nobody to edit or remove the Solution"
pass

check "logged out, the block \"¿Atiende otro Problema?\" of a Solution's page shows a link to log in in place of the search"
open_page "/soluciones/2-buses-en-vivo?q=turnos"
expect_no_problem_search nobody
expect_page '>¿Atiende otro Problema?</h2>' 'heading of the block'
expect_page '<a href="/entrar?destino=otro-problema-2">Entra para enlazarla con otro Problema</a>' 'link to log in'
pass

check "an address of a Solution with an outdated slug, or none, answers 308 to the current one, and one no Solution has answers 404"
for page in /soluciones/2 /soluciones/2-un-nombre-anterior; do
    request GET "${page}"
    [[ "${E2E_STATUS}" == 308 && "$(location_path "${E2E_LOCATION}")" == /soluciones/2-buses-en-vivo ]] ||
        fail "${page} answered ${E2E_STATUS} to \"${E2E_LOCATION}\""
done
for page in /soluciones/999999999 /soluciones/02-buses-en-vivo /soluciones/buses-en-vivo; do
    request GET "${page}"
    [[ "${E2E_STATUS}" == 404 ]] || fail "${page} answered ${E2E_STATUS}, not 404"
done
pass

check "a Solution whose only Problem is Hidden says that its Problems are gone"
open_page /soluciones/1
expect_fact Atiende "Los Problemas que atendía ya no están en el sitio."
pass

check "an edited Solution says when, and one with nowhere to use it, no licence or no poster says so or leaves it out"
open_page /soluciones/3
expect_fact Publicada 'Editado el <time dateTime="2026-12-13T'
[[ "${E2E_BODY}" != *'<dt>Dónde usarla</dt>'* ]] || fail "${E2E_PAGE} has a row for where to use it"
open_page /soluciones/4
expect_fact Licencia "No detectada"
expect_fact Publicada 'Publicada por alguien que dejó el sitio el <time'
pass

check "the sitemap lists every sample Solution anyone can see, with its last change, and not the Hidden one"
open_page /soluciones/1
first_solution="${E2E_PAGE}"
request GET /sitemap.xml
[[ "${E2E_STATUS}" == 200 ]] || fail "/sitemap.xml answered ${E2E_STATUS}"
for page in "${first_solution}" /soluciones/2-buses-en-vivo /soluciones/3-paradas-de-quito /soluciones/4-rutas-a-pie /soluciones/5-fila-virtual; do
    expect_page "<loc>${E2E_URL}${page}</loc>" "${page}"
done
[[ "${E2E_BODY}" == *"${E2E_URL}/soluciones/3-paradas-de-quito</loc>"$'\n'"<lastmod>2026-12-13T15:30:00Z</lastmod>"* ]] ||
    fail "/sitemap.xml does not say when Solution 3 last changed"
[[ "${E2E_BODY}" != *'/soluciones/6'* ]] || fail "/sitemap.xml lists the Hidden Solution 6"
pass

# The threads of Comments the seed adds: on the Problem 1 and the Solution 2, both vecina's, one of
# each state; on the Problem 4, 23 Comments, 27 to 49, so a second page of 3; and none on the
# Problem 5 nor on the Solution 3.
COMMENTED_PROBLEM="/problemas/1-horarios-de-buses-en-tiempo-real"
COMMENTED_SOLUTION="/soluciones/2-buses-en-vivo"

# Narrows the page fetched last to the Comment numbered $1, without the Replies under it.
look_within_comment() {
    look_within "<li id=\"comentario-$1\">" '</div>' "Comment $1"
}

# The address $1 answers $2, a redirect, to exactly $3, its fragment included.
expect_redirect() {
    request GET "$1"
    [[ "${E2E_STATUS}" == "$2" && "$(location_path "${E2E_LOCATION}")" == "$3" ]] ||
        fail "$1 answered ${E2E_STATUS} to \"${E2E_LOCATION}\", not $2 to $3"
}

# The numbers of the Comments on the page fetched last, each followed by its Replies, on one line.
comments_shown() {
    grep -oE '<li id="comentario-[0-9]+"' <<<"${E2E_BODY}" | grep -oE '[0-9]+' | paste -sd ' ' -
}

check "the thread stands under the Solutions of a Problem, and under the block for another Problem of a Solution, above the links at the foot"
open_page "${COMMENTED_PROBLEM}"
[[ "${E2E_BODY}" == *'id="proponer"'*'<section class="comment-thread" id="comentarios"'*'class="post-actions"'* ]] ||
    fail "${E2E_PAGE} does not show the block, the thread and the links at its foot in that order"
open_page "${COMMENTED_SOLUTION}"
[[ "${E2E_BODY}" == *'id="otro-problema"'*'<section class="comment-thread" id="comentarios"'*'class="post-actions"'* ]] ||
    fail "${E2E_PAGE} does not show the block, the thread and the links at its foot in that order"
pass

FULL='Este comentario ya no admite más respuestas'

# The page fetched last says that a Comment is full in place of each "Responder": under it and under each
# of its 100 Replies.
expect_full_thread() {
    [[ "${E2E_BODY}" != *'>Responder<'* ]] || fail "${E2E_PAGE} offers \"Responder\" under a Comment with 100 Replies"
    [[ "$(grep -o "<p class=\"comment-closed\">${FULL}</p>" <<<"${E2E_BODY}" | wc -l)" == 101 ]] ||
        fail "${E2E_PAGE} does not show the sentence under the Comment and each of its 100 Replies"
}

# Every "Responder" on the page fetched last, of the Post whose login destinations start with $1,
# leads to log in and back to the Comment it is under, those being the numbers after it. A Reply under
# a Hidden Comment, where nobody writes, has none.
expect_log_in_to_reply() {
    local code="$1" number
    shift
    [[ "$(grep -o '>Responder<' <<<"${E2E_BODY}" | wc -l)" == "$#" ]] || fail "${E2E_PAGE} does not show $# \"Responder\""
    for number in "$@"; do
        expect_page "<a href=\"/entrar?destino=${code}-comentario-${number}\">Responder</a>" "\"Responder\" under ${number}, a link to log in"
    done
}

check "nobody logged in finds \"Entra para comentar\" in place of the form, on a thread with no Comments too, and \"Responder\" as a link to log in"
for shown in "/problemas/5 problema-5" "/soluciones/3 solucion-3" "${COMMENTED_PROBLEM} problema-1 1 2 3 4 5 6 11 14" \
    "${COMMENTED_SOLUTION} solucion-2 15 16 17 18 24"; do
    read -r page code numbers <<<"${shown}"
    open_page "${page}"
    expect_page '<section class="comment-thread" id="comentarios"' 'thread'
    [[ -n "${numbers}" ]] || expect_page '>0 comentarios</h2>' 'count of no Comments'
    expect_page "<div id=\"comentar\" class=\"new-comment\"><p class=\"comment-closed\"><a href=\"/entrar?destino=${code}-comentar\">Entra para comentar</a></p></div>" '"Entra para comentar"'
    [[ "${E2E_BODY}" != *'<textarea'* && "${E2E_BODY}" != *'<details id="responder-'* ]] || fail "${E2E_PAGE} shows nobody a form"
    # Split into one argument for each number.
    # shellcheck disable=SC2086
    expect_log_in_to_reply "${code}" ${numbers}
done
open_page /problemas/11
expect_full_thread
pass

# Narrows the page fetched last to what may be done with the Comment $1, whose pill comes first.
look_within_comment_actions() {
    look_within "<li id=\"comentario-$1\">" '</li>' "Comment $1"
    look_within '<div class="comment-actions">' '</div>' "row of actions under the Comment $1"
}

# The order in which the page fetched last shows its thread, by its address, as its forms send it.
order_read() {
    if [[ "${E2E_PAGE}" == *[?\&]orden=recientes* ]]; then echo recientes; else echo votos; fi
}

# On the page fetched last, the pill of the Comment $1 opens the row of actions under it, and says what
# pressing it does, $2, "Votar: merece leerse" or "Quitar mi voto", with the count $3. For a Member it is
# a form of the button and one hidden field; with $4, a login destination, it is a link to log in.
expect_comment_pill() {
    local number="$1" destination="${4:-}" name body="${E2E_BODY}" class="vote-pill" route=vote pill
    name="$2 ($(votes_of "$3"))"
    if [[ "$2" == "Quitar mi voto" ]]; then
        class+=" vote-pill-voted"
        route+="/withdraw"
    fi
    if [[ -n "${destination}" ]]; then
        pill="<a class=\"${class}\" aria-label=\"${name}\" title=\"${name}\" href=\"/entrar?destino=${destination}\">"
    else
        pill="<form class=\"vote-pill-form\" action=\"/api/v1/comments/${number}/${route}\" method=\"post\"><input type=\"hidden\" name=\"orden\" value=\"$(order_read)\"/><button type=\"submit\" class=\"${class}\" aria-label=\"${name}\" title=\"${name}\">"
    fi
    look_within_comment_actions "${number}"
    expect_page "<div class=\"comment-actions\">${pill}<span aria-hidden=\"true\">▲</span> <!-- -->$3</" "pill \"${name}\" first under the Comment ${number}"
    E2E_BODY="${body}"
}

# The page fetched last shows $1 pills of Comments, in either state.
expect_comment_pills() {
    local shown
    shown="$({ grep -oE '<div class="comment-actions"><(form|a) class="vote-pill' <<<"${E2E_BODY}" || true; } | wc -l)"
    [[ "${shown}" == "$1" ]] || fail "${E2E_PAGE} shows ${shown} pills of Comments, not $1"
}

check "logged out, the pill of each Comment and Reply is a link to log in and back to it, with its count, and no line in the place of one has a pill"
for shown in "${COMMENTED_PROBLEM} problema-1 1:1 2:3 3:0 4:0 5:2 6:2 8:0 11:0 14:3" \
    "${COMMENTED_SOLUTION} solucion-2 15:0 16:0 17:0 18:1 20:0 24:0"; do
    read -r page code pills <<<"${shown}"
    open_page "${page}"
    for pill in ${pills}; do
        expect_comment_pill "${pill%:*}" "Votar: merece leerse" "${pill#*:}" "${code}-comentario-${pill%:*}"
    done
    # The lines in the place of a removed and of a Hidden one have none, so there are no others.
    expect_comment_pills "$(wc -w <<<"${pills}")"
done
pass

check "nobody logged in is led from the list of a Member's own Comments, and from the page that removes one, to log in"
expect_redirect /perfil/comentarios 307 /entrar
expect_redirect /perfil/comentarios/3/eliminar 307 /entrar
pass

check "a Comment shows who wrote it, with their Avatar or their letter, its date as a link to it, its last edit and its links"
# The seed gives nobody an Avatar in this stack, which has no pictures: tendera has one for this read.
run_sql "UPDATE members SET avatar_key = repeat('e2', 16) WHERE username = 'tendera'" "giving tendera an Avatar"
open_page "${COMMENTED_PROBLEM}"
run_sql "UPDATE members SET avatar_key = NULL WHERE username = 'tendera'" "taking tendera's Avatar back"
page="${E2E_BODY}"
look_within_comment 1
expect_page '<a class="comment-member" href="/miembros/tendera"><img class="avatar-circle" loading="lazy" src="/api/v1/avatars/'"$(printf 'e2%.0s' {1..16})"'.jpg" alt=""' "tendera's Avatar, loaded lazily, in the link to her Public page"
expect_page '<span>tendera</span></a>' 'Username tendera'
expect_page "<a href=\"${COMMENTED_PROBLEM}#comentario-1\"><time dateTime=\"2026-12-14T" 'date as a link to the Comment'
[[ "${E2E_BODY}" != *'Publicó este problema'* && "${E2E_BODY}" != *'editado'* ]] || fail "Comment 1 is marked as the poster's or as edited"
E2E_BODY="${page}"
look_within '<ol class="replies">' '</ol>' 'Replies to Comment 1'
look_within_comment 3
expect_page '<a class="comment-member" href="/miembros/vecina"><span class="avatar-circle avatar-circle-letter" aria-hidden="true">V</span><span>vecina</span></a>' "vecina's letter and Username"
expect_page '>Publicó este problema</span>' 'label of whoever posted the Problem'
E2E_BODY="${page}"
look_within_comment 4
expect_page '<span>alguien que dejó el sitio</span>' 'line of a Comment posted by nobody'
[[ "${E2E_BODY}" != *'avatar-circle'* && "${E2E_BODY}" != *'/miembros/'* && "${E2E_BODY}" != *'Publicó'* ]] ||
    fail "Comment 4, posted by nobody, shows an Avatar, a Public page or a label"
E2E_BODY="${page}"
look_within_comment 5
expect_page 'editado el <time dateTime="2026-12-14T' 'date of the last edit'
E2E_BODY="${page}"
look_within_comment 6
expect_outside_link https://horarios.example.org/quito https://horarios.example.org/quito
expect_outside_link https://paradas.example.org/lista https://paradas.example.org/lista
expect_page '</a>, pero nadie los actualiza.</p><p>Los vecinos' 'two paragraphs, the comma outside the link'
open_page "${COMMENTED_SOLUTION}"
look_within_comment 16
expect_page '>Publicó esta solución</span>' 'label of whoever posted the Solution'
pass

check "a removed Comment with a Reply in view leaves a line in its place, and one whose Replies are Hidden leaves none"
for thread in "${COMMENTED_PROBLEM} 10 11 12" "${COMMENTED_SOLUTION} 23 24 25"; do
    read -r post removed reply unseen <<<"${thread}"
    open_page "${post}"
    [[ "${E2E_BODY}" != *"id=\"comentario-${unseen}\""* ]] || fail "${E2E_PAGE} shows a place for the removed Comment ${unseen}"
    look_within "<li id=\"comentario-${removed}\">" '<ol class="replies">' "removed Comment ${removed}"
    expect_page '<p class="comment-gone">Comentario eliminado</p>' 'line "Comentario eliminado"'
    [[ "${E2E_BODY}" != *'<a '* && "${E2E_BODY}" != *'<time'* && "${E2E_BODY}" != *'avatar-circle'* ]] ||
        fail "the line of the removed Comment ${removed} shows a link, a date or an Avatar"
    expect_redirect "${post}/comentarios/${reply}" 307 "${post}#comentario-${reply}"
    request GET "${post}/comentarios/${removed}"
    [[ "${E2E_STATUS}" == 404 ]] || fail "the address of the removed Comment ${removed} answered ${E2E_STATUS}, not 404"
done
pass

# The line that the Comment $1 is not available stands on the page fetched last, over its Replies,
# with nothing of who wrote it or when.
expect_unavailable() {
    look_within "<li id=\"comentario-$1\">" '<ol class="replies">' "Hidden Comment $1"
    expect_page '<p class="comment-gone">Este comentario no está disponible</p>' 'line "Este comentario no está disponible"'
    [[ "${E2E_BODY}" != *'<a '* && "${E2E_BODY}" != *'<time'* && "${E2E_BODY}" != *'avatar-circle'* ]] ||
        fail "the line of the Hidden Comment $1 shows a link, a date or an Avatar"
}

check "a Hidden Comment with a Reply in view leaves a line in its place, and one with none leaves nothing"
for thread in "${COMMENTED_PROBLEM} 7 8 9" "${COMMENTED_SOLUTION} 19 20 21"; do
    read -r post hidden reply unseen <<<"${thread}"
    open_page "${post}"
    [[ "${E2E_BODY}" != *"id=\"comentario-${unseen}\""* ]] || fail "${E2E_PAGE} shows a place for the Hidden Comment ${unseen}"
    [[ "${E2E_BODY}" != *'class="hidden-badge"'* ]] || fail "${E2E_PAGE} shows a mark \"Oculto\" logged out"
    expect_unavailable "${hidden}"
    expect_redirect "${post}/comentarios/${reply}" 307 "${post}#comentario-${reply}"
    request GET "${post}/comentarios/${hidden}"
    [[ "${E2E_STATUS}" == 404 ]] || fail "the address of the Hidden Comment ${hidden} answered ${E2E_STATUS}, not 404"
done
pass

check "a maintainer hides a Comment with the command, which leaves the line in its place, and shows it again"
open_page "${COMMENTED_PROBLEM}"
expect_page '>9 comentarios</h2>' 'count of 9 Comments'
"${E2E_COMPOSE[@]}" exec -T prod backend comment hide --number 1 --reason spam >/dev/null ||
    fail "'backend comment hide' failed in the prod container"
open_page "${COMMENTED_PROBLEM}"
expect_page '>8 comentarios</h2>' 'count of 8 Comments'
[[ "${E2E_BODY}" != *'La Marín'* ]] || fail "${E2E_PAGE} shows the text of the Hidden Comment 1"
expect_page '<li id="comentario-2">' 'Reply 2, still in view'
expect_unavailable 1
"${E2E_COMPOSE[@]}" exec -T prod backend comment unhide --number 1 >/dev/null ||
    fail "'backend comment unhide' failed in the prod container"
open_page "${COMMENTED_PROBLEM}"
expect_page '>9 comentarios</h2>' 'count of 9 Comments again'
look_within_comment 1
expect_page 'La Marín' 'text of the Comment 1'
pass

check "the second page of a long thread is reached by its link, a page past the last leads to the last, and each names the Post's address as canonical"
open_page /problemas/4
long_thread="${E2E_PAGE}"
[[ "$(comments_shown)" == "$(seq -s ' ' 27 46)" ]] || fail "${E2E_PAGE} shows the Comments $(comments_shown)"
[[ "$(canonical)" == "${site_origin}${long_thread}" ]] || fail "${E2E_PAGE}'s canonical link is \"$(canonical)\""
expect_page 'Página 1 de 2' 'line "Página 1 de 2"'
expect_page "<a class=\"page-links-next\" href=\"${long_thread}?pagina=2#comentarios\">" 'link to the second page'
open_page "${long_thread}?pagina=2"
[[ "$(comments_shown)" == "47 48 49" ]] || fail "${E2E_PAGE} shows the Comments $(comments_shown)"
[[ "$(canonical)" == "${site_origin}${long_thread}" ]] || fail "${E2E_PAGE}'s canonical link is \"$(canonical)\""
expect_page "<a class=\"page-links-previous\" href=\"${long_thread}#comentarios\">" 'link to the first page'
expect_page "<a href=\"${long_thread}?pagina=2#comentario-48\"><time" 'date of Comment 48 as a link to it on its page'
expect_redirect "${long_thread}?pagina=9" 307 "${long_thread}?pagina=2"
expect_redirect "${COMMENTED_SOLUTION}?pagina=2" 307 "${COMMENTED_SOLUTION}"
request GET "${long_thread}?pagina=0"
[[ "${E2E_STATUS}" == 404 ]] || fail "${long_thread}?pagina=0 answered ${E2E_STATUS}, not 404"
pass

# The head of the thread on the page fetched last, of the Post at $1, links to its two orders, the $2 one,
# `votos` or `recientes`, being marked, and the thread shows the Comments $3 in that order.
expect_thread_order() {
    local votes=' aria-current="page"' newest=""
    [[ "$2" == votos ]] || { votes="" newest=' aria-current="page"'; }
    expect_page "</h2><nav class=\"list-order\" aria-label=\"Orden de los comentarios\"><a${votes} href=\"$1#comentarios\">Más votados</a><a${newest} href=\"$1?orden=recientes#comentarios\">Más recientes</a></nav>" "links to both orders under the title of the thread, \"$2\" marked"
    [[ "$(comments_shown)" == "$3" ]] || fail "${E2E_PAGE} shows the Comments $(comments_shown), not $3"
    [[ "$(canonical)" == "${site_origin}$1" ]] || fail "${E2E_PAGE}'s canonical link is \"$(canonical)\""
}

check "a thread reads most voted first, and newest first at orden=recientes, each marked at its head, and one with no Comments has no links to them"
for thread in "${COMMENTED_PROBLEM}|14 5 6 1 2 3 4 7 8 10 11|14 10 11 7 8 6 5 4 1 2 3" \
    "${COMMENTED_SOLUTION}|18 15 16 17 19 20 23 24|23 24 19 20 18 17 15 16"; do
    IFS='|' read -r page by_votes newest_first <<<"${thread}"
    open_page "${page}"
    expect_thread_order "${page}" votos "${by_votes}"
    open_page "${page}?orden=recientes"
    expect_thread_order "${page}" recientes "${newest_first}"
    for other in otra votos ""; do
        open_page "${page}?orden=${other}"
        expect_thread_order "${page}" votos "${by_votes}"
    done
done
for page in /problemas/5 /soluciones/3; do
    open_page "${page}"
    expect_page '>0 comentarios</h2>' 'count of no Comments'
    [[ "${E2E_BODY}" != *'class="list-order"'* ]] || fail "${E2E_PAGE} links to the orders of a thread with no Comments"
done
pass

check "the page links and the dates of a thread read newest first keep that order, a page past the last leads to the last in it, and the links to a page about a Comment carry none"
open_page "${long_thread}?orden=recientes"
expect_thread_order "${long_thread}" recientes "$(seq -s ' ' 49 -1 30)"
expect_page "<a class=\"page-links-next\" href=\"${long_thread}?orden=recientes&amp;pagina=2#comentarios\">" 'link to the second page'
expect_page "<a href=\"${long_thread}?orden=recientes#comentario-48\"><time" 'date of Comment 48 as a link to it on its page'
open_page "${long_thread}?orden=recientes&pagina=2"
expect_thread_order "${long_thread}" recientes "29 28 27"
expect_page "<a class=\"page-links-previous\" href=\"${long_thread}?orden=recientes#comentarios\">" 'link to the first page'
expect_page "<a href=\"${long_thread}?orden=recientes&amp;pagina=2#comentario-28\"><time" 'date of Comment 28 as a link to it on its page'
expect_page "<a href=\"${long_thread}/comentarios/28/reportar\">Reportar</a>" '"Reportar" with no order'
expect_redirect "${long_thread}?orden=recientes&pagina=9" 307 "${long_thread}?orden=recientes&pagina=2"
expect_redirect "${COMMENTED_SOLUTION}?orden=recientes&pagina=2" 307 "${COMMENTED_SOLUTION}?orden=recientes"
pass

check "a Comment's address leads for now to its page of the thread, for good to the right Post when it names another, and answers 404 for no Comment"
expect_redirect /problemas/4/comentarios/48 307 "${long_thread}?pagina=2#comentario-48"
expect_redirect "${long_thread}/comentarios/27" 307 "${long_thread}#comentario-27"
expect_redirect /problemas/1/comentarios/3 307 "${COMMENTED_PROBLEM}#comentario-3"
expect_redirect /soluciones/2/comentarios/16 307 "${COMMENTED_SOLUTION}#comentario-16"
expect_redirect /problemas/1/comentarios/48 308 "${long_thread}/comentarios/48"
# The Solution 4 and the Problem 4 are not the same Post.
expect_redirect /soluciones/4/comentarios/48 308 "${long_thread}/comentarios/48"
expect_redirect /problemas/2/comentarios/16 308 "${COMMENTED_SOLUTION}/comentarios/16"
for page in /problemas/4/comentarios/999999999 /soluciones/2/comentarios/999999999 /problemas/4/comentarios/048 \
    /problemas/4/comentarios/48-a /problemas/no-hay/comentarios/48 /problemas/1/comentarios/10; do
    request GET "${page}"
    [[ "${E2E_STATUS}" == 404 ]] || fail "${page} answered ${E2E_STATUS}, not 404"
done
open_page /soluciones/4/comentarios/48
[[ "${E2E_PAGE}" == "${long_thread}?pagina=2#comentario-48" ]] || fail "Comment 48's address landed on ${E2E_PAGE}"
expect_page '<li id="comentario-48">' 'Comment 48'
pass

# Narrows a list of Solutions fetched last to the card of the one numbered $1.
look_within_solution_numbered() {
    look_within "id=\"solucion-$1\"" '</article>' "card of Solution $1"
}

check "logged out, the pill of each Solution's card and the one on its page lead to the login that comes back to it"
for page in /soluciones "/soluciones?categoria=movilidad&orden=votos" "/buscar?q=buses&tipo=soluciones" /miembros/vecina/soluciones; do
    open_page "${page}"
    count_pills
    numbers="$(solution_cards)"
    [[ "${E2E_PILLS}" -gt 0 && "${E2E_PILLS}" == "$(wc -l <<<"${numbers}")" ]] || fail "${page} shows ${E2E_PILLS} pills"
    for solution in ${numbers}; do
        expect_page "<a class=\"vote-pill\" aria-label=\"Votar: merece usarse (" 'pill saying what a Vote on a Solution means'
        expect_page "href=\"/entrar?destino=solucion-${solution}\"" "pill of Solution ${solution}"
    done
done
open_page /soluciones/12-hora-de-dormir
every_pill_links_to "/entrar?destino=solucion-12"
[[ "${E2E_PILLS}" == 1 ]] || fail "${E2E_PAGE} shows ${E2E_PILLS} pills, not 1"
expect_page '</span> <!-- -->2<span class="vote-pill-words">Votar: merece usarse</span>' 'count of 2 Votes beside what one means'
pass

check "ciclista logs in through the pill of a Solution's card and lands on that Solution, having cast nothing"
open_page /soluciones
look_within_solution_numbered 5
[[ "${E2E_BODY}" =~ href=\"(/entrar[^\"]*)\" ]] || fail "the pill of Solution 5 links nowhere to log in"
log_in ciclista@example.test "${BASH_REMATCH[1]}"
[[ "${E2E_PAGE}" == /soluciones/5-fila-virtual ]] || fail "logging in from the pill landed on ${E2E_PAGE}"
expect_page 'aria-label="Votar: merece usarse (0 votos)"' 'outlined pill, with no Vote'
E2E_COOKIES=()
pass

# Two Members of their own, each logging in twice: the codes sent to them are forgotten in between, since
# an address is sent one a minute, and at the end, since a client is sent 20 an hour.
commenter_email="e2e-${run}-comenta@example.test"
replier_email="e2e-${run}-responde@example.test"
forget_commenters_codes() {
    run_sql "DELETE FROM sent_login_codes WHERE address IN ('${commenter_email}', '${replier_email}')" "forgetting the Login codes of the Members who comment"
}

# Opens $1 and sets E2E_LOGIN to where its "Entra para comentar" leads.
open_log_in_to_comment() {
    open_page "$1"
    [[ "${E2E_BODY}" =~ \<a\ href=\"(/entrar[^\"]*)\"\>Entra\ para\ comentar\</a\> ]] || fail "$1 shows no link \"Entra para comentar\""
    E2E_LOGIN="${BASH_REMATCH[1]}"
}

# Opens $1 and sets E2E_LOGIN to where "Responder" under the Comment $2 leads.
open_log_in_to_reply() {
    open_page "$1"
    look_within "<li id=\"comentario-$2\">" '>Responder</a>' "Comment $2 with its \"Responder\""
    [[ "${E2E_BODY}" =~ \<a\ href=\"(/entrar[^\"]*)\"\>Responder\</a\> ]] || fail "$1 shows no link \"Responder\" under $2"
    E2E_LOGIN="${BASH_REMATCH[1]}"
}

# Logging in landed on $1, the form at the end of a thread, open and empty.
expect_landed_on_form() {
    [[ "${E2E_PAGE}" == "$1#comentar" ]] || fail "logging in from \"Entra para comentar\" landed on ${E2E_PAGE}"
    look_within '<div id="comentar"' '</form>' 'form for a new Comment'
    read_form text
    expect_field text ""
}

# Logging in landed on $1, at the Comment $2, with its form folded under it.
expect_landed_on_comment() {
    [[ "${E2E_PAGE}" == "$1#comentario-$2" ]] || fail "logging in from \"Responder\" landed on ${E2E_PAGE}"
    look_within "<li id=\"comentario-$2\">" '</details>' "Comment $2 with its form"
    expect_page "<details id=\"responder-$2\" class=\"reply\"><summary>Responder</summary>" 'folded form'
}

check "a person becomes a Member from \"Entra para comentar\" and lands on the form of that thread, and logs in from a Solution's"
open_log_in_to_comment "${long_thread}?pagina=2"
log_in_new_member "${commenter_email}" "e2g_${run}" "${E2E_LOGIN}"
expect_landed_on_form "${long_thread}"
E2E_COOKIES=()
forget_commenters_codes
open_log_in_to_comment "${COMMENTED_SOLUTION}"
log_in "${commenter_email}" "${E2E_LOGIN}"
expect_landed_on_form "${COMMENTED_SOLUTION}"
E2E_COOKIES=()
pass

check "a person becomes a Member from \"Responder\" and lands on that Comment, on its page of the thread, and logs in from a Reply under a Solution"
open_log_in_to_reply "${long_thread}?pagina=2" 48
log_in_new_member "${replier_email}" "e2h_${run}" "${E2E_LOGIN}"
expect_landed_on_comment "${long_thread}?pagina=2" 48
E2E_COOKIES=()
forget_commenters_codes
open_log_in_to_reply "${COMMENTED_SOLUTION}" 24
log_in "${replier_email}" "${E2E_LOGIN}"
expect_landed_on_comment "${COMMENTED_SOLUTION}" 24
E2E_COOKIES=()
forget_commenters_codes
pass

check "a Member logs in from the pill of a Reply and lands at it, having cast nothing"
open_page "${COMMENTED_PROBLEM}"
look_within_comment_actions 2
[[ "${E2E_BODY}" =~ \<a\ class=\"vote-pill\"[^\>]*\ href=\"(/entrar[^\"]*)\" ]] || fail "the pill of the Reply 2 links nowhere to log in"
log_in "${replier_email}" "${BASH_REMATCH[1]}"
[[ "${E2E_PAGE}" == "${COMMENTED_PROBLEM}#comentario-2" ]] || fail "logging in from the pill landed on ${E2E_PAGE}"
expect_comment_pill 2 "Votar: merece leerse" 3
E2E_COOKIES=()
forget_commenters_codes
pass

check "a Member with no Comments reads nothing of them when leaving, and one with some reads how many, that they stay and an unticked box, and leaves with it ticked, which removes every one"
log_in "${replier_email}"
forget_commenters_codes
open_page /perfil/dejar
[[ "${E2E_BODY%%</main>*}" != *comentario* ]] || fail "/perfil/dejar speaks of Comments to a Member with none"
look_within '<form class="form" action="/api/v1/me/leave" method="post">' '</form>' 'form "Sí, dejar el sitio"'
read_form
[[ -z "$(boxes remove_comments)" ]] || fail "/perfil/dejar offers the box to a Member with no Comments"
# One Comment of theirs with one Reply, their own too, so that nothing of them is left in the thread.
leaving_comment="$(run_sql "INSERT INTO comments (id, problem_id, text, posted_by, written_at)
    SELECT gen_random_uuid(), problems.id, 'Me voy', members.id, now() FROM problems, members
    WHERE problems.number = 1 AND username = 'e2h_${run}' RETURNING number" "writing a Comment of the Member who leaves")"
leaving_reply="$(run_sql "INSERT INTO comments (id, problem_id, replies_to, text, posted_by, written_at)
    SELECT gen_random_uuid(), problem_id, id, 'Ya casi', posted_by, now() FROM comments
    WHERE number = ${leaving_comment} RETURNING number" "writing a Reply of the Member who leaves")"
open_page /perfil/dejar
expect_page '<li>Tus comentarios seguirán en el sitio, sin tu nombre, y después solo el equipo del sitio podrá eliminarlos.' 'warning about the Comments'
expect_page 'Escribiste <a href="/perfil/comentarios">2 comentarios</a>.</li>' 'count of 2 Comments, a link to the list'
expect_page '<span>Eliminar también mis comentarios</span>' 'label of the box'
look_within '<form class="form" action="/api/v1/me/leave" method="post">' '</form>' 'form "Sí, dejar el sitio"'
read_form remove_comments
[[ -z "$(boxes remove_comments ticked)" ]] || fail "the box about the Comments is ticked before anybody ticks it"
tick remove_comments
press
expect_location '^/\?aviso=despedida$'
follow
expect_logged_out_header ""
what_is_left="$(run_sql "SELECT (SELECT count(*) FROM comments WHERE number IN (${leaving_comment}, ${leaving_reply}))
    || ' ' || (SELECT count(*) FROM removed_comments WHERE number IN (${leaving_comment}, ${leaving_reply}) AND posted_by IS NULL)" "looking for what is left of the Comments")"
[[ "${what_is_left}" == "0 2" ]] || fail "of the 2 Comments, the rows and the records left are ${what_is_left}"
E2E_COOKIES=()
pass

HIDDEN_SOLUTION=/soluciones/6-baches-a-la-vista

# vecina posted the sample Solutions 1, 2 and the Hidden 6, and five Problems, one of them Hidden;
# ciclista posted nothing.
VECINA=/miembros/vecina

check "a sample Member's Public page counts their Solutions, and the count leads to the list of them, noindex, without the Hidden one"
open_page "${VECINA}"
expect_public_page_counts "${VECINA}" 4 2 problems
open_page "${VECINA}/soluciones"
[[ "${E2E_PAGE}" == "${VECINA}/soluciones" ]] || fail "${VECINA}/soluciones redirected to ${E2E_PAGE}"
expect_public_page_counts "${VECINA}" 4 2 solutions
expect_page '<h1>vecina</h1>' '<h1> with the Username'
expect_page '<meta name="robots" content="noindex, follow"/>' 'noindex, follow'
[[ "${E2E_BODY}" != *"${HIDDEN_SOLUTION}"* && "${E2E_BODY}" != *'hidden-badge'* ]] || fail "${E2E_PAGE} shows nobody a Hidden Solution"
names="$(grep -oE '<div class="solution-head"><h2><a href="[^"]*">[^<]*' <<<"${E2E_BODY}" | sed -E 's/.*>//' | paste -sd '|' -)"
[[ "${names}" == "Buses en vivo|Cuaderno de la feria" ]] || fail "${E2E_PAGE} lists \"${names}\", not the newest first"
pass

# The line of the sample Solution 2's Category and Tags, the same on its card and its page.
FILING_OF_2='<p class="solution-filing"><span class="category-links"><span class="visually-hidden">Categorías: </span><a href="/soluciones?categoria=movilidad">Movilidad y transporte</a></span><span class="tag-links"><span class="visually-hidden">Etiquetas: </span><a href="/soluciones?etiqueta=accesibilidad">accesibilidad</a> · <a href="/soluciones?etiqueta=buses">buses</a> · <a href="/soluciones?etiqueta=datos+abiertos">datos abiertos</a> · '

check "a Solution's card shows its name, licence, Repository, excerpt, where to use it and who posted it, with rel=\"nofollow ugc noopener\" on its outside links"
look_within_solution_card /soluciones/2-buses-en-vivo "Buses en vivo"
expect_page '>Buses en vivo</a><span class="licence-badge">AGPL-3.0</span></h2>' 'licence AGPL-3.0 beside the name'
expect_outside_link https://github.com/minka-ec/buses-en-vivo github.com/minka-ec/buses-en-vivo
expect_page '<p>Muestra en un mapa por dónde va cada bus,' 'excerpt'
expect_outside_link https://buses.example.org/quito "Úsala en buses.example.org"
expect_page 'Publicada por <a href="/miembros/vecina">vecina</a> el <time' 'line "Publicada por vecina"'
expect_page "${FILING_OF_2}" "line of its Categories and Tags, linking to the lists they narrow"
open_page /miembros/tendera/soluciones
look_within_solution_card /soluciones/5-fila-virtual "Fila virtual"
[[ "${E2E_BODY}" != *'licence-badge'* && "${E2E_BODY}" != *'Úsala en'* ]] || fail "the card of Solution 5 shows a licence or where to use it"
pass

check "a Solution's page shows its Categories and Tags as its card does, and the sample one under no Category shows none on either"
open_page /soluciones/2-buses-en-vivo
expect_page "${FILING_OF_2}" "line of its Categories and Tags, linking to the lists they narrow"
open_page /soluciones/12-hora-de-dormir
[[ "${E2E_BODY}" != *'class="solution-filing"'* ]] || fail "${E2E_PAGE} shows a line of Categories and Tags"
open_page "/buscar?q=decibeles"
look_within_solution_card /soluciones/12-hora-de-dormir "Hora de dormir"
[[ "${E2E_BODY}" != *'class="solution-filing"'* ]] || fail "the card of Solution 12 shows a line of Categories and Tags"
pass

# The seed's Solution 2 addresses the Problems 1 and then 18; 3 addresses 1 alone, and 1 only the
# Hidden Problem 3. The Problem 1 has three Solutions, 5 none, and 4 only the Hidden Solution 6.

# Narrows a list of Problems fetched last to the card of the one numbered $1.
look_within_problem_card() {
    look_within "id=\"problema-$1\"" '</article>' "card of Problem $1"
}

# The card of the Solution 2, on the list at $1, says that it addresses $2: the Problem's title as
# a link to its address, and how many more when there are.
expect_buses_address() {
    open_page "$1"
    look_within_solution_card /soluciones/2-buses-en-vivo "Buses en vivo"
    expect_page "<p class=\"solution-addresses\">Atiende $2</p>" "line \"Atiende $2\" on the card of Solution 2"
}

# The card of the Problem 1, on the list at $1, says it has $2, a link to them on its page.
expect_solutions_counted() {
    open_page "$1"
    look_within_problem_card 1
    expect_page "</time> · <a href=\"${SOLUTIONS_PROBLEM}#soluciones\">$2</a>" "\"$2\" on the card of Problem 1"
}

FIRST_ADDRESSED="<a href=\"${SOLUTIONS_PROBLEM}\">Horarios de buses en tiempo real</a>"
THEN_ADDRESSED="<a href=\"${addressed_page}\">Transporte escolar inseguro</a>"

check "a Solution's card names the Problem it addresses first and how many more, the same on the list, in the results of a search and on a Public page"
for page in /soluciones "/buscar?q=buses&tipo=soluciones" "${VECINA}/soluciones"; do
    expect_buses_address "${page}" "${FIRST_ADDRESSED} y 1 más"
done
open_page /soluciones
look_within_solution_card /soluciones/3-paradas-de-quito "Paradas de Quito"
expect_page "<p class=\"solution-addresses\">Atiende ${FIRST_ADDRESSED}</p>" "the title alone on the card of Solution 3, which addresses one Problem"
pass

check "a Solution whose only Problem is Hidden is listed with no line of Problems"
open_page "/soluciones?pagina=2"
look_within 'id="solucion-1"' '</article>' "card of Solution 1"
[[ "${E2E_BODY}" != *'solution-addresses'* && "${E2E_BODY}" != *'/problemas/'* ]] || fail "the card of Solution 1 names a Problem"
pass

check "a Problem's card counts its Solutions, 0 and a Hidden one left out included, the same on the list, in the results of a search and on a Public page"
for page in "/problemas?categoria=movilidad" "/buscar?q=horarios" "${VECINA}"; do
    expect_solutions_counted "${page}" "3 Soluciones"
done
open_page "/buscar?q=cuidado"
look_within_problem_card 5
expect_page '#soluciones">0 Soluciones</a>' '"0 Soluciones" on the card of Problem 5'
open_page "/buscar?q=luminarias"
look_within_problem_card 4
expect_page '#soluciones">0 Soluciones</a>' '"0 Soluciones" on the card of Problem 4, whose only Solution is Hidden'
pass

# The card of the Problem 1, on the list at $1, says it has $2, a link to its thread.
expect_comments_on_problem_1() {
    open_page "$1"
    look_within_problem_card 1
    expect_page "Soluciones</a> · <a href=\"${COMMENTED_PROBLEM}#comentarios\">$2</a>" "\"$2\" on the card of Problem 1"
}

check "a card of either kind counts the Comments its thread shows, 0 included, the same on the lists, the home page, in the results of a search and on a Public page"
open_page "${COMMENTED_PROBLEM}"
expect_page '>9 comentarios</h2>' 'count of 9 Comments in the thread of Problem 1'
for page in "/problemas?categoria=movilidad" "/buscar?q=horarios" "${VECINA}" /; do
    expect_comments_on_problem_1 "${page}" "9 comentarios"
done
open_page "${COMMENTED_SOLUTION}"
expect_page '>6 comentarios</h2>' 'count of 6 Comments in the thread of Solution 2'
for page in /soluciones "/buscar?q=buses&tipo=soluciones" "${VECINA}/soluciones" /; do
    open_page "${page}"
    look_within 'id="solucion-2"' '</article>' "card of Solution 2"
    expect_page "</time> · <a href=\"${COMMENTED_SOLUTION}#comentarios\">6 comentarios</a>" '"6 comentarios" on the card of Solution 2'
done
open_page /soluciones
look_within_solution_card /soluciones/3-paradas-de-quito "Paradas de Quito"
expect_page '#comentarios">0 comentarios</a>' '"0 comentarios" on the card of Solution 3'
open_page "/buscar?q=cuidado"
look_within_problem_card 5
expect_page '#comentarios">0 comentarios</a>' '"0 comentarios" on the card of Problem 5'
"${E2E_COMPOSE[@]}" exec -T prod backend comment hide --number 1 --reason spam >/dev/null ||
    fail "'backend comment hide' failed in the prod container"
expect_comments_on_problem_1 "/problemas?categoria=movilidad" "8 comentarios"
"${E2E_COMPOSE[@]}" exec -T prod backend comment unhide --number 1 >/dev/null ||
    fail "'backend comment unhide' failed in the prod container"
pass

check "a card says \"y 2 más\" of a third Problem, names the next Problem once the first is Hidden, and a Problem's drops a Solution once it is Hidden"
"${E2E_COMPOSE[@]}" exec -T prod-db psql -U postgres -d problem_repo -v ON_ERROR_STOP=1 -qtA \
    -c "INSERT INTO solution_addresses_problem (solution_id, problem_id, said_at)
        SELECT solutions.id, problems.id, now() FROM solutions, problems
        WHERE solutions.number = 2 AND problems.number = 5" ||
    fail "storing that Solution 2 addresses Problem 5 failed in the prod-db container"
expect_buses_address /soluciones "${FIRST_ADDRESSED} y 2 más"
"${E2E_COMPOSE[@]}" exec -T prod backend problem hide --number 1 --reason spam >/dev/null ||
    fail "'backend problem hide' failed in the prod container"
expect_buses_address /soluciones "${THEN_ADDRESSED} y 1 más"
"${E2E_COMPOSE[@]}" exec -T prod backend problem unhide --number 1 >/dev/null ||
    fail "'backend problem unhide' failed in the prod container"
"${E2E_COMPOSE[@]}" exec -T prod backend solution hide --number 3 --reason spam >/dev/null ||
    fail "'backend solution hide' failed in the prod container"
expect_solutions_counted "/problemas?categoria=movilidad" "2 Soluciones"
restore_the_pairing
expect_solutions_counted "/problemas?categoria=movilidad" "3 Soluciones"
pass

check "another spelling of the Username answers 308 to the list of Solutions, and no Member's and a pagina past the last answer 404"
request GET /miembros/VECINA/soluciones
[[ "${E2E_STATUS}" == 308 && "$(location_path "${E2E_LOCATION}")" == "${VECINA}/soluciones" ]] ||
    fail "/miembros/VECINA/soluciones answered ${E2E_STATUS} to ${E2E_LOCATION}, not 308 to ${VECINA}/soluciones"
for page in "/miembros/nadie-${run}/soluciones" "${VECINA}/soluciones?pagina=2" "${VECINA}/soluciones?pagina=0"; do
    request GET "${page}"
    [[ "${E2E_STATUS}" == 404 ]] || fail "${page} answered ${E2E_STATUS}, not 404"
done
pass

check "both lists of a Member who posted nothing say so in one sentence"
open_page /miembros/ciclista
expect_public_page_counts /miembros/ciclista 0 0 problems
expect_empty_list "Todavía no ha publicado nada."
open_page /miembros/ciclista/soluciones
expect_public_page_counts /miembros/ciclista 0 0 solutions
expect_empty_list "Todavía no ha publicado nada."
pass

check "vecina logs in through the block \"¿Atiende otro Problema?\" and lands back on it, with the search"
open_page /soluciones/2
look_within "${ADDRESSING[@]}"
[[ "${E2E_BODY}" =~ \<a\ href=\"(/entrar[^\"]*)\" ]] || fail "the block links nowhere to log in"
log_in vecina@example.test "${BASH_REMATCH[1]}"
[[ "${E2E_PAGE}" == "/soluciones/2-buses-en-vivo#otro-problema" ]] || fail "logging in from the block landed on ${E2E_PAGE}"
look_within "${ADDRESSING[@]}"
read_form q
expect_field q ""
keep_session vecina
E2E_COOKIES=()
pass

check "a Hidden Solution answers 404 logged out, and its poster reads the notice with \"Eliminar\", no \"Editar\" and no block for another Problem"
request GET "${HIDDEN_SOLUTION}"
[[ "${E2E_STATUS}" == 404 ]] || fail "${HIDDEN_SOLUTION}, Hidden, answered ${E2E_STATUS} logged out, not 404"
browse_as vecina
open_page "${HIDDEN_SOLUTION}"
[[ "${E2E_BODY%%<p class=\"back-link\">*}" =~ Esta\ Solución\ fue\ ocultada\ por\ el\ equipo\ del\ sitio\.\ Escríbenos\ a\ \<a\ href=\"mailto:[^\"]+\"\>[^\<]+\</a\>\ si\ crees\ que\ es\ un\ error\. ]] ||
    fail "${E2E_PAGE} does not say at its top that the Solution is Hidden"
expect_page '<meta name="robots" content="noindex, nofollow"/>' 'noindex'
[[ "${E2E_BODY}" != *"${ADDRESSING[0]}"* ]] || fail "${E2E_PAGE}, Hidden, shows the block for another Problem"
[[ "${E2E_BODY}" != *'class="vote-pill'* ]] || fail "${E2E_PAGE}, Hidden, shows a pill"
look_within '<p class="post-actions">' '</p>' "line of links at the foot"
expect_page "<a href=\"${HIDDEN_SOLUTION}/eliminar\">Eliminar</a>" '"Eliminar"'
[[ "${E2E_BODY}" != *'>Editar</a>'* && "${E2E_BODY}" != *'Reportar'* ]] || fail "${HIDDEN_SOLUTION}, Hidden, offers an edit or a Report"
pass

check "the Member whose Comments are Hidden reads them in place, marked \"Oculto\", with where to write, and somebody else's as anyone does"
open_page "${COMMENTED_PROBLEM}"
page="${E2E_BODY}"
for own in 7 9 13; do
    E2E_BODY="${page}"
    look_within_comment "${own}"
    expect_page '<span class="hidden-badge">Oculto</span>' 'mark "Oculto"'
    [[ "${E2E_BODY}" =~ Este\ comentario\ fue\ ocultado\ por\ el\ equipo\ del\ sitio\.\ Solo\ tú\ puedes\ verlo\.\ Escríbenos\ a\ \<a\ href=\"mailto:[^\"]+\"\>[^\<]+\</a\>\ si\ crees\ que\ es\ un\ error\. ]] ||
        fail "Comment ${own} on ${E2E_PAGE} does not say that it is Hidden"
    E2E_BODY="${page}"
    look_within_comment_actions "${own}"
    [[ "${E2E_BODY}" != *'vote-pill'* ]] || fail "the Hidden Comment ${own} shows its own Member a pill"
done
# vecina voted for the 14 and for the Reply 2, and the 1 is one she did not.
E2E_BODY="${page}"
expect_comment_pills 9
expect_comment_pill 14 "Quitar mi voto" 3
expect_comment_pill 2 "Quitar mi voto" 3
expect_comment_pill 1 "Votar: merece leerse" 1
# The Reply 13 is hers, so the place of the removed Comment above it shows to her.
E2E_BODY="${page}"
look_within '<li id="comentario-12">' '<ol class="replies">' 'removed Comment 12'
expect_page 'Comentario eliminado' 'line "Comentario eliminado"'
expect_redirect "${COMMENTED_PROBLEM}/comentarios/9" 307 "${COMMENTED_PROBLEM}#comentario-9"
open_page "${COMMENTED_SOLUTION}"
expect_unavailable 19
pass

check "every Comment and Reply that anyone may see offers \"Reportar\", and a line in the place of one, or a Hidden one, does not"
for shown in "${COMMENTED_PROBLEM} 1 2 3 4 5 6 8 11" "${COMMENTED_SOLUTION} 16 20 24"; do
    read -r post numbers <<<"${shown}"
    open_page "${post}"
    for number in ${numbers}; do
        expect_page "<a href=\"${post}/comentarios/${number}/reportar\">Reportar</a>" "\"Reportar\" of the Comment ${number}"
    done
    # The Hidden 7, 9 and 13 are vecina's, who reads them; 10, 12, 19 and 23 are lines to her.
    for number in 7 9 10 12 13 19 23; do
        [[ "${E2E_BODY}" != *"/comentarios/${number}/reportar\""* ]] || fail "${E2E_PAGE} offers to report ${number}"
    done
done
pass

check "the page that reports a Comment shows it over the form to a Member, and is the 404 page for one that takes no Report"
open_page "${COMMENTED_SOLUTION}/comentarios/16/reportar"
expect_page '<h1>Reportar un comentario en «Buses en vivo»</h1>' 'heading'
expect_page '<legend>¿Por qué lo reportas?</legend>' 'question'
read_form reason
[[ "${E2E_FORM_ACTION}" == /api/v1/comments/16/reports ]] || fail "the form posts to ${E2E_FORM_ACTION}"
look_within '<div class="reported-comment">' '<form' 'the Comment reported'
expect_page '<span>vecina</span></a>' 'who wrote it'
expect_page '<div class="comment-text"><p>' 'text of the Comment'
# Her own Hidden Comment, the places of a removed one and of somebody else's Hidden one, and none.
for page in "${COMMENTED_PROBLEM}/comentarios/7" "${COMMENTED_PROBLEM}/comentarios/10" "${COMMENTED_SOLUTION}/comentarios/19" \
    "${COMMENTED_PROBLEM}/comentarios/999999999" "${COMMENTED_PROBLEM}/comentarios/01"; do
    request GET "${page}/reportar"
    [[ "${E2E_STATUS}" == 404 ]] || fail "${page}/reportar answered ${E2E_STATUS}, not 404"
done
# A Reply in view takes one, though the Comment over it is Hidden or removed.
for number in 8 11; do
    open_page "${COMMENTED_PROBLEM}/comentarios/${number}/reportar"
    expect_page "action=\"/api/v1/comments/${number}/reports\"" "form about the Reply ${number}"
done
# Under a Hidden Post, which vecina posted and still reads, no Comment does.
"${E2E_COMPOSE[@]}" exec -T prod backend solution hide --number 2 --reason spam >/dev/null ||
    fail "'backend solution hide' failed in the prod container"
request GET "${COMMENTED_SOLUTION}/comentarios/16/reportar"
hidden_post_status="${E2E_STATUS}"
open_page "${COMMENTED_SOLUTION}"
"${E2E_COMPOSE[@]}" exec -T prod backend solution unhide --number 2 >/dev/null ||
    fail "'backend solution unhide' failed in the prod container"
[[ "${hidden_post_status}" == 404 ]] || fail "the Report form of a Comment under a Hidden Solution answered ${hidden_post_status}, not 404"
expect_page '<li id="comentario-16">' 'Comment 16, under the Hidden Solution'
[[ "${E2E_BODY}" != *'/reportar"'* ]] || fail "${E2E_PAGE}, Hidden, offers a Report"
expect_comment_pills 0
[[ "${E2E_BODY}" != *'aria-label="Votar'* && "${E2E_BODY}" != *'aria-label="Quitar mi voto'* ]] || fail "${E2E_PAGE}, Hidden, shows a pill"
[[ "${E2E_BODY}" != *'>Responder<'* && "${E2E_BODY}" != *'id="comentar"'* ]] || fail "${E2E_PAGE}, Hidden, shows a form"
expect_redirect "/problemas/1/comentarios/3/reportar" 308 "${COMMENTED_PROBLEM}/comentarios/3/reportar"
expect_redirect "/soluciones/4/comentarios/3/reportar" 308 "${COMMENTED_PROBLEM}/comentarios/3/reportar"
pass

check "the edit page of a Comment is its own Member's, says why a Hidden one takes no edit, and is the 404 page for anybody else"
open_page "${COMMENTED_SOLUTION}"
expect_page "<a href=\"${COMMENTED_SOLUTION}/comentarios/16/editar\">Editar</a>" '"Editar" of the Comment 16, of vecina'
open_page "${COMMENTED_PROBLEM}"
[[ "${E2E_BODY}" != *"/comentarios/7/editar\""* ]] || fail "${E2E_PAGE} offers to edit 7, which is Hidden"
expect_redirect "/soluciones/2/comentarios/16/editar" 308 "${COMMENTED_SOLUTION}/comentarios/16/editar"
open_page "${COMMENTED_SOLUTION}/comentarios/16/editar"
expect_page '<meta name="robots" content="noindex, nofollow"/>' 'noindex'
open_page "${COMMENTED_PROBLEM}/comentarios/7/editar?error=comentario-oculto&text=Hola"
expect_page '<p class="comment-closed" role="alert">Mientras este comentario esté oculto no se puede editar.</p>' 'sentence that it is Hidden'
expect_page '>Hola</textarea>' 'text refused'
[[ "${E2E_BODY}" != *'action="/api/v1/comments/'* ]] || fail "${E2E_PAGE} shows the form"
# The place of a removed one, that of somebody else's Hidden one, and none.
for page in "${COMMENTED_PROBLEM}/comentarios/10" "${COMMENTED_SOLUTION}/comentarios/19" "${COMMENTED_PROBLEM}/comentarios/999999999"; do
    request GET "${page}/editar"
    [[ "${E2E_STATUS}" == 404 ]] || fail "${page}/editar answered ${E2E_STATUS}, not 404"
done
pass

# The page at $1/eliminar confirms removing the Comment at $1, saying $2, over the Comment.
expect_comment_removal() {
    open_page "$1/eliminar"
    [[ "${E2E_PAGE}" == "$1/eliminar" ]] || fail "$1/eliminar led to ${E2E_PAGE}"
    expect_page "<h1>¿Eliminar este comentario?</h1><p>$2</p>" "question, and \"$2\""
    expect_page '<meta name="robots" content="noindex, nofollow"/>' 'noindex'
    expect_page '<div class="comment-to-remove"><p class="comment-byline">' 'the Comment'
    expect_page '>Sí, eliminar</button>' 'button "Sí, eliminar"'
}

check "each Comment and Reply of a Member offers \"Eliminar\", a Hidden one included, and its confirmation page says how many Replies stay, and is the 404 page for anybody else"
open_page "${COMMENTED_PROBLEM}"
for own in 7 9 13; do
    expect_page "<a href=\"${COMMENTED_PROBLEM}/comentarios/${own}/eliminar\">Eliminar</a>" "\"Eliminar\" of the Hidden ${own}, of vecina"
done
# Of tendera, of nobody, and a line in the place of a removed one.
for number in 1 4 10; do
    [[ "${E2E_BODY}" != *"/comentarios/${number}/eliminar\""* ]] || fail "${E2E_PAGE} offers to remove ${number}"
done
expect_comment_removal "${COMMENTED_PROBLEM}/comentarios/7" "Tiene 1 respuesta, que se queda. No se puede deshacer."
expect_comment_removal "${COMMENTED_PROBLEM}/comentarios/9" "No se puede deshacer."
expect_redirect "/soluciones/4/comentarios/7/eliminar" 308 "${COMMENTED_PROBLEM}/comentarios/7/eliminar"
# The first two are under the Problem she posted.
for page in "${COMMENTED_PROBLEM}/comentarios/1" "${COMMENTED_PROBLEM}/comentarios/10" "${COMMENTED_SOLUTION}/comentarios/19" "${COMMENTED_PROBLEM}/comentarios/999999999"; do
    request GET "${page}/eliminar"
    [[ "${E2E_STATUS}" == 404 ]] || fail "${page}/eliminar answered ${E2E_STATUS}, not 404"
done
pass

# Narrows the page fetched last to the Comment $1 of the list of its Member's own.
look_within_own_comment() {
    [[ "${E2E_BODY}" == *"/perfil/comentarios/$1/eliminar"* ]] || fail "${E2E_PAGE} does not list the Comment $1"
    local before="${E2E_BODY%%"/perfil/comentarios/$1/eliminar"*}" after="${E2E_BODY#*"/perfil/comentarios/$1/eliminar"}"
    E2E_BODY="${before##*<li>}/perfil/comentarios/$1/eliminar${after%%</li>*}"
}

check "a Member finds all their Comments on their own list, newest first in pages of 20, a Hidden one marked and offering \"Eliminar\" alone, and /perfil counts and links to it"
open_page /perfil
expect_page '<h2>Tus comentarios</h2><p><a href="/perfil/comentarios">45 comentarios</a>.</p>' 'count of 45 Comments, a link to the list'
open_page /perfil/dejar
expect_page 'Escribiste <a href="/perfil/comentarios">45 comentarios</a>.</li>' 'the same count on the leave confirmation'
open_page /perfil/comentarios
expect_page '<meta name="robots" content="noindex, nofollow"/>' 'noindex'
expect_page 'Página 1 de 3' 'first of 3 pages'
expect_redirect "/perfil/comentarios?pagina=9" 307 "/perfil/comentarios?pagina=3"
open_page "/perfil/comentarios?pagina=3"
# Without what React sends beside the HTML, which holds each link again.
own_page="${E2E_BODY%%</main>*}"
listed="$(grep -oE '/perfil/comentarios/[0-9]+/eliminar' <<<"${own_page}" | grep -oE '[0-9]+' | paste -sd ' ' -)"
[[ "${listed}" == "16 13 9 7 3" ]] || fail "${E2E_PAGE} lists the Comments ${listed}"
look_within_own_comment 3
expect_page "<a href=\"${COMMENTED_PROBLEM}/comentarios/3\">Horarios de buses en tiempo real</a>" 'title of the Problem as a link to the Comment'
expect_page "<a href=\"${COMMENTED_PROBLEM}/comentarios/3/editar\">Editar</a>" '"Editar"'
[[ "${E2E_BODY}" != *'Oculto'* ]] || fail "the Comment 3 is marked as Hidden"
E2E_BODY="${own_page}"
look_within_own_comment 16
expect_page "<a href=\"${COMMENTED_SOLUTION}/comentarios/16\">" 'link to the Comment under the Solution'
E2E_BODY="${own_page}"
look_within_own_comment 7
expect_page '<span class="hidden-badge">Oculto</span>' 'mark "Oculto"'
[[ "${E2E_BODY}" != *'>Editar<'* ]] || fail "the Hidden Comment 7 offers \"Editar\" on the list"
expect_comment_removal /perfil/comentarios/7 "Tiene 1 respuesta, que se queda. No se puede deshacer."
expect_page '<a href="/perfil/comentarios">Cancelar</a>' '"Cancelar" back to the list'
# Of tendera, a line in the place of a removed one, and none.
for number in 1 10 999999999 uno; do
    request GET "/perfil/comentarios/${number}/eliminar"
    [[ "${E2E_STATUS}" == 404 ]] || fail "/perfil/comentarios/${number}/eliminar answered ${E2E_STATUS}, not 404"
done
pass

check "a Hidden Solution's thread shows its poster no form, but the text of a Comment refused for it"
open_page "${HIDDEN_SOLUTION}"
expect_page '>0 comentarios</h2>' 'count of no Comments'
[[ "${E2E_BODY}" != *'id="comentar"'* ]] || fail "${E2E_PAGE}, Hidden, shows the form or its place"
open_page "${HIDDEN_SOLUTION}?error=comentario-publicacion-oculta&text=Hola"
look_within '<div id="comentar"' '</textarea>' 'place of the form'
expect_page 'role="alert">Mientras esta publicación esté oculta no se puede comentar.</p>' 'sentence that the Solution is Hidden'
expect_page '>Hola</textarea>' 'text refused'
pass

check "the edit page of a Comment under a Hidden Solution of its own Member says why it takes no edit, over the text refused"
hidden_place_comment="$(run_sql "INSERT INTO comments (id, solution_id, text, posted_by, written_at)
    SELECT gen_random_uuid(), solutions.id, 'De antes', members.id, now() FROM solutions, members
    WHERE solutions.number = 6 AND username = 'vecina' RETURNING number" "writing a Comment of vecina under a Hidden Solution")"
open_page /perfil/comentarios
look_within_own_comment "${hidden_place_comment}"
expect_page "<a href=\"${HIDDEN_SOLUTION}/comentarios/${hidden_place_comment}\">" 'title of their own Hidden Solution, still a link'
[[ "${E2E_BODY}" != *'>Editar<'* ]] || fail "a Comment under a Hidden Solution offers \"Editar\" on the list"
open_page "${HIDDEN_SOLUTION}/comentarios/${hidden_place_comment}/editar?error=comentario-publicacion-oculta&text=Hola"
run_sql "DELETE FROM comments WHERE number = ${hidden_place_comment}" "deleting the Comment of vecina"
expect_page 'role="alert">Mientras esta publicación esté oculta no se puede editar el comentario.</p>' 'sentence that the Solution is Hidden'
expect_page '>Hola</textarea>' 'text refused'
[[ "${E2E_BODY}" != *'action="/api/v1/comments/'* ]] || fail "${E2E_PAGE} shows the form"
pass

check "the poster of a Hidden Solution finds it on their own Public page, counted and marked \"Oculto\""
open_page "${VECINA}/soluciones"
expect_public_page_counts "${VECINA}" 5 3 solutions
expect_page '<p>Las publicaciones marcadas «Oculto» solo las ves tú.</p>' 'line explaining the mark "Oculto"'
look_within_solution_card "${HIDDEN_SOLUTION}" "Baches a la vista"
expect_page '<span class="licence-badge">Apache-2.0</span><span class="hidden-badge">Oculto</span></h2>' 'licence and badge "Oculto" beside the name'
open_page "${VECINA}/soluciones"
look_within_solution_card /soluciones/2-buses-en-vivo "Buses en vivo"
[[ "${E2E_BODY}" != *'hidden-badge'* ]] || fail "the card of Solution 2, which anyone sees, says \"Oculto\""
pass

# The page at $1 confirms a removal with the question $2, and offers the way back to the post.
expect_removal_question() {
    open_page "$1"
    [[ "${E2E_PAGE}" == "$1" ]] || fail "$1 led to ${E2E_PAGE}"
    expect_page "<p>$2</p>" "question \"$2\""
    expect_page '<meta name="robots" content="noindex, nofollow"/>' 'noindex'
    expect_page '>Sí, eliminar</button>' 'button "Sí, eliminar"'
    expect_page "<a href=\"${1%/eliminar}\">Cancelar</a>" "\"Cancelar\" leading to ${1%/eliminar}"
}

check "a Hidden Solution's edit page and Report form answer its poster 404, and its confirmation page opens"
for page in editar reportar; do
    request GET "${HIDDEN_SOLUTION}/${page}"
    [[ "${E2E_STATUS}" == 404 ]] || fail "${HIDDEN_SOLUTION}/${page} answered its poster ${E2E_STATUS}, not 404"
done
expect_removal_question "${HIDDEN_SOLUTION}/eliminar" "¿Eliminar esta Solución? Está enlazada con 1 problema. No se puede deshacer."
pass

check "an edit refused since the Solution was Hidden is told on its page"
open_page "${HIDDEN_SOLUTION}?error=edicion-oculto"
expect_page 'role="status">Una Solución oculta no se puede editar.</p>' 'sentence that it cannot be edited'
pass

check "the confirmation of removing a Solution counts its Votes, the Problems it addresses and the Comments that go with it, and that of a Problem its Votes, the Solutions proposed for it and its Comments"
expect_removal_question /soluciones/2-buses-en-vivo/eliminar "¿Eliminar esta Solución? Tiene 2 votos. Está enlazada con 2 problemas. También se eliminarán 6 comentarios. No se puede deshacer."
expect_page '<h1>Buses en vivo</h1>' "<h1> with the Solution's name"
expect_removal_question "${SOLUTIONS_PROBLEM}/eliminar" \
    "¿Eliminar este problema? Tiene ${first_votes} votos y 3 soluciones propuestas. También se eliminarán 9 comentarios. No se puede deshacer."
E2E_COOKIES=()
pass

# The block that proposes a Solution, as `look_within` takes it: it ends with its section.
PROPOSING=('<div id="proponer" class="proposing">' '</section>' 'block "Proponer una Solución"')

# On a Problem's page fetched last, the block shows no field.
expect_no_proposing_field() {
    [[ "${E2E_BODY}" != *'name="repository"'* ]] || fail "${E2E_PAGE} shows $1 the field for a Repository's address"
}

check "logged out, the block \"Proponer una Solución\" shows a link to log in in place of the field"
open_page /problemas/5
look_within "${PROPOSING[@]}"
expect_page '<a href="/entrar?destino=solucion-para-5">Entra para proponer una Solución</a>' '"Entra para proponer una Solución"'
expect_no_proposing_field nobody
pass

UNKNOWN_REFUSAL='<p class="form-error" role="alert">No se pudo completar lo que pediste.</p>'

# Opens $1 and checks that it shows the generic refusal above its title, no other, and its form.
expect_unknown_refusal() {
    open_page "$1"
    local above_heading="${E2E_BODY%%<h1>*}" shown="${E2E_BODY%%</footer>*}"
    [[ "${above_heading}" == *"${UNKNOWN_REFUSAL}"* ]] || fail "$1 shows no generic refusal above its title"
    [[ "${shown#*"${UNKNOWN_REFUSAL}"}" != *'role="alert"'* ]] || fail "$1 shows a second refusal"
}

check "the login page, and the code page of a browser that asked for no code, show one generic line at their top for an unknown error"
expect_unknown_refusal '/entrar?error=no-existe'
read_form email
expect_unknown_refusal '/entrar/codigo?error=no-existe'
expect_page '<a href="/entrar">Pedir un código nuevo</a>' 'link "Pedir un código nuevo"'
pass

check "the code page of a browser that asked for no code says that the code is from another browser, or no longer works, and with no error leads to /entrar"
open_page '/entrar/codigo?error=navegador'
expect_page 'role="alert">Ese código se pidió desde otro navegador.' "sentence of a code from another browser"
open_page '/entrar/codigo?error=caducado'
expect_page 'role="alert">Ese código ya no sirve. Pide uno nuevo.</p>' "sentence of a code that no longer works"
open_page '/entrar/codigo?error=incorrecto'
[[ "${E2E_PAGE}" == /entrar ]] || fail "/entrar/codigo with no login attempt led to ${E2E_PAGE}"
pass

check "the login page says the wait of a cap, and one minute when the address was edited or names none"
for wait in "&minutos=1260:1260 minutos" "&minutos=49:49 minutos" "&minutos=-3:1 minuto" "&minutos=mil:1 minuto" "&horas=3:1 minuto" ":1 minuto"; do
    open_page "/entrar?error=limite${wait%%:*}"
    expect_page "Pediste demasiados códigos. Inténtalo de nuevo en ${wait#*:}." "wait of ${wait%%:*}"
done
pass

# What both boxes that accept the Privacy notice, at the first login and when it changed, say after
# naming it.
WHAT_IS_PUBLIC='Mi nombre de usuario, lo que publique, mis comentarios y mi página pública son visibles para cualquier persona, y otros Miembros pueden mencionarme.</span>'

# A login with no destination lands on the welcome at /?aviso=bienvenida, which the router's
# tests check; this run spends its first Login code on the way back from a pill.
check "a new Member logs in through the pill on a Problem's page, told of a code and a Username refused and of an error neither page knows, and lands back on it, having cast nothing"
ask_for_login_code "${email}" "${seeded_login}"
expect_unknown_refusal '/entrar/codigo?error=no-existe'
open_page '/entrar/codigo?aviso=no-existe'
[[ "${E2E_BODY}" != *'role="status"'* ]] || fail "${E2E_PAGE} shows a notice for an unknown aviso"
read_form code
fill code 12345
press
expect_location '^/entrar/codigo\?error=formato$'
follow
expect_page 'role="alert">El código tiene 6 números.</p>' 'sentence "El código tiene 6 números."'
type_login_code "${email}"
expect_unknown_refusal '/entrar/nombre?error=no-existe'
expect_page "${WHAT_IS_PUBLIC}" "box that says the Comments are public and others can mention them"
read_form username
fill username "a b"
tick is_15_or_older
tick accepts_privacy_notice
press
expect_location '^/entrar/nombre\?error=espacios&nombre=a%20b$'
follow
expect_page 'role="alert">No uses espacios.</p>' 'sentence "No uses espacios."'
read_form username
expect_field username "a b"
pick_username "${username}"
[[ "${E2E_PAGE}" == "${seeded_page}" ]] ||
    fail "logging in from ${seeded_login} landed on ${E2E_PAGE}, not on ${seeded_page}"
expect_member_header "" ""
expect_problem_pills Votar "${seeded_votes}" "${INVITE}"
pass

# The slugs of the Categories, in the list's order, as the migration put them in.
CATEGORIES="movilidad seguridad basura servicios-basicos espacio-publico salud educacion medio-ambiente tramites economia comunidad otro"

# The read of the Problem numbered $1 behind its page, as the API answers it to the Member
# logged in, in E2E_BODY.
read_problem() {
    request GET "/api/v1/problems/$1"
    [[ "${E2E_STATUS}" == 200 ]] || fail "the read of Problem $1 answered ${E2E_STATUS}"
}

# The read fetched last, a Problem's, is filed under the Categories whose slugs $1 lists, in
# that order and no other, and carries the Tags $2 lists, as JSON writes them.
expect_filed_under() {
    local categories
    [[ "${E2E_BODY}" =~ \"categories\":\[([^]]*)\] ]] || fail "the read of the Problem holds no categories"
    categories="$(grep -oE '"slug":"[^"]*"' <<<"${BASH_REMATCH[1]}" | sed -E 's/"slug":"([^"]*)"/\1/' | paste -sd ' ' -)"
    [[ "${categories}" == "$1" ]] || fail "the Problem is filed under \"${categories}\", not \"$1\""
    expect_page "\"tags\":[$2]" "Tags [$2] in the read of the Problem"
}

TAG="prueba ${run}"
NO_CATEGORY='<a href="#posting-categories">Elige al menos una categoría.</a>'

check "the posting form asks for the Categories in the list's order, none ticked, and the Tags with the popular ones"
open_page /publicar
[[ "${E2E_PAGE}" == /publicar ]] || fail "/publicar sent a logged-in Member to ${E2E_PAGE}"
read_form title
[[ "$(boxes category)" == "${CATEGORIES}" ]] ||
    fail "the boxes of /publicar are \"$(boxes category)\", not \"${CATEGORIES}\""
[[ -z "$(boxes category ticked)" ]] || fail "/publicar opens with \"$(boxes category ticked)\" ticked"
expect_field tags ""
expect_page '<p id="posting-categories-label" class="posting-question">¿De qué trata?</p>' 'question "¿De qué trata?"'
expect_page 'Elige de una a tres categorías. Si ninguna sirve, elige «Otro».' 'hint of the Categories'
# The seed's Tags carried by the most visible posts, of either kind, lead the line.
expect_page '>Las más usadas: sin respuesta, buses, niñez, ' 'line "Las más usadas: " led by the popular Tags of the seed'
pass

check "/publicar shows one generic line at its top for an unknown error, over the form"
expect_unknown_refusal '/publicar?error=no-existe'
read_form title
pass

check "a post with no Category ticked comes back to an empty form with \"Elige al menos una categoría.\""
fill title "Prueba sin categoría ${run}"
fill description "Una prueba automática del sitio: un problema sin categoría."
fill tags "${TAG}"
press
expect_location '^/publicar\?error=categoria$'
follow
expect_page "${NO_CATEGORY}" 'summary "Elige al menos una categoría." linking to the question'
read_form title
expect_field title ""
expect_field tags ""
[[ -z "$(boxes category ticked)" ]] || fail "the refused form comes back with \"$(boxes category ticked)\" ticked"
pass

check "a Member posts a Problem from the form on /publicar under two Categories, with Tags, and lands on its page"
title="Prueba del sitio ${run}"
open_page /publicar
read_form title
fill title "${title}"
fill description "Una prueba automática del sitio: publica un problema desde el formulario."
fill place "Quito"
tick category movilidad
tick category espacio-publico
# A Tag of the seed typed in capitals, which keeps the display form it has, and a new one.
fill tags "Buses, ${TAG^}"
press
expect_location "^/problemas/[1-9][0-9]*-prueba-del-sitio-${run}\\?aviso=publicado$"
problem="${E2E_LOCATION%%\?*}"
follow
[[ "${E2E_PAGE}" == "${problem}"* ]] || fail "the Problem's address redirected to ${E2E_PAGE}"
expect_page "<h1>${title}</h1>" "<h1> with the posted title"
expect_page 'Quito' 'place it was posted with'
pass

check "the notice after posting asks \"¿Quieres agregar fotos?\" as a link to the Problem's form that adds an Image"
expect_page "role=\"status\">Tu Problema fue publicado. <a href=\"${problem}/foto\">¿Quieres agregar fotos?</a></p>" "notice linking \"¿Quieres agregar fotos?\" to ${problem}/foto"
pass

number="${problem#/problemas/}"
number="${number%%-*}"
card="id=\"problema-${number}\""

# The card of the Problem this run posted, on a list, as `look_within` takes it.
CARD=("${card}" '</article>' "card of Problem ${number}")

check "the read behind the Problem's page holds both Categories and the Tags"
read_problem "${number}"
expect_filed_under "movilidad espacio-publico" "\"buses\",\"${TAG}\""
pass

# The links a Category and a Tag lead to, as the site writes them: the Tag in its display form,
# encoded, so the space in this run's Tag is a `+`.
CATEGORY_LINKS='<span class="category-links"><span class="visually-hidden">Categorías: </span><a href="/problemas?categoria=movilidad">Movilidad y transporte</a> · <a href="/problemas?categoria=espacio-publico">Espacio público</a></span>'
TAG_LINKS="<span class=\"tag-links\"><span class=\"visually-hidden\">Etiquetas: </span><a href=\"/problemas?etiqueta=buses\">buses</a> · <a href=\"/problemas?etiqueta=prueba+${run}\">prueba ${run}</a></span>"

check "the Problem's page links its Categories, then its Tags, the one with a space encoded"
open_page "${problem}"
expect_page "<p class=\"problem-filing\">${CATEGORY_LINKS}${TAG_LINKS}</p>" "line of its Categories, then its Tags, as links"
pass

check "a card of the list and a row of the search results link the Problem's Solutions, counted, and its Categories on the meta line"
open_page /problemas
look_within "${CARD[@]}"
expect_page "</time> · <a href=\"${problem}#soluciones\">0 Soluciones</a> · <a href=\"${problem}#comentarios\">0 comentarios</a> · ${CATEGORY_LINKS}</p>" "counts of Solutions and Comments and Categories as links after the posting date"
open_page "/buscar?q=${run}"
look_within "${CARD[@]}"
expect_page "</time> · <a href=\"${problem}#soluciones\">0 Soluciones</a> · <a href=\"${problem}#comentarios\">0 comentarios</a> · ${CATEGORY_LINKS}</p>" "counts of Solutions and Comments and Categories as links after the posting date"
pass

# The seed's Problem 16 is filed under nothing and carries no Tag, as one from before
# Categories; 6 is filed under one Category and carries no Tag; 4 carries "alumbrado público".
check "a Problem's page with neither Categories nor Tags has no such line, one with Categories only links those, and a Tag's accent is encoded"
open_page /problemas/16
[[ "${E2E_BODY}" != *'class="problem-filing"'* ]] || fail "${E2E_PAGE} shows a line of Categories and Tags"
open_page /problemas/6
expect_page '<p class="problem-filing"><span class="category-links"><span class="visually-hidden">Categorías: </span><a href="/problemas?categoria=servicios-basicos">Agua y servicios básicos</a></span></p>' 'line of its one Category, with no Tag'
open_page /problemas/4
expect_page '<a href="/problemas?etiqueta=alumbrado+p%C3%BAblico">alumbrado público</a>' 'Tag "alumbrado público" linking to its encoded address'
pass

# The row of Categories on the page fetched last: the address of each link, decoded, then its
# text, one link per line, "Todas" first; a link marked current is prefixed with `*`.
category_row() {
    local row whole link text
    row="${E2E_BODY#*<nav class=\"category-row\" aria-label=\"Categorías\">}"
    [[ "${row}" != "${E2E_BODY}" ]] || fail "${E2E_PAGE} shows no row of Categories"
    row="${row%%</nav>*}"
    while [[ "${row}" =~ (<a[^>]*>)([^<]*)\</a\> ]]; do
        # Kept before `has_attribute`, whose own match replaces BASH_REMATCH.
        whole="${BASH_REMATCH[0]}" link="${BASH_REMATCH[1]}" text="${BASH_REMATCH[2]}"
        if has_attribute "${link}" aria-current; then printf '*'; fi
        printf '%s %s\n' "$(attribute "${link}" href)" "${text}"
        row="${row#*"${whole}"}"
    done
}

# `*`, the row's mark of the current link, when $1 is $2.
current_if() {
    if [[ "$1" == "$2" ]]; then printf '*'; fi
}

# The row of the page fetched last links "Todas" to $3, then the Categories $5 lists, each to the
# list at $4 it narrows to with $1 after its `categoria` (`&orden=votos`, say), and marks the one
# whose slug is $2 ("" for "Todas") as current.
expect_row_of() {
    local slug expected
    expected="$(current_if "" "$2")$3"
    for slug in $5; do
        expected+=$'\n'"$(current_if "${slug}" "$2")$4?categoria=${slug}$1"
    done
    [[ "$(category_row | cut -d ' ' -f 1)" == "${expected}" ]] ||
        fail "the row of Categories on ${E2E_PAGE} is \"$(category_row)\", expected the addresses \"${expected}\""
    [[ "$(category_row | head -n 1 | cut -d ' ' -f 2-)" == Todas ]] || fail "the row on ${E2E_PAGE} does not start with \"Todas\""
}

# The row on a list of Problems: the twelve Categories, in the list's order.
expect_category_row() {
    expect_row_of "$1" "$2" "$3" /problemas "${CATEGORIES}"
}

# The row on a list of Solutions, with the same arguments: the Categories that hold a Solution
# anyone sees. In the seed "Otro", the last, is the one that holds none.
expect_solution_category_row() {
    expect_row_of "$1" "$2" "$3" /soluciones "${CATEGORIES% otro}"
}

NO_CARD_OF_6='id="problema-6"'

check "the list of Problems shows the row of Categories with \"Todas\" marked, each link keeping orden and dropping pagina"
open_page "/problemas?orden=votos&pagina=2"
expect_category_row "&orden=votos" "" "/problemas?orden=votos"
open_page /problemas
expect_category_row "" "" /problemas
[[ "$(category_row | sed -n 2p)" == "/problemas?categoria=movilidad Movilidad y transporte" ]] ||
    fail "the row's first Category on /problemas is \"$(category_row | sed -n 2p)\""
pass

check "following a Category's link from the list of Problems shows its Problems under its name, the run's Problem and not one of another Category"
movilidad="$(category_row | sed -n 's#^\(/problemas?categoria=movilidad\) .*#\1#p')"
open_page "${movilidad}"
[[ "${E2E_PAGE}" == "/problemas?categoria=movilidad" ]] || fail "the row's link opened ${E2E_PAGE}"
expect_page '<h1>Movilidad y transporte</h1>' 'heading "Movilidad y transporte"'
expect_page '<title>Movilidad y transporte · Problemas | Problem Repository</title>' 'title "Movilidad y transporte · Problemas"'
[[ "${E2E_BODY}" != *'<p>Lo que necesitan las personas de Quito.</p>'* ]] || fail "${E2E_PAGE} shows the whole list's intro"
expect_category_row "" movilidad /problemas
expect_page "${card}" "card of Problem ${number}, filed under Movilidad y transporte"
# The seed's 6 is filed under "Agua y servicios básicos" alone.
[[ "${E2E_BODY}" != *"${NO_CARD_OF_6}"* ]] || fail "${E2E_PAGE} shows the seed's Problem 6, of another Category"
pass

check "a Category's list holding a Problem is indexable and canonical to itself without orden or pagina, and in the sitemap"
for page in "/problemas?categoria=movilidad" "/problemas?categoria=movilidad&orden=votos&pagina=1"; do
    open_page "${page}"
    [[ "${E2E_BODY}" != *'<meta name="robots"'* ]] || fail "${page} is not indexable"
    [[ "$(canonical)" == "${site_origin}/problemas?categoria=movilidad" ]] ||
        fail "${page}'s canonical link is \"$(canonical)\", not ${site_origin}/problemas?categoria=movilidad"
done
expect_page '<a href="/problemas?categoria=movilidad">Más recientes</a>' '"Más recientes" keeping the Category'
expect_page '<a aria-current="page" href="/problemas?categoria=movilidad&amp;orden=votos">Más votados</a>' '"Más votados" marked current, keeping the Category'
request GET /sitemap.xml
[[ "${E2E_STATUS}" == 200 ]] || fail "/sitemap.xml answered ${E2E_STATUS}"
expect_page "<loc>${site_origin}/problemas?categoria=movilidad</loc>" "address of the list of Movilidad y transporte"
pass

check "a Tag followed from the Problem's page narrows the list in any spelling, says so with \"Quitar\", and is noindex and out of the sitemap"
open_page "${problem}"
tag_link="$(sed -n "s#.*<a href=\"\(/problemas?etiqueta=prueba+${run}\)\">prueba ${run}</a>.*#\1#p" <<<"${E2E_BODY}")"
[[ -n "${tag_link}" ]] || fail "${problem} shows no link of the Tag \"prueba ${run}\""
open_page "${tag_link}"
expect_page "${NOINDEX}" 'noindex, follow'
expect_page "<p class=\"list-narrowed-by\">Con la etiqueta «prueba ${run}». <a href=\"/problemas\">Quitar</a></p>" "line \"Con la etiqueta «prueba ${run}».\" with \"Quitar\" leading to /problemas"
expect_page "${card}" "card of Problem ${number}, which carries the Tag"
[[ "$(card_numbers)" == "${number}" ]] || fail "${E2E_PAGE} shows other cards than Problem ${number}'s: $(card_numbers)"
expect_category_row "&etiqueta=prueba+${run}" "" "/problemas?etiqueta=prueba+${run}"
open_page "/problemas?etiqueta=PRUEBA+${run}&orden=votos"
expect_page "Con la etiqueta «prueba ${run}». <a href=\"/problemas?orden=votos\">Quitar</a>" "the Tag in its display form, and \"Quitar\" keeping the order"
expect_page "${card}" "card of Problem ${number}"
request GET /sitemap.xml
[[ "${E2E_BODY}" != *etiqueta* ]] || fail "/sitemap.xml lists a Tag's list"
pass

check "a Category and a Tag combine, with orden=votos, and \"Quitar\" keeps the Category and the order"
open_page "/problemas?categoria=movilidad&etiqueta=Buses&orden=votos"
expect_page '<h1>Movilidad y transporte</h1>' 'heading "Movilidad y transporte"'
expect_page '<p class="list-narrowed-by">Con la etiqueta «buses». <a href="/problemas?categoria=movilidad&amp;orden=votos">Quitar</a></p>' 'line of the Tag with "Quitar" keeping the Category and the order'
expect_page "${NOINDEX}" 'noindex, follow'
[[ "$(canonical)" == "${site_origin}/problemas?categoria=movilidad&amp;etiqueta=buses" ]] ||
    fail "${E2E_PAGE}'s canonical link is \"$(canonical)\""
expect_category_row "&etiqueta=buses&orden=votos" movilidad "/problemas?etiqueta=buses&orden=votos"
expect_page '<a aria-current="page" href="/problemas?categoria=movilidad&amp;etiqueta=buses&amp;orden=votos">Más votados</a>' '"Más votados" marked current, keeping both'
expect_page "${card}" "card of Problem ${number}, filed under Movilidad y transporte with the Tag buses"
# The seed's 1 and 18 are filed under movilidad with buses; its 13 under movilidad without.
expect_page 'id="problema-1"' "the seed's Problem 1"
expect_page 'id="problema-18"' "the seed's Problem 18"
[[ "${E2E_BODY}" != *'id="problema-13"'* ]] || fail "${E2E_PAGE} shows the seed's 13, which carries no Tag buses"
pass

# The seed files under economia only its Hidden 3.
check "a Category with no Problem, or none with the Tag, shows the empty sentence and \"Publicar un Problema\", noindex and out of the sitemap"
for page in "/problemas?categoria=economia" "/problemas?categoria=seguridad&etiqueta=buses"; do
    open_page "${page}"
    expect_page '<h2 id="empty-state-title">Todavía no hay Problemas en esta categoría.</h2>' 'sentence "Todavía no hay Problemas en esta categoría."'
    expect_page '<a class="button" href="/publicar">Publicar un Problema</a>' '"Publicar un Problema" linking to /publicar'
    expect_page "${NOINDEX}" 'noindex, follow'
    [[ -n "$(category_row)" ]] || fail "${page} shows no row of Categories"
done
request GET /sitemap.xml
[[ "${E2E_BODY}" != *'/problemas?categoria=economia<'* ]] || fail "/sitemap.xml lists the empty list of economia"
pass

check "/problemas is indexable, canonical to itself without orden or pagina, and in the sitemap once, as the home page is"
for page in /problemas "/problemas?orden=votos&pagina=2"; do
    open_page "${page}"
    [[ "${E2E_PAGE}" == "${page}" ]] || fail "${page} redirected to ${E2E_PAGE}"
    [[ "${E2E_BODY}" != *'<meta name="robots"'* ]] || fail "${page} is not indexable"
    expect_page '<title>Problemas de la comunidad | Problem Repository</title>' 'title "Problemas de la comunidad"'
    expect_problem_list_canonical
done
request GET /sitemap.xml
[[ "${E2E_STATUS}" == 200 ]] || fail "/sitemap.xml answered ${E2E_STATUS}"
for page in / /problemas; do
    [[ "$(grep -oF "<loc>${site_origin}${page}</loc>" <<<"${E2E_BODY}" | wc -l)" == 1 ]] ||
        fail "/sitemap.xml does not list ${site_origin}${page} once"
done
pass

check "each address the list of Problems had at / answers 308 to /problemas with the same parameters"
for query in "orden=votos" "pagina=2" "orden=votos&pagina=2" "orden=otra" "pagina=0"; do
    request GET "/?${query}"
    [[ "${E2E_STATUS}" == 308 && "$(location_path "${E2E_LOCATION}")" == "/problemas?${query}" ]] ||
        fail "/?${query} answered ${E2E_STATUS} to ${E2E_LOCATION}"
done
pass

# The seed: "mercados populares" only on the Hidden 3, `groseria` refused, `huecos` merged away.
check "an unknown Category, a Tag no visible Problem carries, a parameter twice or empty, and a pagina past the last show the 404 page"
for page in "/problemas?categoria=nada" "/problemas?etiqueta=mercados+populares" "/problemas?etiqueta=groseria" \
    "/problemas?etiqueta=huecos" "/problemas?etiqueta=nunca-${run}" "/problemas?categoria=movilidad&etiqueta=nunca-${run}" \
    "/problemas?categoria=" "/problemas?categoria=movilidad&categoria=salud" "/problemas?categoria=movilidad&pagina=2"; do
    request GET "${page}"
    [[ "${E2E_STATUS}" == 404 ]] || fail "${page} answered ${E2E_STATUS}, not 404"
    # The page's body may come in its React payload; its title is always in the HTML.
    [[ "${E2E_BODY}" == *'<title>No encontramos esta página | Problem Repository</title>'* ]] ||
        fail "${page} is not the site's 404 page"
done
pass

# When each Solution on the list fetched last was posted, one per line, in the order of its cards.
posting_times() {
    grep -oE 'Publicada por [^<]*(<a [^>]*>[^<]*</a>)?[^<]* el <time dateTime="[^"]*"' <<<"${E2E_BODY}" |
        grep -oE 'dateTime="[^"]*"' | cut -d '"' -f 2 || true
}

check "logged out, the header leads with \"Problemas\" and \"Soluciones\", marks the list being read and ends with \"Entrar\", both lists offer \"Publicar un Problema\" and \"Publicar una Solución\", and the site's name is in each page's title and footer, not in the header"
# The list fetched last offers both ways to post in its own header.
expect_posting_links() {
    look_within '<header class="page-header list-header">' '</header>' "list's header"
    expect_page '<a class="button" href="/publicar">Publicar un Problema</a><a class="button" href="/publicar/solucion">Publicar una Solución</a>' '"Publicar un Problema" and "Publicar una Solución" side by side in the list'"'"'s header'
}
put_session_aside
for page in /problemas "/problemas?orden=votos&pagina=2" "/problemas?categoria=movilidad" "/problemas?etiqueta=buses&categoria=movilidad&pagina=1"; do
    open_page "${page}"
    expect_logged_out_header /problemas
    expect_site_name
    expect_posting_links
done
for page in /soluciones "/soluciones?categoria=movilidad" "/soluciones?etiqueta=buses" "/soluciones?pagina=2"; do
    open_page "${page}"
    expect_logged_out_header /soluciones
    expect_site_name
    expect_posting_links
done
for page in / /problemas/5 /soluciones/2-buses-en-vivo /buscar "/buscar?q=arboles" /privacidad; do
    open_page "${page}"
    expect_logged_out_header ""
    expect_site_name
done
take_session_back
pass

check "logged out, the Privacy notice says which features have not arrived yet, and the Posting rules say what a good Comment is"
put_session_aside
open_page /privacidad
expect_page '<li>Los votos en los comentarios, las menciones y las notificaciones todavía no están en el sitio.' 'line on what has not arrived yet'
open_page /normas
expect_page '>Qué es un buen comentario</h2><p>Un buen comentario ayuda a entender el Problema o a mejorar la Solución' 'section "Qué es un buen comentario"'
take_session_back
pass

# The seed shows 21 Solutions to anyone, so the list has two pages; vecina's Hidden 6 is in none.
check "logged out, the header leads to /soluciones, which lists the sample Solutions newest first, 20 to a page, with page links and the row of Categories"
put_session_aside
open_page /problemas
expect_logged_out_header /problemas
open_page /soluciones
take_session_back
expect_page '<title>Soluciones | Problem Repository</title>' 'title "Soluciones"'
expect_page '<h1>Soluciones</h1><p>Lo que la comunidad propone para sus Problemas.</p>' 'heading "Soluciones" with its intro'
expect_solution_category_row "" "" /soluciones
first_page="$(solution_cards)"
[[ "$(wc -l <<<"${first_page}")" == 20 ]] || fail "${E2E_PAGE} shows $(wc -l <<<"${first_page}") Solutions, not 20; seed the stack with 'just prod-local --seed'"
[[ "$(posting_times | wc -l)" == 20 ]] || fail "${E2E_PAGE} shows $(posting_times | wc -l) posting dates for 20 cards"
[[ "$(posting_times)" == "$(posting_times | sort -r)" ]] || fail "${E2E_PAGE} does not list the newest first: $(posting_times | paste -sd ' ' -)"
expect_page '<span aria-current="page">Página 1 de 2</span>' '"Página 1 de 2"'
expect_page '<a class="page-links-next" href="/soluciones?pagina=2">' '"Siguiente" linking to /soluciones?pagina=2'
look_within_solution_card /soluciones/2-buses-en-vivo "Buses en vivo"
expect_outside_link https://github.com/minka-ec/buses-en-vivo github.com/minka-ec/buses-en-vivo
expect_outside_link https://buses.example.org/quito "Úsala en buses.example.org"
open_page "/soluciones?pagina=2"
second_page="$(solution_cards)"
[[ -n "${second_page}" ]] || fail "${E2E_PAGE} shows no Solution"
[[ -z "$(comm -12 <(sort <<<"${first_page}") <(sort <<<"${second_page}"))" ]] ||
    fail "${E2E_PAGE} repeats Solutions of the first page"
expect_page '<a class="page-links-previous" href="/soluciones">' '"Anterior" linking to /soluciones'
# The seed's 1 addresses only a Hidden Problem, which takes it out of no list.
grep -qx 1 <(printf '%s\n%s\n' "${first_page}" "${second_page}") || fail "/soluciones lists no Solution 1, whose only Problem is Hidden"
! grep -qx 6 <(printf '%s\n%s\n' "${first_page}" "${second_page}") || fail "/soluciones lists the Hidden Solution 6"
pass

check "/soluciones is indexable, canonical to itself without pagina, and in the sitemap"
for page in /soluciones "/soluciones?pagina=2"; do
    open_page "${page}"
    [[ "${E2E_BODY}" != *'<meta name="robots"'* ]] || fail "${page} is not indexable"
    [[ "$(canonical)" == "${site_origin}/soluciones" ]] ||
        fail "${page}'s canonical link is \"$(canonical)\", not ${site_origin}/soluciones"
done
request GET /sitemap.xml
[[ "${E2E_STATUS}" == 200 ]] || fail "/sitemap.xml answered ${E2E_STATUS}"
expect_page "<loc>${site_origin}/soluciones</loc>" "address of the list of Solutions"
pass

# The list of Solutions fetched last holds exactly those whose numbers $1 lists, lowest first.
expect_solutions_listed() {
    local listed
    listed="$(solution_cards | sort -n | paste -sd ' ' -)"
    [[ "${listed}" == "$1" ]] || fail "${E2E_PAGE} lists the Solutions \"${listed}\", not \"$1\""
}

# "Movilidad y transporte" holds six of the seed's Solutions anyone sees, 2 among them, and the
# Hidden 6.
check "following a Category from the row of /soluciones shows its Solutions under its name, the row's links kept within /soluciones"
open_page /soluciones
movilidad="$(category_row | sed -n 's#^\(/soluciones?categoria=movilidad\) .*#\1#p')"
open_page "${movilidad}"
[[ "${E2E_PAGE}" == "/soluciones?categoria=movilidad" ]] || fail "the row's link opened ${E2E_PAGE}"
expect_page '<h1>Movilidad y transporte</h1>' 'heading "Movilidad y transporte"'
expect_page '<title>Movilidad y transporte · Soluciones | Problem Repository</title>' 'title "Movilidad y transporte · Soluciones"'
[[ "${E2E_BODY}" != *'<p>Lo que la comunidad propone para sus Problemas.</p>'* ]] || fail "${E2E_PAGE} shows the full list's intro"
expect_solution_category_row "" movilidad /soluciones
look_within_solution_card /soluciones/2-buses-en-vivo "Buses en vivo"
# look_within_solution_card narrowed the page to one card, so the list is read again whole.
open_page "${movilidad}"
expect_solutions_listed "2 3 4 11 14 22"
[[ "${E2E_BODY}" != *'class="page-links"'* ]] || fail "${E2E_PAGE} shows page links for one page"
pass

check "a Category's list of Solutions that holds one is indexable, canonical to itself without pagina, and in the sitemap"
for page in "/soluciones?categoria=movilidad" "/soluciones?categoria=movilidad&pagina=1"; do
    open_page "${page}"
    [[ "${E2E_BODY}" != *'<meta name="robots"'* ]] || fail "${page} is not indexable"
    [[ "$(canonical)" == "${site_origin}/soluciones?categoria=movilidad" ]] ||
        fail "${page}'s canonical link is \"$(canonical)\", not ${site_origin}/soluciones?categoria=movilidad"
done
request GET /sitemap.xml
[[ "${E2E_STATUS}" == 200 ]] || fail "/sitemap.xml answered ${E2E_STATUS}"
expect_page "<loc>${site_origin}/soluciones?categoria=movilidad</loc>" "address of the list of Solutions of Movilidad y transporte"
pass

# "Economía y empleo" holds the Solution 1 alone, whose only Problem is the Hidden 3.
check "a Solution whose only Problem is Hidden is in the list of its own Category, which is in the sitemap"
open_page "/soluciones?categoria=economia"
[[ "$(solution_cards)" == 1 ]] || fail "${E2E_PAGE} does not list Solution 1 alone"
[[ "${E2E_BODY}" != *'<meta name="robots"'* ]] || fail "${E2E_PAGE} is not indexable"
request GET /sitemap.xml
expect_page "<loc>${site_origin}/soluciones?categoria=economia</loc>" "address of the list of Solutions of Economía y empleo"
pass

# The address the link that reads $1 leads to, in what is left of the page fetched last.
href_of() {
    sed -n "s#.*<a href=\"\([^\"]*\)\">$1</a>.*#\1#p" <<<"${E2E_BODY}"
}

# The seed's 2, 4 and 14 carry "mapas"; 2 is under "Movilidad y transporte" alone.
check "following a Category or a Tag on a Solution's card lands on the list of Solutions narrowed by it"
open_page /soluciones
look_within_solution_card /soluciones/2-buses-en-vivo "Buses en vivo"
category_link="$(href_of "Movilidad y transporte")" tag_link="$(href_of "mapas")"
open_page "${category_link}"
[[ "${E2E_PAGE}" == "/soluciones?categoria=movilidad" ]] || fail "the card's Category opened ${E2E_PAGE}"
expect_solutions_listed "2 3 4 11 14 22"
open_page "${tag_link}"
[[ "${E2E_PAGE}" == "/soluciones?etiqueta=mapas" ]] || fail "the card's Tag opened ${E2E_PAGE}"
expect_solutions_listed "2 4 14"
pass

check "a Tag narrows the list of Solutions in any spelling, says so with \"Quitar\", and is noindex and out of the sitemap"
open_page "/soluciones?etiqueta=mapas"
expect_page '<title>Etiqueta «mapas» · Soluciones | Problem Repository</title>' 'title "Etiqueta «mapas» · Soluciones"'
expect_page '<h1>Soluciones</h1><p>Lo que la comunidad propone para sus Problemas.</p><p class="list-narrowed-by">Con la etiqueta «mapas». <a href="/soluciones">Quitar</a></p>' 'line "Con la etiqueta «mapas»." with "Quitar" leading to /soluciones'
expect_page "${NOINDEX}" 'noindex, follow'
expect_solution_category_row "&etiqueta=mapas" "" "/soluciones?etiqueta=mapas"
open_page "/soluciones?etiqueta=SIN+conexion&pagina=1"
expect_page '<p class="list-narrowed-by">Con la etiqueta «sin conexión». <a href="/soluciones">Quitar</a></p>' 'the Tag in its display form'
expect_page "${NOINDEX}" 'noindex, follow'
[[ "$(canonical)" == "${site_origin}/soluciones?etiqueta=sin+conexi%C3%B3n" ]] ||
    fail "${E2E_PAGE}'s canonical link is \"$(canonical)\""
expect_solutions_listed "1 8"
request GET /sitemap.xml
[[ "${E2E_STATUS}" == 200 ]] || fail "/sitemap.xml answered ${E2E_STATUS}"
[[ "${E2E_BODY}" != *etiqueta* ]] || fail "/sitemap.xml lists a Tag's list"
pass

# Of the four sample Solutions under "Salud", 4 and 14 carry "mapas"; 2 carries it under another.
check "a Category and a Tag combine on the list of Solutions, and \"Quitar\" keeps the Category"
open_page "/soluciones?categoria=salud&etiqueta=Mapas"
expect_page '<title>Salud · Soluciones | Problem Repository</title>' 'title "Salud · Soluciones"'
expect_page '<h1>Salud</h1><p class="list-narrowed-by">Con la etiqueta «mapas». <a href="/soluciones?categoria=salud">Quitar</a></p>' 'heading "Salud" and the line of the Tag with "Quitar" keeping the Category'
expect_page "${NOINDEX}" 'noindex, follow'
[[ "$(canonical)" == "${site_origin}/soluciones?categoria=salud&amp;etiqueta=mapas" ]] ||
    fail "${E2E_PAGE}'s canonical link is \"$(canonical)\""
expect_solution_category_row "&etiqueta=mapas" salud "/soluciones?etiqueta=mapas"
expect_solutions_listed "4 14"
pass

# The seed's Votes: 4 has 3; 12 and 2 have 2; 20, 15, 8 and 1 have 1; the rest none. The run posts
# its own Solution, which has none, further on.
check "the list of Solutions orders by Votes, equal counts newest first, the order kept by the row and the page links and dropped by the canonical"
open_page /soluciones
expect_page '<a aria-current="page" href="/soluciones">Más recientes</a>' '"Más recientes" marked current'
expect_page '<a href="/soluciones?orden=votos">Más votadas</a>' '"Más votadas" unmarked'
open_page "/soluciones?orden=votos"
[[ "$(solution_cards | head -n 8 | paste -sd ' ' -)" == "4 12 2 20 15 8 1 22" ]] ||
    fail "${E2E_PAGE} lists the Solutions $(solution_cards | paste -sd ' ' -)"
expect_page '<a href="/soluciones">Más recientes</a>' '"Más recientes" unmarked'
expect_page '<a aria-current="page" href="/soluciones?orden=votos">Más votadas</a>' '"Más votadas" marked current'
expect_page '<a class="page-links-next" href="/soluciones?orden=votos&amp;pagina=2">' '"Siguiente" keeping orden=votos'
expect_solution_category_row "&orden=votos" "" "/soluciones?orden=votos"
[[ "$(canonical)" == "${site_origin}/soluciones" ]] || fail "${E2E_PAGE}'s canonical link is \"$(canonical)\""
open_page "/soluciones?orden=votos&pagina=2"
expect_page '<a class="page-links-previous" href="/soluciones?orden=votos">' '"Anterior" keeping orden=votos'
expect_page '<a href="/soluciones">Más recientes</a>' '"Más recientes" linking to the first page'
open_page "/soluciones?orden=otra"
expect_page '<a aria-current="page" href="/soluciones">Más recientes</a>' '"Más recientes" marked current for an unknown order'
pass

check "a Category and a Tag narrow the list of Solutions ordered by Votes, and \"Quitar\" and the order links keep the rest"
open_page "/soluciones?categoria=movilidad&etiqueta=mapas"
[[ "$(solution_cards | paste -sd ' ' -)" == "14 4 2" ]] || fail "${E2E_PAGE} lists the Solutions $(solution_cards | paste -sd ' ' -)"
expect_page '<a href="/soluciones?categoria=movilidad&amp;etiqueta=mapas&amp;orden=votos">Más votadas</a>' '"Más votadas" keeping both'
open_page "/soluciones?categoria=movilidad&etiqueta=mapas&orden=votos"
[[ "$(solution_cards | paste -sd ' ' -)" == "4 2 14" ]] || fail "${E2E_PAGE} lists the Solutions $(solution_cards | paste -sd ' ' -)"
expect_page '<h1>Movilidad y transporte</h1><p class="list-narrowed-by">Con la etiqueta «mapas». <a href="/soluciones?categoria=movilidad&amp;orden=votos">Quitar</a></p>' '"Quitar" keeping the Category and the order'
expect_solution_category_row "&etiqueta=mapas&orden=votos" movilidad "/soluciones?etiqueta=mapas&orden=votos"
[[ "$(canonical)" == "${site_origin}/soluciones?categoria=movilidad&amp;etiqueta=mapas" ]] ||
    fail "${E2E_PAGE}'s canonical link is \"$(canonical)\""
pass

# No sample Solution is filed under "Otro", though a Problem is, the 12.
check "a Category with no Solution, or none with the Tag, shows the empty sentence, noindex and out of the sitemap"
open_page "/soluciones?categoria=basura&etiqueta=mapas"
expect_page '<h2 id="empty-state-title">Todavía no hay Soluciones en esta categoría.</h2></section>' 'sentence "Todavía no hay Soluciones en esta categoría."'
expect_page "${NOINDEX}" 'noindex, follow'
expect_solution_category_row "&etiqueta=mapas" basura "/soluciones?etiqueta=mapas"
open_page "/soluciones?categoria=otro"
expect_page '<h1>Otro</h1>' 'heading "Otro"'
expect_page '<h2 id="empty-state-title">Todavía no hay Soluciones en esta categoría.</h2></section>' 'sentence "Todavía no hay Soluciones en esta categoría."'
expect_page "${NOINDEX}" 'noindex, follow'
[[ "$(canonical)" == "${site_origin}/soluciones?categoria=otro" ]] ||
    fail "${E2E_PAGE}'s canonical link is \"$(canonical)\""
expect_solution_category_row "" otro /soluciones
request GET /sitemap.xml
[[ "${E2E_BODY}" != *'/soluciones?categoria=otro<'* ]] ||
    fail "/sitemap.xml lists an empty list of Solutions"
pass

# The seed: "fotos" only on the Hidden 6, "huecos" merged away, "groseria" refused, and "seguridad vial" on
# Problems alone.
check "an unknown Category, a Tag no visible Solution carries, a parameter twice or empty, and a pagina that names no page of the list of Solutions show the 404 page"
for page in "/soluciones?categoria=nada" "/soluciones?categoria=" "/soluciones?categoria=movilidad&categoria=salud" \
    "/soluciones?pagina=0" "/soluciones?pagina=abc" "/soluciones?pagina=3" "/soluciones?categoria=movilidad&pagina=2" \
    "/soluciones?categoria=otro&pagina=2" "/soluciones?etiqueta=fotos" "/soluciones?etiqueta=huecos" \
    "/soluciones?etiqueta=groseria" "/soluciones?etiqueta=seguridad+vial" "/soluciones?etiqueta=nunca-${run}" \
    "/soluciones?categoria=movilidad&etiqueta=nunca-${run}" "/soluciones?etiqueta=" \
    "/soluciones?etiqueta=mapas&etiqueta=buses" "/soluciones?etiqueta=mapas&pagina=2"; do
    request GET "${page}"
    [[ "${E2E_STATUS}" == 404 ]] || fail "${page} answered ${E2E_STATUS}, not 404"
    [[ "${E2E_BODY}" == *'<title>No encontramos esta página | Problem Repository</title>'* ]] ||
        fail "${page} is not the site's 404 page"
done
pass

OWN_NOTICE='<p>Esta es tu página pública. <a href="/perfil">Tu perfil</a></p>'
OWN_HIDDEN='<p>Las publicaciones marcadas «Oculto» solo las ves tú.</p>'

check "the Username on a card of the list and on a Problem's page links to its poster's Public page"
open_page /problemas
look_within "${CARD[@]}"
expect_page "<a href=\"${public_page}\">${username}</a>" "Username linking to ${public_page}"
open_page "${problem}"
expect_page "<a href=\"${public_page}\">${username}</a>" "Username linking to ${public_page}"
pass

check "a Public page lists its Member's Problem with no Categories, and its count, is noindex, and shows its own Member the notice"
open_page "${public_page}"
[[ "${E2E_PAGE}" == "${public_page}" ]] || fail "${public_page} redirected to ${E2E_PAGE}"
expect_page "<h1>${username}</h1>" "<h1> with the Username"
expect_public_page_counts "${public_page}" 1 0 problems
expect_page '<meta name="robots" content="noindex, follow"/>' 'noindex, follow'
expect_page "${OWN_NOTICE}" "notice to its own Member"
[[ "${E2E_BODY}" != *"${OWN_HIDDEN}"* ]] || fail "${public_page} explains the mark \"Oculto\" with nothing Hidden"
look_within "${CARD[@]}"
expect_page ">${title}</a>" "title of Problem ${number}"
expect_page "<a href=\"${public_page}\">${username}</a>" "Username linking to the page it is on"
[[ "${E2E_BODY}" != *'category-links'* ]] || fail "the card of Problem ${number} on ${public_page} shows its Categories"
pass

check "the list of Solutions of a Member who posted a Problem alone says they proposed none, in the second person to its own Member"
open_page "${public_page}/soluciones"
expect_public_page_counts "${public_page}" 1 0 solutions
expect_page "${OWN_NOTICE}" "notice to its own Member"
expect_empty_list "Todavía no has propuesto ninguna Solución."
[[ "${E2E_BODY}" != *'href="/publicar">Publicar un Problema</a></p></div>'* ]] || fail "${E2E_PAGE} offers to post a Problem under its empty list"
put_session_aside
open_page "${public_page}/soluciones"
[[ "${E2E_BODY}" != *"${OWN_NOTICE}"* ]] || fail "${E2E_PAGE} shows nobody the notice to its own Member"
expect_empty_list "Todavía no ha propuesto ninguna Solución."
take_session_back
pass

# "Lo que publicaste" on /perfil and the paragraph of the leave confirmation, each counting the
# Problems and the Solutions still on the site of the Member logged in, Hidden ones included, as
# their own Public page does.
POSTS_STAY='<li>Lo que hayas publicado se queda en el sitio, con sus fotos, sin tu nombre.</li>'
POSTS_TO_REMOVE='<li>Lo que publicaste seguirá en el sitio, con sus fotos, sin tu nombre, y ya no podrás editarlo ni eliminarlo. Si quieres eliminar algo, o una de sus fotos, hazlo antes de dejar el sitio. '
# What /perfil and the leave confirmation say leaving does to the Avatar, and what /perfil says it
# does to the Images on what the Member posted and to their Comments, whether or not they have any.
LEAVE_SECTION='<p>Puedes dejar de ser Miembro cuando quieras. Borramos tus datos en el momento y tu foto de perfil se borra. Lo que publicaste, con sus fotos, y tus comentarios se quedan en el sitio, sin tu nombre. Al irte puedes pedir que borremos todos tus comentarios.</p>'
AVATAR_ERASED='<li>Tu foto de perfil se borra.</li>'

# The leave confirmation counts what the Member logged in posted, $2 such as "1 problema" and $3
# such as "0 soluciones", each a link to its list on their Public page at $1.
expect_leaving_counts() {
    open_page /perfil/dejar
    [[ "${E2E_PAGE}" == /perfil/dejar ]] || fail "/perfil/dejar led to ${E2E_PAGE}"
    expect_page "${AVATAR_ERASED}" 'consequence "Tu foto de perfil se borra."'
    expect_page "${POSTS_TO_REMOVE}Publicaste <a href=\"$1\">$2</a> y <a href=\"$1/soluciones\">$3</a>.</li>" "paragraph with \"Publicaste $2 y $3.\", each a link"
    [[ "${E2E_BODY}" != *"${POSTS_STAY}"* ]] || fail "/perfil/dejar still says only that what was posted stays"
}

# /perfil and the leave confirmation both count what the Member logged in posted, with the
# arguments of expect_leaving_counts.
expect_profile_and_leaving_counts() {
    open_page /perfil
    expect_page '<h2>Lo que publicaste</h2>' 'section "Lo que publicaste"'
    expect_page "<p><a href=\"$1\">$2</a> y <a href=\"$1/soluciones\">$3</a>.</p>" "\"$2 y $3.\", each a link"
    expect_page '<p class="form-hint">Para editar o eliminar algo, ábrelo desde tu página pública.</p>' 'line about where to edit or remove'
    expect_page "${LEAVE_SECTION}" 'section "Dejar el sitio" saying the Avatar is erased and the Images and the Comments stay'
    expect_leaving_counts "$@"
}

# /perfil says the Member logged in posted nothing, with a link to their Public page at $1, and
# the leave confirmation is as it was before any Problem could be removed.
expect_nothing_counted() {
    open_page /perfil
    expect_page '<h2>Lo que publicaste</h2>' 'section "Lo que publicaste"'
    expect_page '<p>Todavía no has publicado nada.</p>' 'sentence "Todavía no has publicado nada."'
    expect_page "<a href=\"$1\">Ver mi página pública</a>" "\"Ver mi página pública\" linking to $1"
    expect_page "${LEAVE_SECTION}" 'section "Dejar el sitio" saying the Avatar is erased and the Images and the Comments stay'
    open_page /perfil/dejar
    expect_page "${AVATAR_ERASED}" 'consequence "Tu foto de perfil se borra."'
    expect_page "${POSTS_STAY}" 'consequence "Lo que hayas publicado se queda en el sitio, con sus fotos, sin tu nombre."'
    [[ "${E2E_BODY}" != *"${POSTS_TO_REMOVE}"* ]] || fail "/perfil/dejar tells a Member who has nothing on the site to remove it"
}

check "/perfil and the leave confirmation count the one Problem its Member posted and no Solution, each count a link"
expect_profile_and_leaving_counts "${public_page}" "1 problema" "0 soluciones"
pass

check "another spelling of the Username answers 308 to the Public page, and no Member's address answers 404"
request GET "/miembros/${username^^}"
[[ "${E2E_STATUS}" == 308 && "$(location_path "${E2E_LOCATION}")" == "${public_page}" ]] ||
    fail "/miembros/${username^^} answered ${E2E_STATUS} to ${E2E_LOCATION}, not 308 to ${public_page}"
for page in /miembros "/miembros/nadie-${run}" "${public_page}?pagina=2" "${public_page}?pagina=0" "${public_page}?pagina=uno"; do
    request GET "${page}"
    [[ "${E2E_STATUS}" == 404 ]] || fail "${page} answered ${E2E_STATUS}, not 404"
done
pass

# The line under a Problem's description that holds "Reportar este Problema", and "Editar" and
# "Eliminar" for its poster, as `look_within` takes it.
ACTIONS=('<p class="post-actions">' '</p>' "line of links under the description")

# The page fetched last, a Problem's page, shows no "Editar".
expect_no_edit_link() {
    [[ "${E2E_BODY}" != *'>Editar</a>'* ]] || fail "${E2E_PAGE} shows \"Editar\" to $1"
}

# The page fetched last, a Problem's page, shows no "Eliminar".
expect_no_removal_link() {
    [[ "${E2E_BODY}" != *'>Eliminar</a>'* ]] || fail "${E2E_PAGE} shows \"Eliminar\" to $1"
}

check "a Member follows \"Editar\" from a Problem they posted, saves a new title and lands on its new address"
open_page "${problem}"
look_within "${ACTIONS[@]}"
[[ "${E2E_BODY}" =~ \<a\ href=\"([^\"]*)\"\>Editar\</a\> ]] || fail "${problem} shows its poster no \"Editar\""
edit_page="${BASH_REMATCH[1]}"
[[ "${edit_page}" == "${problem}/editar" ]] || fail "\"Editar\" leads to ${edit_page}, not ${problem}/editar"
open_page "${edit_page}"
expect_page '<h1>Editar tu Problema</h1>' 'heading "Editar tu Problema"'
expect_page '<meta name="robots" content="noindex, nofollow"/>' 'noindex'
read_form title
expect_field title "${title}"
expect_field description "Una prueba automática del sitio: publica un problema desde el formulario."
expect_field place "Quito"
expect_page '>Guardar cambios</button>' 'button "Guardar cambios"'
edited_title="Prueba editada ${run}"
fill title "${edited_title}"
press
expect_location "^/problemas/${number}-prueba-editada-${run}\\?aviso=editado$"
edited="${E2E_LOCATION%%\?*}"
follow
[[ "${E2E_PAGE}" == "${edited}?aviso=editado" ]] || fail "the edited Problem's address redirected to ${E2E_PAGE}"
# Each text as rendered markup: the page also carries every message of the site, as text, for
# the client.
expect_page 'role="status">Tus cambios fueron guardados.</p>' 'notice "Tus cambios fueron guardados."'
expect_page "<h1>${edited_title}</h1>" "<h1> with the edited title"
expect_page 'Editado el <time dateTime="' 'mark "Editado el" with its date'
[[ "${E2E_BODY}" =~ \<link\ rel=\"canonical\"\ href=\"([^\"]*)\" && "${BASH_REMATCH[1]}" == *"${edited}" ]] ||
    fail "${E2E_PAGE}'s canonical link is not ${edited}, with no outcome code"
request GET "${problem}"
[[ "${E2E_STATUS}" == 308 && "$(location_path "${E2E_LOCATION}")" == "${edited}" ]] ||
    fail "the old address ${problem} answered ${E2E_STATUS} to ${E2E_LOCATION}, not 308 to ${edited}"
problem="${edited}"
edit_page="${problem}/editar"
pass

check "the edit form opens with the Problem's Categories ticked and its Tags in the field, and saves a change of one"
open_page "${edit_page}"
read_form title
[[ "$(boxes category ticked)" == "movilidad espacio-publico" ]] ||
    fail "${edit_page} opens with \"$(boxes category ticked)\" ticked, not movilidad and espacio-publico"
expect_field tags "buses, ${TAG}"
untick category espacio-publico
tick category seguridad
press
expect_location "^${problem}\\?aviso=editado$"
follow
expect_page 'role="status">Tus cambios fueron guardados.</p>' 'notice "Tus cambios fueron guardados."'
read_problem "${number}"
expect_filed_under "movilidad seguridad" "\"buses\",\"${TAG}\""
pass

check "the edit page shows one generic line at its top for a posting cap, which never refuses an edit"
expect_unknown_refusal "${edit_page}?error=limite-diario&horas=3"
read_form title
pass

# The file of the Image the run adds: one of the seed's sample files, drawn for the repository.
IMAGE_FILE="$(dirname "${BASH_SOURCE[0]}")/../backend/seeds/pictures/tall-bus-stop.jpg"
IMAGE_PATH='/api/v1/images/[0-9a-f]{32}/1600\.jpg'
IMAGE_DESCRIPTION="Una parada de bus alta, de la prueba ${run}"

# The picture fetched last, an Image or an Avatar, answered 200 as a JPEG the browser may not
# sniff and must revalidate.
expect_served_picture() {
    [[ "${E2E_STATUS}" == 200 ]] || fail "$1 answered ${E2E_STATUS}, not 200"
    grep -qxF 'content-type: image/jpeg' <<<"${E2E_HEADERS}" || fail "$1 is not served as image/jpeg"
    grep -qxF 'x-content-type-options: nosniff' <<<"${E2E_HEADERS}" || fail "$1 is not served with nosniff"
    grep -qE '^cache-control: .*no-cache' <<<"${E2E_HEADERS}" || fail "$1 is not served with no-cache"
}

# The Problem's page shows its poster the link named $1 to the form that adds an Image, between
# "Editar" and "Eliminar" on the line under the description; sets image_form to where it leads.
expect_image_link() {
    image_form="${problem}/foto"
    open_page "${problem}"
    look_within "${ACTIONS[@]}"
    expect_page "<a href=\"${problem}/editar\">Editar</a><a href=\"${image_form}\">$1</a><a href=\"${problem}/eliminar\">Eliminar</a>" \
        "\"$1\" leading to ${image_form} between \"Editar\" and \"Eliminar\""
}

# The page fetched last shows no link to the form that adds an Image, to $1.
expect_no_image_link() {
    [[ "${E2E_BODY}" != *'>Agregar una foto'* ]] || fail "${E2E_PAGE} shows \"Agregar una foto\" to $1"
}

# The page fetched last, a Problem's page, shows no line under an Image, "Foto n de m" nor
# "Eliminar esta foto", to $1.
expect_no_image_line() {
    [[ "${E2E_BODY}" != *'post-image-line'* && "${E2E_BODY}" != *'>Eliminar esta foto</a>'* ]] ||
        fail "${E2E_PAGE} shows \"Eliminar esta foto\" to $1"
}

# Opens the form that adds an Image and reads it, with its file attached as $1 of type $2.
read_image_form() {
    open_page "${image_form}"
    [[ "${E2E_PAGE}" == "${image_form}" ]] || fail "${image_form} sent its poster to ${E2E_PAGE}"
    read_form file
    attach file "$1" "$2"
}

check "its poster follows \"Agregar una foto\" from the Problem's page to a form that posts a multipart body, the description first"
expect_image_link "Agregar una foto"
open_page "${image_form}"
expect_page '<h1>Agregar una foto</h1>' 'heading "Agregar una foto"'
expect_page "<p>A «${edited_title}». Tiene 0 de 3.</p>" "line \"A «${edited_title}». Tiene 0 de 3.\""
expect_page '<meta name="robots" content="noindex, nofollow"/>' 'noindex'
expect_page "<a href=\"${problem}\">← Volver al Problema</a>" "\"← Volver al Problema\" leading to ${problem}"
expect_page "<a href=\"${problem}\">Cancelar</a>" "\"Cancelar\" leading to ${problem}"
expect_page '<p class="image-guidance">No subas fotos donde se reconozca a personas, se lean placas o documentos, o aparezcan menores de edad.</p>' 'guidance on what not to upload'
expect_page '>Subir la foto</button>' 'button "Subir la foto"'
read_form file
[[ "${E2E_FORM_ACTION}" == "/api/v1/problems/${number}/images" && "${E2E_FORM_METHOD}" == post && "${E2E_FORM_ENCODING}" == multipart ]] ||
    fail "the form on ${image_form} sends ${E2E_FORM_METHOD} ${E2E_FORM_ENCODING} to ${E2E_FORM_ACTION}"
[[ "${E2E_FORM_NAMES[*]}" == "description file" ]] || fail "the form on ${image_form} has the fields ${E2E_FORM_NAMES[*]}, not description then file"
[[ "${E2E_BODY}" =~ \<input[^\>]*name=\"description\"[^\>]*\> && "$(attribute "${BASH_REMATCH[0]}" maxLength)" == 200 ]] ||
    fail "the description on ${image_form} has no maxlength of 200"
[[ "${E2E_BODY}" =~ \<input[^\>]*name=\"file\"[^\>]*\> && "$(attribute "${BASH_REMATCH[0]}" accept)" == "image/jpeg,image/png,image/webp" ]] ||
    fail "the file field on ${image_form} does not accept JPEG, PNG and WebP"
pass

check "the sitemap lists no form that adds an Image"
request GET /sitemap.xml
[[ "${E2E_STATUS}" == 200 ]] || fail "/sitemap.xml answered ${E2E_STATUS}"
[[ "${E2E_BODY}" != *'/foto<'* ]] || fail "/sitemap.xml lists a form that adds an Image"
pass

# A file refused by its reason comes back to the form with the sentence above the file field.
expect_refused() {
    local code="$1" sentence="$2"
    expect_location "^${image_form}\\?error=${code}\$"
    follow
    local before_file="${E2E_BODY%%name=\"file\"*}"
    [[ "${before_file}" == *"<p id=\"image-file-error\" class=\"form-error\" role=\"alert\">${sentence}</p>"* &&
        "${before_file}" == *'name="description"'* ]] ||
        fail "${E2E_PAGE} shows no \"${sentence}\" above the file field"
}

check "a text file comes back to the form with the sentence that it is no image the site reads"
printf 'Esto no es una foto.\n' >"${E2E_TMP}/not-a-picture.txt"
read_image_form "${E2E_TMP}/not-a-picture.txt" text/plain
fill description "${IMAGE_DESCRIPTION}"
press
expect_refused ilegible "No pudimos leer esa imagen. Usa JPG, PNG o WebP."
pass

check "a file over 8 MB comes back to the form with the sentence that it is too heavy"
head -c $((9 * 1000 * 1000)) /dev/zero >"${E2E_TMP}/heavy.jpg"
read_image_form "${E2E_TMP}/heavy.jpg" image/jpeg
press
expect_refused pesada "La foto pesa más de 8 MB."
pass

# The form that adds an Image shows one generic line for an unknown error, and none for a cap, which
# it shows from the post's read, here with none reached.
expect_image_form_refusals() {
    expect_unknown_refusal "${image_form}?error=no-existe"
    local query
    for query in error=limite-sitio 'error=limite-primer-dia&horas=3' 'error=limite-diario&horas=24'; do
        open_page "${image_form}?${query}"
        [[ "${E2E_BODY%%</footer>*}" != *'role="alert"'* ]] || fail "${image_form}?${query} shows a refusal"
        read_form file
    done
}

check "the form that adds an Image shows one generic line at its top for an unknown error, and none for a cap shown from the Problem's read"
expect_image_form_refusals
pass

check "its poster attaches a JPEG with a description, presses \"Subir la foto\" and lands on the Problem, which shows the Image"
read_image_form "${IMAGE_FILE}" image/jpeg
fill description "${IMAGE_DESCRIPTION}"
press
expect_location "^${problem}\\?aviso=foto-agregada\$"
follow
expect_page 'role="status">La foto fue agregada.</p>' 'notice "La foto fue agregada."'
images_on="${E2E_BODY#*<div class=\"post-images\">}"
[[ "${images_on}" != "${E2E_BODY}" ]] || fail "${problem} shows no Images"
before_images="${E2E_BODY%%<div class=\"post-images\">*}"
[[ "${before_images}" == *'class="problem-meta"'* && "${before_images}" != *'<p>Una prueba automática'* &&
    "${images_on}" == *'<p>Una prueba automática'* ]] ||
    fail "${problem}'s Images are not between its meta line and its description"
# Its poster reads the line under it, "Foto 1 de 1" and "Eliminar esta foto".
[[ "${images_on}" =~ ^\<div\ class=\"post-image\"\>\<a\ href=\"(${IMAGE_PATH})\"\>\<img\ src=\"([^\"]*)\"([^>]*)\>\</a\>\<p\ class=\"post-image-line\"\>\<span\>Foto\ 1\ de\ 1\</span\>\<a\ href=\"([^\"]*)\"\>Eliminar\ esta\ foto\</a\>\</p\>\</div\>\</div\> ]] ||
    fail "${problem}'s one Image is no <img> inside a link to its 1600 px file, with \"Foto 1 de 1\" and \"Eliminar esta foto\" under it"
image="${BASH_REMATCH[1]}"
image_tag="${BASH_REMATCH[3]}"
[[ "${BASH_REMATCH[2]}" == "${image}" ]] || fail "${problem}'s <img> shows ${BASH_REMATCH[2]}, not ${image}"
image_key="${image#/api/v1/images/}"
image_key="${image_key%%/*}"
image_deletion="${image_form}/${image_key}/eliminar"
[[ "${BASH_REMATCH[4]}" == "${image_deletion}" ]] ||
    fail "${problem}'s \"Eliminar esta foto\" leads to ${BASH_REMATCH[4]}, not ${image_deletion}"
[[ "$(attribute "${image_tag}" alt)" == "${IMAGE_DESCRIPTION}" ]] ||
    fail "${problem}'s <img> has the alt \"$(attribute "${image_tag}" alt)\", not its description"
[[ "$(attribute "${image_tag}" width)" == 600 && "$(attribute "${image_tag}" height)" == 900 ]] ||
    fail "${problem}'s <img> is not 600 by 900"
expect_page "<meta property=\"og:image\" content=\"${E2E_URL}${image}\"/>" "Open Graph image at ${E2E_URL}${image}"
fetch_picture "${image}"
expect_served_picture "${image}"
pass

check "the list, a search and the Public page hold no Image of the Problem"
for page in /problemas "/buscar?q=${run}" "${public_page}"; do
    open_page "${page}"
    [[ "${E2E_BODY}" == *"${card}"* ]] || fail "${page} does not list Problem ${number}"
    [[ "${E2E_BODY}" != *"${image}"* ]] || fail "${page} shows the Image ${image}"
done
pass

check "with one Image, the link says \"Agregar una foto (1 de 3)\", and the form counts it"
expect_image_link "Agregar una foto (1 de 3)"
open_page "${image_form}"
expect_page "<p>A «${edited_title}». Tiene 1 de 3.</p>" "line \"A «${edited_title}». Tiene 1 de 3.\""
pass

THREE='<p class="form-status" role="status">Este Problema ya tiene 3 fotos. Para agregar otra, elimina una primero.</p>'

check "with three Images the Problem's page has no link to the form, which says so in place of the form"
for _ in 2 3; do
    read_image_form "${IMAGE_FILE}" image/jpeg
    press
    expect_location "^${problem}\\?aviso=foto-agregada\$"
done
follow
count="$(grep -o '<img src="/api/v1/images/' <<<"${E2E_BODY}" | wc -l)"
[[ "${count}" -eq 3 ]] || fail "${problem} shows ${count} Images, not 3"
# With no description, the page gives the Image its own alt text, which names the Problem.
expect_page "alt=\"Foto del Problema: ${edited_title}\"" "alt \"Foto del Problema: ${edited_title}\" of an Image with no description"
look_within "${ACTIONS[@]}"
expect_no_image_link "its poster at three Images"
open_page "${image_form}"
expect_page "<p>A «${edited_title}». Tiene 3 de 3.</p>" "line \"A «${edited_title}». Tiene 3 de 3.\""
expect_page "${THREE}" "sentence that the Problem holds three Images"
[[ "${E2E_BODY}" != *'name="file"'* ]] || fail "${image_form} shows the form at three Images"
pass

check "its poster reads \"Foto n de 3\" and \"Eliminar esta foto\" under each of the three Images"
open_page "${problem}"
lines="$(grep -oE '<p class="post-image-line"><span>Foto [0-9] de [0-9]</span><a href="[^"]*">Eliminar esta foto</a></p>' <<<"${E2E_BODY}")" || true
for n in 1 2 3; do
    grep -qF "<span>Foto ${n} de 3</span>" <<<"${lines}" || fail "${problem} shows no \"Foto ${n} de 3\" with \"Eliminar esta foto\" under an Image"
done
[[ "$(wc -l <<<"${lines}")" -eq 3 ]] || fail "${problem} shows its poster $(wc -l <<<"${lines}") lines under its three Images, not 3"
# The last Image is the one deleted; the first, ${image}, stays for the checks that follow.
[[ "$(tail -n 1 <<<"${lines}")" =~ href=\"(${image_form}/([0-9a-f]{32})/eliminar)\" ]] ||
    fail "the third Image's \"Eliminar esta foto\" on ${problem} leads to no confirmation page of an Image"
deletion_page="${BASH_REMATCH[1]}"
deleted_key="${BASH_REMATCH[2]}"
deleted_image="/api/v1/images/${deleted_key}/1600.jpg"
[[ "${deleted_image}" != "${image}" ]] || fail "the third Image on ${problem} is the first"
pass

check "following \"Eliminar esta foto\" opens a page that shows the Image small and asks once, out of the sitemap"
open_page "${deletion_page}"
[[ "${E2E_PAGE}" == "${deletion_page}" ]] || fail "${deletion_page} sent its poster to ${E2E_PAGE}"
expect_page '<h1>Eliminar una foto</h1>' 'heading "Eliminar una foto"'
expect_page "<p>¿Eliminar esta foto de «${edited_title}»? No se puede deshacer.</p>" "question \"¿Eliminar esta foto de «${edited_title}»? No se puede deshacer.\""
expect_page "<img class=\"image-to-delete\" src=\"/api/v1/images/${deleted_key}/400.jpg\"" "<img> of the Image's 400 px file"
expect_page '<meta name="robots" content="noindex, nofollow"/>' 'robots meta "noindex, nofollow"'
expect_page '>Sí, eliminar</button>' 'button "Sí, eliminar"'
expect_page "<a href=\"${problem}\">Cancelar</a>" "\"Cancelar\" leading back to ${problem}"
request GET /sitemap.xml
[[ "${E2E_STATUS}" == 200 ]] || fail "/sitemap.xml answered ${E2E_STATUS}"
[[ "${E2E_BODY}" != *'/foto/'* ]] || fail "/sitemap.xml lists a confirmation page of an Image"
pass

check "its poster presses \"Sí, eliminar\" and lands on the Problem, which no longer shows the Image, whose address answers 404"
open_page "${deletion_page}"
look_within "<form class=\"form\" action=\"/api/v1/problems/${number}/images/" '</form>' "confirmation form"
read_form
[[ "${E2E_FORM_ACTION}" == "/api/v1/problems/${number}/images/${deleted_key}/delete" && "${E2E_FORM_METHOD}" == post ]] ||
    fail "the form on ${deletion_page} sends ${E2E_FORM_METHOD} to ${E2E_FORM_ACTION}"
press
expect_location "^${problem}\\?aviso=foto-eliminada\$"
follow
expect_page 'role="status">La foto fue eliminada.</p>' 'notice "La foto fue eliminada."'
[[ "${E2E_BODY}" != *"${deleted_image}"* ]] || fail "${problem} still shows the deleted Image ${deleted_image}"
count="$(grep -o '<img src="/api/v1/images/' <<<"${E2E_BODY}" | wc -l)"
[[ "${count}" -eq 2 ]] || fail "${problem} shows ${count} Images, not 2"
expect_page '<span>Foto 2 de 2</span>' '"Foto 2 de 2"'
expect_page "<a href=\"${image}\"><img src=\"${image}\"" "<img> of ${image}, which stays"
expect_image_link "Agregar una foto (2 de 3)"
fetch_picture "${deleted_image}"
[[ "${E2E_STATUS}" == 404 ]] || fail "${deleted_image}, deleted, answered its poster ${E2E_STATUS}, not 404"
pass

check "the confirmation page with a key of no Image of the Problem is the 404 page"
for page in "${deletion_page}" "${image_form}/0123456789abcdef0123456789abcdef/eliminar" "${image_form}/no-es-una-clave/eliminar"; do
    request GET "${page}"
    [[ "${E2E_STATUS}" == 404 ]] || fail "${page} answered its poster ${E2E_STATUS}, not 404"
done
pass

# The file of the Avatar the run sets: the seed's own, drawn for the repository.
AVATAR_FILE="$(dirname "${BASH_SOURCE[0]}")/../backend/seeds/pictures/avatar-sun.jpg"
AVATAR_LABEL='<dt id="avatar-label">Foto de perfil</dt>'
AVATAR_HINT='<p id="avatar-hint" class="profile-hint">Se muestra en tu página pública y junto a tus comentarios. JPG, PNG o WebP, hasta 8 MB; la recortamos en un cuadrado, desde el centro.</p>'
AVATAR_BLOCKED='<p class="profile-hint">Mientras tu cuenta está bloqueada no puedes cambiar tu foto de perfil. Puedes quitarla.</p>'
AVATAR_PER_DAY='<p class="profile-hint">Hoy ya cambiaste tu foto de perfil 3 veces, que es el límite diario. Podrás cambiarla otra vez mañana.</p>'
# The form "Quitar la foto" is in, as `look_within` takes it.
AVATAR_REMOVAL=('<form action="/api/v1/me/avatar/remove" method="post">' '</form>' 'form "Quitar la foto"')

# Opens /perfil and reads the form that sets the Avatar, with the file $1 of type $2 attached.
read_avatar_form() {
    open_page /perfil
    read_form file
    attach file "$1" "$2"
}

# Presses "Quitar la foto" on /perfil and lands back there; the Avatar at ${avatar} then answers
# 404.
remove_avatar() {
    open_page /perfil
    look_within "${AVATAR_REMOVAL[@]}"
    read_form
    press
    expect_location '^/perfil$'
    follow
    # Leaves the page just followed in E2E_BODY: fetch_picture reads no body.
    fetch_picture "${avatar}"
    [[ "${E2E_STATUS}" == 404 ]] || fail "${avatar}, removed, answered ${E2E_STATUS}, not 404"
}

# The page fetched last shows no Avatar at all to $1 between its site header and its footer. The
# Member logged in sees their own as the Member menu's control, which expect_member_header checks,
# and its address is also in the page's head, where React preloads the header's picture, and in
# the scripts after the footer that carry what React rendered.
expect_no_avatar() {
    local shown="${E2E_BODY#*</header>}"
    shown="${shown%%</footer>*}"
    [[ "${shown}" != *'<img class="avatar"'* && "${shown}" != *'/api/v1/avatars/'* ]] ||
        fail "${E2E_PAGE} shows $1 an Avatar"
}

# /perfil, fetched last, shows the row "Foto de perfil" of a Member with no Avatar: the file
# control and "Subir la foto", and no "Quitar la foto".
expect_no_avatar_row() {
    expect_page "${AVATAR_LABEL}" 'row "Foto de perfil"'
    expect_page "${AVATAR_HINT}" 'hint of the row "Foto de perfil"'
    expect_page '>Subir la foto</button>' 'button "Subir la foto"'
    [[ "${E2E_BODY}" != *'>Quitar la foto</button>'* ]] || fail "/perfil shows \"Quitar la foto\" with no Avatar"
    expect_no_avatar "a Member with none"
}

check "/perfil shows the row \"Foto de perfil\" after the email with the file control and \"Subir la foto\", posting a multipart body"
open_page /perfil
expect_no_avatar_row
after_email="${E2E_BODY#*<dt>Correo</dt>}"
[[ "${after_email}" == *"${AVATAR_LABEL}"* ]] || fail "/perfil shows the row \"Foto de perfil\" before the email"
read_form file
[[ "${E2E_FORM_ACTION}" == /api/v1/me/avatar && "${E2E_FORM_METHOD}" == post && "${E2E_FORM_ENCODING}" == multipart ]] ||
    fail "the Avatar's form on /perfil sends ${E2E_FORM_METHOD} ${E2E_FORM_ENCODING} to ${E2E_FORM_ACTION}"
[[ "${E2E_FORM_NAMES[*]}" == file ]] || fail "the Avatar's form on /perfil has the fields ${E2E_FORM_NAMES[*]}, not file"
[[ "${E2E_BODY}" =~ \<input[^\>]*name=\"file\"[^\>]*\> && "$(attribute "${BASH_REMATCH[0]}" accept)" == "image/jpeg,image/png,image/webp" ]] ||
    fail "the Avatar's file control on /perfil does not accept JPEG, PNG and WebP"
open_page "${public_page}"
expect_no_avatar "anyone, for a Member with none"
pass

check "a text file comes back to /perfil with its sentence in the row \"Foto de perfil\", above the file control"
printf 'Esto no es una foto.\n' >"${E2E_TMP}/not-an-avatar.txt"
read_avatar_form "${E2E_TMP}/not-an-avatar.txt" text/plain
press
expect_location '^/perfil\?error=ilegible$'
follow
avatar_row="${E2E_BODY#*"${AVATAR_LABEL}"}"
avatar_row="${avatar_row%%name=\"file\"*}"
[[ "${avatar_row}" == *'<p id="avatar-error" class="form-error" role="alert">No pudimos leer esa imagen. Usa JPG, PNG o WebP.</p>'* ]] ||
    fail "/perfil shows no \"No pudimos leer esa imagen.\" in the row \"Foto de perfil\" above the file control"
pass

check "/perfil shows one generic line at its top for an unknown error, none for a block shown from the Member's read, and nothing for an unknown aviso"
expect_unknown_refusal '/perfil?error=no-existe'
for query in error=bloqueado error=limite-sitio 'error=limite-diario&horas=24' aviso=no-existe; do
    open_page "/perfil?${query}"
    shown="${E2E_BODY#*</header>}"
    shown="${shown%%</footer>*}"
    [[ "${shown}" != *'role="alert"'* && "${shown}" != *'role="status"'* ]] || fail "/perfil?${query} shows a refusal or a notice"
done
pass

# Attaches the Avatar's file on /perfil and presses "Subir la foto" or, with one already,
# "Cambiar la foto", named $1; lands on /perfil, which says it was saved and shows the circle and
# "Quitar la foto". Sets avatar to the Avatar's address.
set_avatar() {
    read_avatar_form "${AVATAR_FILE}" image/jpeg
    expect_page ">$1</button>" "button \"$1\""
    press
    expect_location '^/perfil\?aviso=foto-guardada$'
    follow
    expect_page 'role="status">Tu foto de perfil fue guardada.</p>' 'notice "Tu foto de perfil fue guardada."'
    [[ "${E2E_BODY}" =~ \<img\ class=\"avatar\"\ src=\"(/api/v1/avatars/[0-9a-f]{32}\.jpg)\"\ alt=\"([^\"]*)\" ]] ||
        fail "/perfil shows no circle of the Avatar just set"
    avatar="${BASH_REMATCH[1]}"
    [[ "${BASH_REMATCH[2]}" == "${username}" ]] || fail "the Avatar on /perfil has the alt \"${BASH_REMATCH[2]}\", not ${username}"
    expect_page '>Quitar la foto</button>' 'button "Quitar la foto"'
    fetch_picture "${avatar}"
    expect_served_picture "${avatar}"
}

check "a Member attaches a JPEG on /perfil, presses \"Subir la foto\" and comes back to /perfil with the notice, the circle and \"Cambiar la foto\""
set_avatar "Subir la foto"
expect_page '>Cambiar la foto</button>' 'button "Cambiar la foto"'
pass

check "the Public page shows the circle at the left of the Username, its alt the Username, to anyone; no Problem page, list or search does"
open_page "${public_page}"
expect_page "<header class=\"page-header public-page-head\"><img class=\"avatar\" src=\"${avatar}\" alt=\"${username}\"" \
    "circle of ${avatar} at the left of the Username, its alt ${username}"
expect_page "alt=\"${username}\" width=\"256\" height=\"256\"/><h1>${username}</h1></header>" \
    "Username right after its circle"
put_session_aside
open_page "${public_page}"
expect_page "<img class=\"avatar\" src=\"${avatar}\" alt=\"${username}\"" "circle of ${avatar} to nobody"
fetch_picture "${avatar}"
expect_served_picture "${avatar} to nobody"
take_session_back
for page in /problemas "/buscar?q=${run}" "${problem}"; do
    open_page "${page}"
    expect_no_avatar "anyone, as it is not ${username}'s Public page"
done
pass

check "the header of another page shows the Member their Avatar as the Member menu's control, and nobody else"
open_page /soluciones
expect_member_header /soluciones "${avatar}"
put_session_aside
open_page /soluciones
expect_logged_out_header /soluciones
[[ "${E2E_BODY}" != *'/api/v1/avatars/'* ]] || fail "${E2E_PAGE} shows nobody an Avatar"
take_session_back
pass

check "\"Cambiar la foto\" replaces the Avatar: the Public page shows the new one, and the old address answers 404"
replaced="${avatar}"
set_avatar "Cambiar la foto"
[[ "${avatar}" != "${replaced}" ]] || fail "the Avatar changed keeps its address ${avatar}"
fetch_picture "${replaced}"
[[ "${E2E_STATUS}" == 404 ]] || fail "${replaced}, replaced, answered ${E2E_STATUS}, not 404"
open_page "${public_page}"
expect_page "<img class=\"avatar\" src=\"${avatar}\"" "circle of the new Avatar ${avatar}"
pass

check "\"Quitar la foto\" removes the Avatar with no confirmation: /perfil and the Public page show no circle, its address answers 404, and the header the letter circle again"
remove_avatar
expect_no_avatar_row
open_page "${public_page}"
expect_no_avatar "anyone, once its Member removed it"
open_page /problemas
expect_member_header /problemas ""
pass

# The third Avatar of the day, a removed one counted, which leaves one for the Blocked Member's
# /perfil below to remove.

check "a third Avatar in a day is set, after which /perfil says the daily cap in place of the file control and keeps \"Quitar la foto\""
set_avatar "Subir la foto"
expect_page "${AVATAR_PER_DAY}" 'sentence that the Avatar was changed 3 times today'
[[ "${E2E_BODY}" != *'name="file"'* ]] || fail "/perfil shows the file control at the daily cap"
pass

check "a Problem's page shows its poster \"Eliminar\" beside \"Editar\""
open_page "${problem}"
look_within "${ACTIONS[@]}"
removal_page="${problem}/eliminar"
expect_page "<a href=\"${edit_page}\">Editar</a>" "\"Editar\" leading to ${edit_page}"
expect_page "<a href=\"${removal_page}\">Eliminar</a>" "\"Eliminar\" leading to ${removal_page}"
pass

check "a press of the edit form left open after the session ended answers 303 to /entrar?destino=problema-${number}"
open_page "${edit_page}"
read_form title
press_without_cookies
expect_location "^/entrar\\?destino=problema-${number}\$"
pass

check "nobody logged in sees neither \"Editar\", \"Agregar una foto\" nor \"Eliminar\" on the Problem, and their addresses lead to login"
put_session_aside
open_page "${problem}"
expect_no_edit_link nobody
expect_no_image_link nobody
expect_no_removal_link nobody
expect_no_image_line nobody
for page in "${edit_page}" "${image_form}" "${image_deletion}" "${removal_page}"; do
    request GET "${page}"
    [[ "${E2E_STATUS}" == 30[78] && "$(location_path "${E2E_LOCATION}")" == "/entrar?destino=problema-${number}" ]] ||
        fail "${page} answered nobody ${E2E_STATUS} to ${E2E_LOCATION}, not a redirect to /entrar?destino=problema-${number}"
done
pass

check "nobody logged in sees the Public page without the notice to its own Member, and its pill links to /entrar?destino=problema-${number}"
open_page "${public_page}"
[[ "${E2E_BODY}" != *"${OWN_NOTICE}"* ]] || fail "${public_page} shows nobody the notice to its own Member"
expect_public_page_counts "${public_page}" 1 0 problems
look_within "${CARD[@]}"
every_pill_links_to "/entrar?destino=problema-${number}"
pass

check "another Member logs in through the block \"Proponer una Solución\" and lands back on it, with the field"
open_page "${problem}"
look_within "${PROPOSING[@]}"
[[ "${E2E_BODY}" =~ \<a\ href=\"([^\"]*)\"\>Entra\ para\ proponer\ una\ Solución\</a\> ]] ||
    fail "${problem} shows nobody no link \"Entra para proponer una Solución\""
log_in_new_member "${other_email}" "${other_username}" "${BASH_REMATCH[1]}"
[[ "${E2E_PAGE}" == "${problem}#proponer" ]] || fail "logging in from the block landed on ${E2E_PAGE}, not on ${problem}#proponer"
look_within "${PROPOSING[@]}"
expect_page 'Pega la dirección de su repositorio en GitHub, GitLab.com o Codeberg.' 'hint of the field'
read_form repository
expect_field repository ""
pass

# Pastes the address $2 in the block on the Problem's page at $1 and presses "Continuar".
propose() {
    open_page "$1"
    read_form repository
    fill repository "$2"
    press
}

# Pastes the address $2 in the block on the Problem's page at $1, which comes back to the block
# with the code $3 and says $4, as written in the HTML, above the field, left empty.
expect_proposal_refused() {
    propose "$1" "$2"
    expect_location "^$1\\?error=$3#proponer\$"
    follow
    look_within "${PROPOSING[@]}"
    look_within '<form' '</form>' "form of the block"
    read_form repository
    expect_field repository ""
    E2E_BODY="${E2E_BODY%%<input*}"
    expect_page "role=\"alert\">$4</p>" "sentence \"$4\" above the field"
}

# The sentences of the refusals, the same on a Problem's page and at /publicar/solucion.
OTHER_HOST="Por ahora solo aceptamos repositorios de GitHub, GitLab.com y Codeberg."
NOT_FOUND="No encontramos un repositorio público en esa dirección."
NO_ANSWER="No pudimos comprobar el repositorio. Inténtalo en unos minutos."
UNAVAILABLE="Esa Solución no está disponible en el sitio."
LAPSED="Pasó más de una hora desde que comprobamos el repositorio. Escribe su dirección otra vez."

check "an address on another host, a missing Repository's, a silent host's and a Hidden Solution's each come back to the block with its sentence above the field"
expect_proposal_refused "${problem}" "https://bitbucket.org/minka-ec/mapa-basura" repositorio-otro-sitio \
    "${OTHER_HOST}"
expect_proposal_refused "${problem}" "https://github.com/minka-ec/no-existe" repositorio-no-encontrado \
    "${NOT_FOUND}"
expect_proposal_refused "${problem}" "https://github.com/minka-ec/sin-respuesta" repositorio-sin-respuesta \
    "${NO_ANSWER}"
expect_proposal_refused "${problem}" "https://github.com/minka-ec/baches-a-la-vista" solucion-no-disponible \
    "${UNAVAILABLE}"
pass

check "the Repository of a Solution the Problem already lists comes back to the block, which links that Solution"
expect_proposal_refused "${SOLUTIONS_PROBLEM}" "github.com/minka-ec/buses-en-vivo" 'ya-atiende&solucion=2' \
    'Esa Solución ya atiende este Problema: <a href="/soluciones/2-buses-en-vivo">Buses en vivo</a>.'
pass

check "a new public Repository, pasted as a page inside it, leads to the second step"
propose "${problem}" "http://www.github.com/minka-ec/mapa-basura/tree/main?tab=readme"
expect_location "^${problem}/proponer\\?repositorio=https%3A%2F%2Fgithub\\.com%2Fminka-ec%2Fmapa-basura\$"
pass

check "a press of the block's form left open after the session ended answers 303 to the login that comes back to the block"
open_page "${problem}"
read_form repository
fill repository "https://github.com/minka-ec/mapa-basura"
press_without_cookies
expect_location "^/entrar\\?destino=solucion-para-${number}\$"
pass

# Gives the address $1 at /publicar/solucion and presses "Continuar".
give_repository() {
    open_page /publicar/solucion
    [[ "${E2E_PAGE}" == /publicar/solucion ]] || fail "/publicar/solucion led to ${E2E_PAGE}"
    read_form repository
    fill repository "$1"
    press
}

# The first step fetched last says $1 above the field, left empty.
expect_first_step_refusal() {
    look_within '<form action="/api/v1/solutions/check"' '</form>' "form of the first step"
    read_form repository
    expect_field repository ""
    E2E_BODY="${E2E_BODY%%<input*}"
    expect_page "role=\"alert\">$1</p>" "sentence \"$1\" above the field"
}

# Gives the address $1 at /publicar/solucion, which comes back with the code $2 and says $3.
expect_repository_refused() {
    give_repository "$1"
    expect_location "^/publicar/solucion\\?error=$2\$"
    follow
    expect_first_step_refusal "$3"
}

check "logged out, \"Publicar una Solución\" leads to log in, and logging in lands on its first step, which asks for the Repository's address"
keep_session other
E2E_COOKIES=()
open_page /soluciones
[[ "${E2E_BODY}" =~ \<a\ class=\"button\"\ href=\"([^\"]*)\"\>Publicar\ una\ Solución\</a\> ]] ||
    fail "${E2E_PAGE} shows nobody no \"Publicar una Solución\""
posting_link="${BASH_REMATCH[1]}"
open_page "${posting_link}"
[[ "${E2E_PAGE}" == "/entrar?destino=publicar-solucion" ]] || fail "${posting_link} led nobody to ${E2E_PAGE}"
log_in tendera@example.test "${posting_link}"
[[ "${E2E_PAGE}" == /publicar/solucion ]] || fail "logging in from \"Publicar una Solución\" landed on ${E2E_PAGE}"
expect_page '<h1>Publicar una Solución</h1>' 'heading "Publicar una Solución"'
expect_page '<meta name="robots" content="noindex, nofollow"/>' 'noindex, nofollow'
expect_page 'Pega la dirección de su repositorio en GitHub, GitLab.com o Codeberg.' "hint of the block on a Problem's page"
expect_page 'placeholder="github.com/quito-recicla/puntos-de-acopio"' "placeholder of the block on a Problem's page"
[[ "${E2E_BODY}" != *'role="alert"'* ]] || fail "${E2E_PAGE} opens with an error"
read_form repository
expect_field repository ""
keep_session tendera
browse_as other
pass

check "at /publicar/solucion, an address on another host, a missing Repository's, a silent host's and a Hidden Solution's each come back with the block's sentence above the field"
expect_repository_refused "https://bitbucket.org/minka-ec/mapa-basura" repositorio-otro-sitio "${OTHER_HOST}"
expect_repository_refused "https://github.com/minka-ec/no-existe" repositorio-no-encontrado "${NOT_FOUND}"
expect_repository_refused "https://github.com/minka-ec/sin-respuesta" repositorio-sin-respuesta "${NO_ANSWER}"
expect_repository_refused "https://github.com/minka-ec/baches-a-la-vista" solucion-no-disponible "${UNAVAILABLE}"
pass

check "the Repository of a Solution on the site leads from /publicar/solucion to its page, at the block for another Problem"
give_repository "github.com/minka-ec/buses-en-vivo"
expect_location '^/soluciones/2-buses-en-vivo#otro-problema$'
follow
look_within "${ADDRESSING[@]}"
read_form q
pass

check "a new public Repository leads from /publicar/solucion to the address of the form, noindex, which shows it with its licence and \"Cambiar\""
give_repository "http://www.github.com/minka-ec/mapa-basura/tree/main?tab=readme"
standalone_form="/publicar/solucion/formulario?repositorio=https%3A%2F%2Fgithub.com%2Fminka-ec%2Fmapa-basura"
[[ "${E2E_LOCATION}" == "${standalone_form}" ]] || fail "the 303 went to ${E2E_LOCATION}, expected ${standalone_form}"
follow
[[ "${E2E_PAGE}" == "${standalone_form}" ]] || fail "${standalone_form} led to ${E2E_PAGE}"
expect_page '<meta name="robots" content="noindex, nofollow"/>' 'noindex, nofollow'
expect_outside_link https://github.com/minka-ec/mapa-basura github.com/minka-ec/mapa-basura
expect_page '<a href="/publicar/solucion">Cambiar</a>' '"Cambiar" back to the first step'
expect_fact Licencia AGPL-3.0
pass

check "both steps of posting from a Repository show one generic line at their top for an unknown error, and the first says no limit that passed"
expect_unknown_refusal '/publicar/solucion?error=no-existe'
read_form repository
expect_unknown_refusal "${standalone_form}&error=no-existe&name=Mapa"
read_form name
expect_field name "Mapa"
open_page '/publicar/solucion?error=limite-diario&horas=3'
[[ "${E2E_BODY}" != *'role="alert"'* ]] || fail "${E2E_PAGE} says a limit that passed"
read_form repository
pass

check "the address of the form with no check of its Repository comes back to /publicar/solucion, which says it lapsed, and leads nobody to log in"
for page in "/publicar/solucion/formulario?repositorio=https%3A%2F%2Fgithub.com%2Fminka-ec%2Falertas-de-lluvia" /publicar/solucion/formulario; do
    open_page "${page}"
    [[ "${E2E_PAGE}" == "/publicar/solucion?error=repositorio-vencido" ]] || fail "${page} with no check landed on ${E2E_PAGE}"
    expect_first_step_refusal "${LAPSED}"
done
E2E_COOKIES=()
open_page "${standalone_form}"
[[ "${E2E_PAGE}" == "/entrar?destino=publicar-solucion" ]] || fail "${standalone_form} led nobody to ${E2E_PAGE}"
browse_as other
pass

check "a press of the first step left open after the session ended answers 303 to the login that comes back to it"
open_page /publicar/solucion
read_form repository
fill repository "https://github.com/minka-ec/mapa-basura"
press_without_cookies
expect_location '^/entrar\?destino=publicar-solucion$'
pass

# The second step fetched last says $2 right under the field named $1, where its hint was.
expect_error_under() {
    local after="${E2E_BODY#*" name=\"$1\""}" note='^(</textarea>)?<p id="[^"]*" class="form-error" role="alert">([^<]*)</p></div>'
    [[ "${after#*>}" =~ ${note} && "${BASH_REMATCH[2]}" == "$2" ]] ||
        fail "${E2E_PAGE} does not say \"$2\" right under the field $1"
}

# The Problem's page fetched last says $1 above its back link.
expect_notice() {
    [[ "${E2E_BODY%%<p class=\"back-link\">*}" == *"role=\"status\">$1</p>"* ]] ||
        fail "${E2E_PAGE} does not say \"$1\" at its top"
}

# The form fetched last holds the texts typed below, and the Problem $1 picked, or none.
expect_typed() {
    read_form where_to_use
    expect_field repository "https://${STANDALONE_REPOSITORY}"
    expect_field name "${typed_name}"
    expect_field description "${typed_description}"
    expect_field where_to_use "turnos.example.org/barrio?a=1&b=2"
    local i picked=""
    for i in $(sent_fields); do
        [[ "${E2E_FORM_NAMES[${i}]}" != problem ]] || picked+="${E2E_FORM_VALUES[${i}]}"
    done
    [[ "${picked}" == "$1" ]] || fail "${E2E_PAGE} has the Problem \"${picked}\" picked, not \"$1\""
}

# The form of a Solution read last has the Categories $1 ticked, in the list's order, and the Tags $2
# written.
expect_filing() {
    [[ "$(boxes category ticked)" == "$1" ]] || fail "${E2E_PAGE} has \"$(boxes category ticked)\" ticked, not \"$1\""
    expect_field tags "$2"
}

# Ticks the Categories $1, separated by spaces, and no other, in the form read last, and types the
# Tags $2.
file_under() {
    local slug
    for slug in $(boxes category ticked); do untick category "${slug}"; done
    for slug in $1; do tick category "${slug}"; done
    fill tags "$2"
}

# The form fetched last says $2 at its Categories or its Tags, $1, `categories` or `tags`.
expect_filing_error() {
    expect_page "<p id=\"solution-$1-error\" class=\"form-error\" role=\"alert\">$2</p>" "sentence \"$2\" at its $1"
}

FILLED_IN='role="status">Completamos las categorías y las etiquetas con las del Problema. Cámbialas si hace falta.</p>'

# Picks the Problem $1 among those found in the form read last and presses "Elegir este Problema",
# which comes back at the Categories, and reads it again.
choose_problem() {
    pick problem "$1"
    press_button "Elegir este Problema"
    [[ "${E2E_PAGE}" == /publicar/solucion/formulario\?*"&problem=$1"*"#solution-categories" ]] ||
        fail "choosing the Problem $1 landed on ${E2E_PAGE}"
    read_form where_to_use
}

# Searches the Problems for $1 in the form read last, which comes back at the part that asks for one, and
# reads it again.
search_in_the_form() {
    fill q "$1"
    press_button Buscar
    [[ "${E2E_PAGE}" == /publicar/solucion/formulario\?*"&q=$(url_encode "$1")"*"#problema" ]] ||
        fail "the search landed on ${E2E_PAGE}"
    read_form where_to_use
}

# Gives tendera's Repository and reads the form it leads to.
open_standalone_form() {
    give_repository "https://${STANDALONE_REPOSITORY}"
    expect_location '^/publicar/solucion/formulario\?repositorio=https%3A%2F%2Fgitlab\.com%2Fminka-ec%2Fsalud%2Fturnos-medicos$'
    follow
    read_form where_to_use
}

typed_name="Turnos \"en línea\" ${run}"
typed_description=$'Pide turno sin hacer fila.\n\nFunciona en 5 centros & <más>.'

check "the form that starts from a Repository opens empty, with a search of the Problems and none to pick"
browse_as tendera
open_standalone_form
expect_field name ""
expect_field description ""
expect_field where_to_use ""
expect_field q ""
! form_has problem || fail "${E2E_PAGE} offers a Problem before any search"
[[ "$(boxes category)" == "${CATEGORIES}" ]] || fail "the boxes of ${E2E_PAGE} are \"$(boxes category)\", not \"${CATEGORIES}\""
expect_filing "" ""
expect_page 'Palabras que ayuden a encontrarla, como un barrio o un tema.' 'hint of the Tags'
[[ "${E2E_BODY}" != *"${FILLED_IN}"* ]] || fail "${E2E_PAGE} says it filled in the Categories of no Problem"
expect_page 'Busca el Problema que atiende y elige uno: completaremos' 'hint of the search'
expect_page '<a href="/soluciones">Cancelar</a>' '"Cancelar" to the list of Solutions'
[[ "${E2E_BODY}" != *'role="alert"'* ]] || fail "${E2E_PAGE} opens with an error"
pass

check "once the check of the Repository lapsed, a search and a post of the form left open each lead back to the first step, which says so"
run_sql "UPDATE repository_checks SET checked_at = checked_at - interval '1 hour'
         FROM members WHERE members.id = member_id AND username = 'tendera'" "ageing tendera's checks"
fill name "${typed_name}"
press
expect_location '^/publicar/solucion\?error=repositorio-vencido$'
fill q turnos
press_button Buscar
[[ "${E2E_PAGE}" == "/publicar/solucion?error=repositorio-vencido"* ]] || fail "the search landed on ${E2E_PAGE}"
expect_first_step_refusal "${LAPSED}"
pass

check "a post with no Problem picked comes back to the form, which says a Solution addresses one, with what was typed, and posts nothing"
open_standalone_form
fill name "${typed_name}"
fill description "${typed_description}"
fill where_to_use "turnos.example.org/barrio?a=1&b=2"
press
expect_location '&error=problema&name=.*#problema$'
follow
expect_page 'role="alert">Elige un Problema: una Solución siempre atiende un Problema.</p>' 'sentence that a Problem is needed'
[[ "${E2E_BODY}" != *'class="proposal-recover"'* ]] || fail "${E2E_PAGE} says how to recover a text it holds"
expect_typed ""
posted="$(run_sql "SELECT number FROM solutions WHERE path = 'minka-ec/salud/turnos-medicos'" "looking for a Solution")"
[[ -z "${posted}" ]] || fail "a Solution was posted with no Problem"
pass

# "turnos" is in the title of the seed's Problem 2 and in the description of 5.
check "a search in the form keeps what was typed and offers what it found, and the Problem picked stays picked in the next one, found by it or not"
search_in_the_form turnos
expect_page '<legend>Problemas con «turnos»</legend>' 'line of what was searched'
[[ "${E2E_BODY}" != *'role="alert"'* ]] || fail "${E2E_PAGE} still shows the refusal"
expect_typed ""
expect_field q turnos
pick problem 5
pick problem 2
# Posted before anything filled the Categories in, it comes back with none, as it was sent.
press
expect_location '&error=categoria&'
follow
expect_filing_error categories "Elige al menos una categoría."
expect_typed 2
expect_filing "" ""
search_in_the_form xyzzyquark
expect_page "Ningún Problema coincide con «xyzzyquark»." 'sentence that no Problem matches'
expect_page '<legend>El Problema que elegiste</legend>' 'the Problem picked before'
expect_typed 2
expect_filing "salud tramites" "turnos"
search_in_the_form turnos
[[ "${E2E_BODY}" != *'<legend>El Problema que elegiste'* ]] || fail "${E2E_PAGE} offers the Problem picked twice"
expect_typed 2
pass

# The Problem 2 is under "salud" and "tramites", carrying "turnos", and 5 under "comunidad",
# carrying "niñez".
check "choosing a Problem fills in its Categories and Tags, which those of another one chosen replace while nobody changed them"
choose_problem 5
expect_page "${FILLED_IN}" 'line that the Categories and Tags were filled in'
expect_typed 5
expect_filing "comunidad" "niñez"
choose_problem 2
expect_typed 2
expect_filing "salud tramites" "turnos"
pass

check "the Categories ticked and the Tags typed survive a search and another Problem chosen, and so do Tags cleared"
file_under "salud comunidad" "turnos, Filas"
search_in_the_form turnos
[[ "${E2E_BODY}" != *"${FILLED_IN}"* ]] || fail "${E2E_PAGE} says it filled in what the Member chose"
expect_filing "salud comunidad" "turnos, Filas"
choose_problem 5
expect_filing "salud comunidad" "turnos, Filas"
choose_problem 2
expect_filing "salud comunidad" "turnos, Filas"
fill tags ""
search_in_the_form turnos
expect_filing "salud comunidad" ""
pass

# Posts the form read last under the Categories $1 with the Tags $2, which the API refuses with the
# code $3, and reads it again: it says $5 at its field $4 and holds what was sent.
expect_filing_refused() {
    file_under "$1" "$2"
    press
    expect_location "^/publicar/solucion/formulario\\?.*&error=$3&"
    follow
    expect_filing_error "$4" "$5"
    [[ "${E2E_BODY}" != *"${FILLED_IN}"* ]] || fail "${E2E_PAGE} says it filled in what was sent"
    expect_typed 2
    expect_filing "$1" "$2"
}

check "a post with no Category, too many, \"Otro\" with another, too many Tags, one out of shape, one refused or one past the cap on new Tags comes back with its sentence and what was typed"
expect_filing_refused "" "turnos" categoria categories "Elige al menos una categoría."
expect_filing_refused "salud educacion tramites comunidad" "turnos" categorias-demasiadas categories "Elige como máximo tres categorías."
expect_filing_refused "salud otro" "turnos" categoria-otro categories "«Otro» va sola: quita las demás categorías o quita «Otro»."
expect_filing_refused "salud" "uno, dos, tres, cuatro, cinco, seis, siete" etiquetas-demasiadas tags "Puedes poner hasta seis etiquetas."
expect_filing_refused "salud" "turnos, #Quito" "etiqueta-forma&etiqueta=%23Quito" tags "La etiqueta «#Quito» no es válida. Usa de 2 a 30 letras o números, con espacios o guiones, sin #."
expect_filing_refused "salud" "groseria" "etiqueta-no-disponible&etiqueta=groseria" tags "La etiqueta «groseria» no está disponible. Elige otra."
run_sql "INSERT INTO tag_creations (member_id, created_at)
         SELECT members.id, now() FROM members, generate_series(1, 20) WHERE username = 'tendera'" "creating tendera's 20 Tags of the day"
expect_filing_refused "salud" "filas ${run}" "limite-etiquetas&horas=24" tags "Hoy ya creaste 20 etiquetas nuevas, que es el límite diario. Usa etiquetas que ya existan o inténtalo mañana."
run_sql "DELETE FROM tag_creations USING members WHERE members.id = member_id AND username = 'tendera'" "forgetting tendera's Tags of the day"
posted="$(run_sql "SELECT number FROM solutions WHERE path = 'minka-ec/salud/turnos-medicos'" "looking for a Solution")"
[[ -z "${posted}" ]] || fail "a Solution refused for its Categories or its Tags was posted"
file_under "salud comunidad" "turnos, Filas"
pass

check "a Problem Hidden since it was picked comes back with its sentence and is no longer picked"
"${E2E_COMPOSE[@]}" exec -T prod backend problem hide --number 2 --reason spam >/dev/null ||
    fail "'backend problem hide' failed in the prod container"
press
expect_location '&error=problema-no-disponible&.*&problem=2&problem_section=search&filled_from=2#problema$'
follow
expect_page 'role="alert">Ese Problema no está disponible en el sitio. Elige otro.</p>' 'sentence that the Problem is not available'
expect_typed ""
"${E2E_COMPOSE[@]}" exec -T prod backend problem unhide --number 2 >/dev/null ||
    fail "'backend problem unhide' failed in the prod container"
pass

check "a rule of the text comes back under its field with the rest as typed and the Problem still picked"
search_in_the_form turnos
pick problem 2
fill name " "
press
expect_location '&error=nombre&'
follow
expect_error_under name "Escribe el nombre de la Solución."
read_form where_to_use
fill name "${typed_name}"
search_in_the_form turnos
expect_typed 2
pass

check "tendera posts the Solution for the Problem picked and lands on its page, which says so, lists that Problem alone and shows the Categories and Tags chosen"
expect_filing "salud comunidad" "turnos, Filas"
press
expect_location "^/soluciones/[0-9]+-turnos-en-linea-${run}\\?aviso=solucion-publicada\$"
follow
expect_notice "Tu Solución fue publicada."
expect_page '<h1>Turnos &quot;en línea&quot; ' "<h1> with the Solution's name"
expect_outside_link "https://${STANDALONE_REPOSITORY}" "${STANDALONE_REPOSITORY}"
expect_fact Atiende '>Turnos en centros de salud del barrio</a>'
expect_page '<p class="solution-filing"><span class="category-links"><span class="visually-hidden">Categorías: </span><a href="/soluciones?categoria=salud">Salud</a> · <a href="/soluciones?categoria=comunidad">Comunidad y cultura</a></span><span class="tag-links"><span class="visually-hidden">Etiquetas: </span><a href="/soluciones?etiqueta=filas">filas</a> · <a href="/soluciones?etiqueta=turnos">turnos</a></span></p>' 'line of the Categories and Tags chosen'
standalone_page="${E2E_PAGE%%\?*}"
open_page /problemas/2
expect_page "<a class=\"solution-name\" href=\"${standalone_page}\">" "row of the Solution"
remove_solution_of "${STANDALONE_REPOSITORY}"
forget_what_tendera_posted solution
pass

new_title="${NEW_PROBLEM_TITLE} ${run}"
new_description=$'El camión cambia de hora.\n\nLa basura se queda en la vereda & los perros la riegan.'

# The form read last holds the text of the new Problem typed below, its fields open or not.
expect_new_problem_typed() {
    expect_field problem_title "${new_title}"
    expect_field problem_description "${new_description}"
    expect_field problem_place "Guamaní"
}

# Presses the button $1 of the form read last, which opens or closes the fields of a new Problem and
# comes back at the part that asks for one, and reads the form again.
switch_problem_section() {
    press_button "$1"
    [[ "${E2E_PAGE}" == /publicar/solucion/formulario\?*"#problema" ]] || fail "\"$1\" landed on ${E2E_PAGE}"
    read_form where_to_use
}

# The form fetched last shows the fields of a new Problem, and no search.
expect_new_problem_fields() {
    expect_page 'id="new-problem-title"' 'fields of a new Problem'
    [[ "${E2E_BODY}" != *'id="solution-problem-search"'* ]] || fail "${E2E_PAGE} shows the search beside the fields of a new Problem"
}

# The form fetched last shows the search of the Problems, and no fields of a new one.
expect_problem_search() {
    expect_page 'id="solution-problem-search"' 'search of the Problems'
    [[ "${E2E_BODY}" != *'id="new-problem-title"'* ]] || fail "${E2E_PAGE} shows the fields of a new Problem"
}

# How many posts of tendera's Repository or of the new Problem the site holds.
count_new_posts() {
    run_sql "SELECT (SELECT count(*) FROM solutions WHERE host || '/' || path = '${STANDALONE_REPOSITORY}')
             + (SELECT count(*) FROM problems WHERE title LIKE '${NEW_PROBLEM_TITLE}%')" "counting tendera's new posts"
}

check "\"No encuentro el Problema\" opens the fields of a new Problem, and opening and closing them keeps everything typed, the Problem picked included"
open_standalone_form
fill name "${typed_name}"
fill description "${typed_description}"
fill where_to_use "turnos.example.org/barrio?a=1&b=2"
file_under "salud comunidad" "turnos, Filas"
switch_problem_section "No encuentro el Problema"
expect_new_problem_fields
expect_page '<p class="form-hint">Cuenta lo que alguien necesita, sin nombrar el software' 'line that asks to state it without naming the software'
expect_page 'class="proposal-filled-in">Las categorías y las etiquetas que elijas aquí serán las mismas para la Solución y para el Problema nuevo.</p>' 'line that both are filed alike'
[[ "${E2E_BODY}" != *'role="alert"'* ]] || fail "${E2E_PAGE} opens the fields with an error"
expect_field problem_title ""
expect_typed ""
fill problem_title "${new_title}"
fill problem_description "${new_description}"
fill problem_place "Guamaní"
switch_problem_section "Volver a buscar un Problema"
expect_problem_search
expect_new_problem_typed
expect_typed ""
search_in_the_form turnos
pick problem 2
switch_problem_section "No encuentro el Problema"
expect_new_problem_fields
expect_new_problem_typed
expect_typed 2
expect_field q turnos
expect_filing "salud comunidad" "turnos, Filas"
pass

# 5,000 characters of short lines of $1, as a browser counts them, which writes a line break as two
# bytes when it sends the form.
long_text() {
    local text=""
    while ((${#text} < 5000)); do text+="$1"$'\n'; done
    printf '%s.' "${text:0:4999}"
}

# A line break as the browser sends it, though the page gives it back as it writes it.
with_browser_line_breaks() {
    printf '%s' "${1//$'\n'/$'\r\n'}"
}

# The form read last holds the two long descriptions, however its line breaks are written.
expect_long_descriptions() {
    local field
    for field in description problem_description; do
        form_has "${field}" || fail "${E2E_PAGE%%\?*} has no field named ${field}"
        E2E_FORM_VALUES[E2E_FIELD]="${E2E_FORM_VALUES[${E2E_FIELD}]//$'\r'/}"
    done
    expect_field description "${long_solution}"
    expect_field problem_description "${long_problem}"
}

# Checks the two long descriptions in the form read last, then writes their line breaks as the browser
# does when it sends them next, whether the field is shown or hidden.
expect_and_resend_long_descriptions() {
    expect_long_descriptions
    form_has description
    E2E_FORM_VALUES[E2E_FIELD]="$(with_browser_line_breaks "${long_solution}")"
    form_has problem_description
    E2E_FORM_VALUES[E2E_FIELD]="$(with_browser_line_breaks "${long_problem}")"
}

check "two descriptions of 5,000 characters, with accents and line breaks, survive every button of the form and a refusal"
long_solution="$(long_text "Muestra a qué hora pasará el camión.")"
long_problem="$(long_text "La basura se quedó aquí: ¿quién avisó?")"
fill description "$(with_browser_line_breaks "${long_solution}")"
fill problem_description "$(with_browser_line_breaks "${long_problem}")"
switch_problem_section "Volver a buscar un Problema"
expect_and_resend_long_descriptions
search_in_the_form turnos
expect_and_resend_long_descriptions
choose_problem 5
expect_and_resend_long_descriptions
switch_problem_section "No encuentro el Problema"
expect_and_resend_long_descriptions
file_under "" "turnos, Filas"
press
expect_location '&error=categoria&'
follow
[[ "${E2E_BODY}" != *'class="proposal-recover"'* ]] || fail "the form says how to recover a text it holds"
read_form where_to_use
expect_and_resend_long_descriptions
expect_field name "${typed_name}"
expect_new_problem_fields
file_under "salud comunidad" "turnos, Filas"
switch_problem_section "Volver a buscar un Problema"
choose_problem 2
switch_problem_section "No encuentro el Problema"
fill description "${typed_description}"
fill problem_description "${new_description}"
pass

check "a new Problem with a blank title, or no description, comes back with the sentence of the posting form at its field, and nothing is posted"
fill problem_title " "
press
expect_location '&error=problema-titulo&.*#problema$'
follow
expect_new_problem_fields
expect_page '<p id="new-problem-title-error" class="form-error" role="alert">Escribe un título.</p>' 'sentence that the title is blank'
expect_typed 2
expect_field problem_description "${new_description}"
fill problem_title "${new_title}"
fill problem_description ""
press
expect_location '&error=problema-descripcion&.*#problema$'
follow
expect_page '<p id="new-problem-description-error" class="form-error" role="alert">Cuenta el Problema con detalle.</p>' 'sentence that the description is blank'
read_form where_to_use
expect_field problem_title "${new_title}"
[[ "$(count_new_posts)" == 0 ]] || fail "a refused Problem or its Solution was posted"
pass

check "a rule the Solution breaks comes back with the fields of the new Problem open and as typed"
fill problem_description "${new_description}"
file_under "" "turnos, Filas"
press
expect_location '&error=categoria&'
follow
expect_filing_error categories "Elige al menos una categoría."
expect_new_problem_fields
expect_typed 2
expect_new_problem_typed
file_under "salud comunidad" "turnos, Filas"
pass

# Posts the form read last without the part it shows, which the form always says, so only a request made
# by hand does this.
press_naming_no_part() {
    form_has problem_section || fail "${E2E_PAGE} does not say which part it shows"
    E2E_FORM_VALUES[E2E_FIELD]=""
    press
}

check "a request with a Problem picked and a new one that does not say which it shows comes back asking for one of the two, with both as sent"
press_naming_no_part
expect_location '&error=problema-doble&.*#problema$'
follow
expect_page 'role="alert">Elige un Problema del sitio o escribe uno nuevo, no los dos.</p>' 'sentence that only one Problem may be named'
expect_problem_search
expect_typed 2
expect_new_problem_typed
[[ "$(count_new_posts)" == 0 ]] || fail "a request with two Problems posted something"
switch_problem_section "No encuentro el Problema"
expect_new_problem_fields
pass

# The seed's Problem 9, which tendera posted.
check "a new Problem that repeats one tendera posted comes back offering that one, posts nothing, and once taken the Solution is posted for it"
fill problem_title "Parque sin bancas ni sombra"
fill problem_description "El parque del barrio no tiene bancas ni techo, y las personas mayores no pueden quedarse ni un rato."
press
expect_location '&error=problema-duplicado&numero=9&.*#problema$'
follow
expect_page 'role="alert"><p>Ya publicaste este Problema. Elígelo para tu Solución o cambia lo que escribiste.</p>' 'sentence that it was posted before'
expect_page 'href="/problemas/9-parque-sin-bancas-ni-sombra">Parque sin bancas ni sombra</a>' 'link to the Problem 9'
expect_new_problem_fields
expect_typed 2
expect_field problem_title "Parque sin bancas ni sombra"
expect_filing "salud comunidad" "turnos, Filas"
[[ "$(count_new_posts)" == 0 ]] || fail "the Solution of a repeated Problem was posted"
offer="${E2E_BODY}"
"${E2E_COMPOSE[@]}" exec -T prod backend problem hide --number 9 --reason spam >/dev/null ||
    fail "'backend problem hide' failed in the prod container"
switch_problem_section "Elegir este Problema"
expect_problem_search
expect_page 'role="alert">Ese Problema no está disponible en el sitio. Elige otro.</p>' 'sentence that the Problem taken is gone'
expect_typed ""
"${E2E_COMPOSE[@]}" exec -T prod backend problem unhide --number 9 >/dev/null ||
    fail "'backend problem unhide' failed in the prod container"
E2E_BODY="${offer}"
read_form where_to_use
switch_problem_section "Elegir este Problema"
expect_problem_search
expect_typed 9
expect_field problem_title "Parque sin bancas ni sombra"
expect_filing "salud comunidad" "turnos, Filas"
press
expect_location "^/soluciones/[0-9]+-turnos-en-linea-${run}\\?aviso=solucion-publicada\$"
follow
expect_notice "Tu Solución fue publicada."
expect_fact Atiende '>Parque sin bancas ni sombra</a>'
remove_solution_of "${STANDALONE_REPOSITORY}"
forget_what_tendera_posted solution
pass

# Opens the form of tendera's Repository as a refusal with the code and parameters $1 leaves it, with a
# description of a new Problem typed and, unless $2 names it, no part said to be shown.
open_refused_form() {
    open_page "/publicar/solucion/formulario?repositorio=$(url_encode "https://${STANDALONE_REPOSITORY}")&error=$1&problem_description=Descrito${2:-}"
    read_form where_to_use
    expect_field problem_description Descrito
}

check "a new Problem refused in a request that does not say which part it shows comes back with its fields open, what was typed and its sentence"
open_standalone_form
fill name "${typed_name}"
fill description "${typed_description}"
file_under "salud comunidad" "turnos, Filas"
switch_problem_section "No encuentro el Problema"
fill problem_description "${new_description}"
press_naming_no_part
expect_location '&error=problema-titulo&.*#problema$'
[[ "${E2E_LOCATION}" != *problem_section* ]] || fail "the refusal says which part to show: ${E2E_LOCATION}"
follow
expect_new_problem_fields
expect_page '<p id="new-problem-title-error" class="form-error" role="alert">Escribe un título.</p>' 'sentence that the title is blank'
read_form where_to_use
expect_field name "${typed_name}"
expect_field problem_description "${new_description}"
expect_filing "salud comunidad" "turnos, Filas"
[[ "$(count_new_posts)" == 0 ]] || fail "a refused Problem or its Solution was posted"
pass

check "every other refusal of a new Problem, with no part named, opens its fields and shows its sentence, or the Problem it repeats"
while IFS='|' read -r code sentence; do
    open_refused_form "${code}"
    expect_new_problem_fields
    expect_page "${sentence}</p>" "sentence of ${code}"
    [[ "${code}" != problema-duplicado* ]] ||
        expect_page 'href="/problemas/9-parque-sin-bancas-ni-sombra">Parque sin bancas ni sombra</a>' 'link to the Problem 9'
done <<'CODES'
problema-titulo-largo|role="alert">El título tiene más de 120 caracteres.
problema-descripcion|role="alert">Cuenta el Problema con detalle.
problema-descripcion-larga|role="alert">La descripción tiene más de 5000 caracteres.
problema-lugar-largo|role="alert">El lugar tiene más de 80 caracteres.
problema-duplicado&numero=9|role="alert"><p>Ya publicaste este Problema. Elígelo para tu Solución o cambia lo que escribiste.
problema-limite-sitio|role="alert">Publicar estuvo cerrado por un momento, pero ya se abrió: ahora puedes publicarlo.
problema-limite-minuto|role="alert">Habías llegado a un límite para publicar, pero ya pasó: ahora puedes publicarlo.
problema-limite-primer-dia|role="alert">Habías llegado a un límite para publicar, pero ya pasó: ahora puedes publicarlo.
problema-limite-diario|role="alert">Habías llegado a un límite para publicar, pero ya pasó: ahora puedes publicarlo.
CODES
pass

check "an address that says which part of the form to show opens that one, the last it names, whatever the refusal"
open_refused_form problema-titulo '&problem_section=search'
expect_problem_search
open_refused_form problema-titulo '&problem_section=new&problem_section=search'
expect_problem_search
open_refused_form problema '&problem_section=search&problem_section=new'
expect_new_problem_fields
pass

check "tendera posts the Solution with a new Problem and lands on its page, which says so, and the list of Problems shows the Problem, filed alike"
open_standalone_form
fill name "${typed_name}"
fill description "${typed_description}"
file_under "salud comunidad" "turnos, Filas"
switch_problem_section "No encuentro el Problema"
fill problem_title "${new_title}"
fill problem_description "${new_description}"
fill problem_place "Guamaní"
press
expect_location "^/soluciones/[0-9]+-turnos-en-linea-${run}\\?aviso=solucion-y-problema-publicados\$"
follow
expect_notice "Tu Solución y tu Problema fueron publicados."
expect_fact Atiende ">${new_title}</a>"
expect_page '<a href="/soluciones?categoria=salud">Salud</a> · <a href="/soluciones?categoria=comunidad">Comunidad y cultura</a>' "Solution's Categories"
standalone_page="${E2E_PAGE%%\?*}"
[[ "${E2E_BODY}" =~ href=\"(/problemas/[0-9]+-[^\"]*)\"\>${new_title}\</a\> ]] || fail "${E2E_PAGE} does not link to the new Problem"
new_problem="${BASH_REMATCH[1]}"
open_page /problemas
expect_page "${new_title}</a>" 'title of the new Problem'
open_page "${new_problem}"
expect_page "<a class=\"solution-name\" href=\"${standalone_page}\">" 'row of the Solution'
expect_page '<a href="/problemas?categoria=salud">Salud</a> · <a href="/problemas?categoria=comunidad">Comunidad y cultura</a>' "Problem's Categories"
expect_page 'Guamaní' 'Place'
remove_solution_of "${STANDALONE_REPOSITORY}"
forget_what_tendera_posted solution
pass

# tendera posted the 5 Problems of a day three hours ago, as the records of removed ones say.
use_up_the_problems_of_the_day() {
    run_sql "INSERT INTO removed_posts (kind, number, posted_at, removed_at, posted_by)
             SELECT 'problem', 900000 + n, now() - interval '3 hours', now(), members.id
             FROM members, generate_series(1, 5) AS n WHERE username = 'tendera'" "filling tendera's Problems of the day"
}

check "a Member at a limit on Problems reads which and the wait on opening the fields, in place of them, or above them once something is typed"
open_standalone_form
fill name "${typed_name}"
switch_problem_section "No encuentro el Problema"
expect_problem_search
expect_page 'role="alert">Acabas de publicar. Espera un minuto antes de publicar otro. Mientras tanto, puedes elegir uno que ya esté en el sitio.</p>' 'limit of one a minute'
expect_field name "${typed_name}"
remove_the_new_problem
use_up_the_problems_of_the_day
switch_problem_section "No encuentro el Problema"
expect_problem_search
expect_page 'role="alert">Ya publicaste varios problemas hoy. Podrás publicar otro en 21 horas. Mientras tanto' 'limit of the day with its wait'
forget_what_tendera_posted problem
switch_problem_section "No encuentro el Problema"
expect_new_problem_fields
[[ "${E2E_BODY}" != *'role="alert"'* ]] || fail "${E2E_PAGE} still says a limit"
fill description "${typed_description}"
file_under "salud" ""
fill problem_title "${new_title}"
fill problem_description "${new_description}"
fill problem_place "Guamaní"
use_up_the_problems_of_the_day
press
expect_location '&error=problema-limite-diario&horas=21&.*#problema$'
follow
expect_new_problem_fields
expect_page 'role="alert">Ya publicaste varios problemas hoy. Podrás publicar otro en 21 horas.</p>' 'limit of the day with its wait'
read_form where_to_use
expect_new_problem_typed
[[ "$(count_new_posts)" == 0 ]] || fail "a Problem past the limit or its Solution was posted"
# A description too long for the address does not come back, and its refusal is said beside the limit.
open_page "/publicar/solucion/formulario?repositorio=$(url_encode "https://${STANDALONE_REPOSITORY}")&error=problema-descripcion-larga&incompleto=1"
expect_new_problem_fields
expect_page 'role="alert">Ya publicaste varios problemas hoy. Podrás publicar otro en 21 horas.</p>' 'limit of the day with its wait'
expect_page 'role="alert">La descripción tiene más de 5000 caracteres.</p>' 'sentence that the description is too long'
forget_what_tendera_posted problem
browse_as other
pass

check "another Member sees neither \"Editar\", \"Agregar una foto\" nor \"Eliminar\" on the Problem, and their addresses answer 404"
open_page "${problem}"
# Their own letter circle, and not the Avatar of the Problem's poster, which has one now.
expect_member_header "" "" "${other_username}"
expect_no_avatar "another Member"
expect_no_edit_link "another Member"
expect_no_image_link "another Member"
expect_no_removal_link "another Member"
expect_no_image_line "another Member"
for page in "${edit_page}" "${image_form}" "${image_deletion}" "${removal_page}"; do
    request GET "${page}"
    [[ "${E2E_STATUS}" == 404 ]] || fail "${page} answered another Member ${E2E_STATUS}, not 404"
done
open_page "${public_page}"
[[ "${E2E_BODY}" != *"${OWN_NOTICE}"* ]] || fail "${public_page} shows another Member the notice to its own Member"
expect_page "${card}" "card of Problem ${number}"
pass

check "another Member, who posted nothing, finds a link to their Public page on /perfil and the leave confirmation as before"
expect_nothing_counted "/miembros/${other_username}"
pass

# Kept, so this Member can cast the Vote the confirmation page counts once the checks that read
# a count of 0 are done.
keep_session other
take_session_back

# The Problem the run's Solution is posted for, and the one it is then said to address too, both
# the seed's and neither with a Solution of its own, and the name it is given.
open_page /problemas/5
first_problem="${E2E_PAGE}"
open_page /problemas/6
second_problem="${E2E_PAGE}"
solution_name="Farmacias de turno ${run}"
STEP_TWO="proponer\\?repositorio=https%3A%2F%2Fgithub\\.com%2Fminka-ec%2Ffarmacias-de-turno"
WITHDRAW='>Quitar de este Problema</button>'

# Narrows a Problem's page fetched last to the row of the Solution this run posted.
look_within_new_solution() {
    look_within "<a class=\"solution-name\" href=\"${solution_page}\">" \
        '</li>' "row of the Solution at ${solution_page}"
}

# The Problem's page fetched last says at its top, and not at the block, that the Solution whose
# statement was to be undone is not available.
expect_withdraw_unavailable() {
    expect_notice "Esa Solución no está disponible en el sitio."
    [[ "${E2E_BODY}" != *'role="alert"'* ]] || fail "${E2E_PAGE} shows an error at the block"
}

check "opening the second step with no check of the Repository comes back to the block, which says it lapsed"
open_page "${first_problem}/proponer?repositorio=https%3A%2F%2F${NEW_REPOSITORY//\//%2F}"
[[ "${E2E_PAGE}" == "${first_problem}?error=repositorio-vencido#proponer" ]] || fail "the second step with no check landed on ${E2E_PAGE}"
look_within "${PROPOSING[@]}"
expect_page "role=\"alert\">${LAPSED}</p>" 'sentence that the check lapsed'
open_page "${first_problem}/proponer"
[[ "${E2E_PAGE}" == "${first_problem}?error=repositorio-vencido#proponer" ]] || fail "the second step with no Repository landed on ${E2E_PAGE}"
pass

check "a new Repository leads to the second step, noindex, with its facts, \"No detectada\" for no licence, and a form empty but for the Problem's Categories and Tags"
propose "${first_problem}" "${NEW_REPOSITORY}"
expect_location "^${first_problem}/${STEP_TWO}\$"
follow
second_step="${E2E_PAGE}"
expect_page '<meta name="robots" content="noindex, nofollow"/>' 'noindex'
expect_page '<h1>Proponer una Solución</h1>' 'heading "Proponer una Solución"'
expect_page "<a href=\"${first_problem}\">← Volver al Problema</a>" 'link back to the Problem'
expect_outside_link "https://${NEW_REPOSITORY}" "${NEW_REPOSITORY}"
expect_page "<a href=\"${first_problem}#proponer\">Cambiar</a>" '"Cambiar" back to the first step'
expect_page '<dt>Licencia</dt><dd>No detectada</dd>' 'licence "No detectada"'
expect_page 'class="form-hint">Máximo 120 caracteres.</p>' 'hint of the name'
expect_page "<a href=\"${first_problem}\">Cancelar</a>" '"Cancelar" back to the Problem'
expect_page '<dt>Problema</dt><dd>Cuidado de niños entre vecinos</dd>' 'Problem already chosen'
read_form name
! form_has q || fail "${E2E_PAGE} searches the Problems, with one chosen already"
! form_has problem || fail "${E2E_PAGE} offers another Problem"
! form_has problem_section || fail "${E2E_PAGE} offers to write a new Problem"
expect_field repository "https://${NEW_REPOSITORY}"
expect_field name ""
expect_field description ""
expect_field where_to_use ""
expect_filing "comunidad" "niñez"
expect_page "${FILLED_IN}" 'line that the Categories and Tags were filled in'
pass

check "a Solution with no name comes back to the second step, the error in place of the name's hint, with the rest as typed and ticked"
fill description "Dice qué farmacia está de turno esta noche."
file_under "salud" "turnos"
press
expect_location "^${second_step//\?/\\?}&error=nombre&description="
follow
expect_error_under name "Escribe el nombre de la Solución."
[[ "${E2E_BODY}" != *'class="form-hint">Máximo 120'* ]] || fail "${E2E_PAGE} shows the name's hint beside its error"
expect_page 'Máximo 5000 caracteres.</p>' "hint of the description"
[[ "${E2E_BODY}" != *'class="proposal-recover"'* ]] || fail "${E2E_PAGE} says how to recover a text it holds"
[[ "${E2E_BODY}" != *"${FILLED_IN}"* ]] || fail "${E2E_PAGE} says it filled in what the Member chose"
read_form name
expect_field repository "https://${NEW_REPOSITORY}"
expect_field description "Dice qué farmacia está de turno esta noche."
expect_filing "salud" "turnos"
pass

check "a Solution with no Category comes back to the second step with \"Elige al menos una categoría.\", none ticked"
fill name "${solution_name}"
file_under "" "turnos"
press
expect_location "&error=categoria&"
follow
expect_filing_error categories "Elige al menos una categoría."
read_form name
expect_field name "${solution_name}"
expect_filing "" "turnos"
pass

check "a refusal with a text too long to travel comes back with the rest, the Categories ticked and the line on recovering it"
open_page "${second_step}&error=descripcion-larga&name=Turnos&category=salud&incompleto=1"
expect_page 'class="proposal-recover">Si perdiste lo que escribiste, prueba a volver atrás en tu navegador: algunos lo recuperan.</p>' "line on recovering the text"
read_form name
expect_field name "Turnos"
expect_field description ""
expect_filing "salud" ""
pass

check "the second step shows one generic line at its top for an unknown error, with what was typed and the line on recovering a text"
expect_unknown_refusal "${second_step}&error=limite-diario&horas=3&name=Turnos&incompleto=1"
expect_page 'class="proposal-recover">Si perdiste lo que escribiste, prueba a volver atrás en tu navegador: algunos lo recuperan.</p>' "line on recovering the text"
read_form name
expect_field name "Turnos"
pass

check "an address of Where to use it that is not https comes back with its error under that field"
fill name "${solution_name}"
fill description "Dice qué farmacia está de turno esta noche."
fill where_to_use "http://farmacias.example.org"
press
expect_location "&error=uso-https&"
follow
expect_error_under where_to_use "Solo aceptamos direcciones https."
expect_page 'class="form-hint">Máximo 120 caracteres.</p>' 'hint of the name'
read_form name
expect_field repository "https://${NEW_REPOSITORY}"
expect_field name "${solution_name}"
expect_field description "Dice qué farmacia está de turno esta noche."
expect_field where_to_use "http://farmacias.example.org"
pass

check "a Member posts the Solution and lands on the Problem, which says so and lists it, with no \"Quitar de este Problema\" on its one Problem"
read_form name
fill name "${solution_name}"
fill description "Dice qué farmacia está de turno esta noche."
fill where_to_use "farmacias.example.org"
file_under "salud comunidad" "niñez"
press
expect_location "^${first_problem}\\?aviso=solucion-publicada\$"
follow
expect_notice "Tu Solución fue publicada."
[[ "${E2E_BODY}" =~ \<a\ class=\"solution-name\"\ href=\"(/soluciones/[0-9]+-[^\"]*)\"\>${solution_name}\</a\> ]] ||
    fail "${E2E_PAGE} does not list \"${solution_name}\""
solution_page="${BASH_REMATCH[1]}"
solution_number="${solution_page#/soluciones/}"
solution_number="${solution_number%%-*}"
look_within_new_solution
expect_outside_link https://farmacias.example.org "Úsala en farmacias.example.org"
[[ "${E2E_BODY}" != *"${WITHDRAW}"* ]] || fail "the Solution's last statement can be undone"
pass

# At /publicar/solucion, fetched last, no field is shown to $1.
expect_no_first_step_field() {
    [[ "${E2E_BODY}" != *'name="repository"'* ]] || fail "${E2E_PAGE} shows $1 the field for a Repository's address"
}

check "a Member who just posted a Solution reads the limit at /publicar/solucion in place of the field, and the form of what is a Solution now leads to its page"
open_page /publicar/solucion
[[ "${E2E_PAGE}" == /publicar/solucion ]] || fail "/publicar/solucion led to ${E2E_PAGE}"
expect_page '<p>Acabas de publicar. Espera un minuto antes de publicar otra.</p>' 'sentence of the limit'
expect_no_first_step_field "a Member who reached a posting cap"
open_page "/publicar/solucion/formulario?repositorio=https%3A%2F%2F${NEW_REPOSITORY//\//%2F}"
[[ "${E2E_PAGE}" == "${solution_page}#otro-problema" ]] || fail "the form of a Repository that is a Solution landed on ${E2E_PAGE}"
pass

check "the posted Solution's page opens from its Problem with its facts and the Problem's count of Votes, and shows \"Editar\", \"Agregar una imagen\" and \"Eliminar\" to its poster"
read_problem 5
[[ "${E2E_BODY}" =~ \"votes\":([0-9]+) ]] || fail "the read of ${first_problem} names no count"
first_problem_votes="${BASH_REMATCH[1]}"
open_page "${solution_page}"
[[ "${E2E_PAGE}" == "${solution_page}" ]] || fail "${solution_page} led to ${E2E_PAGE}"
expect_page "<h1>${solution_name}</h1>" "<h1> with the Solution's name"
expect_outside_link "https://${NEW_REPOSITORY}" "${NEW_REPOSITORY}"
expect_fact Licencia "No detectada"
expect_fact Publicada "Publicada por <a href=\"/miembros/${username}\">${username}</a> el <time"
expect_addressed "${first_problem}" "${first_problem_votes}"
expect_page '<a href="/soluciones?categoria=salud">Salud</a> · <a href="/soluciones?categoria=comunidad">Comunidad y cultura</a>' "its Problem's Category and the one added, as links"
expect_page '<a href="/soluciones?etiqueta=ni%C3%B1ez">niñez</a>' 'its Tag as a link'
solution_actions="<p class=\"post-actions\"><a href=\"${solution_page}/reportar\">Reportar esta Solución</a>"
# A cap leaves "Agregar una imagen", as on a Problem: the form says why.
expect_page "${solution_actions}<a href=\"${solution_page}/editar\">Editar</a><a href=\"${solution_page}/imagen\">Agregar una imagen</a><a href=\"${solution_page}/eliminar\">Eliminar</a></p>" '"Editar", "Agregar una imagen" and "Eliminar" for its poster'
pass

check "the posted Solution is counted and listed on its poster's Public page, and counted on /perfil and the leave confirmation"
open_page "${public_page}"
expect_public_page_counts "${public_page}" 1 1 problems
open_page "${public_page}/soluciones"
expect_public_page_counts "${public_page}" 1 1 solutions
look_within_solution_card "${solution_page}" "${solution_name}"
expect_outside_link "https://${NEW_REPOSITORY}" "${NEW_REPOSITORY}"
expect_profile_and_leaving_counts "${public_page}" "1 problema" "1 solución"
pass

# The run's number is a word of the Solution's name, as of its Problem's title, and of no other.
check "the posted Solution is found by a word of its name, beside the run's Problem, under tipo=soluciones"
open_page "/buscar?q=${run}"
expect_search_counts "${run}" 1 1 problems
look_within "${CARD[@]}"
open_page "/buscar?q=${run}&tipo=soluciones"
expect_search_counts "${run}" 1 1 solutions
look_within_solution_card "${solution_page}" "${solution_name}"
expect_outside_link "https://${NEW_REPOSITORY}" "${NEW_REPOSITORY}"
pass

# The Member left the Category of the Problem 5, "comunidad", and added "salud".
check "the posted Solution leads /soluciones and is found under its own Category, with the header's link for a Member logged in"
open_page /soluciones
[[ "$(solution_cards | head -n 1)" == "${solution_number}" ]] || fail "${E2E_PAGE} does not list the run's Solution first"
expect_member_header /soluciones "${avatar}"
open_page "/soluciones?categoria=comunidad"
expect_page '<h1>Comunidad y cultura</h1>' 'heading "Comunidad y cultura"'
look_within_solution_card "${solution_page}" "${solution_name}"
expect_outside_link "https://${NEW_REPOSITORY}" "${NEW_REPOSITORY}"
expect_outside_link https://farmacias.example.org "Úsala en farmacias.example.org"
open_page "/soluciones?categoria=movilidad"
[[ "${E2E_BODY}" != *"${solution_page}"* ]] || fail "${E2E_PAGE} lists the run's Solution, which is under another Category"
open_page "${solution_page}"
expect_page '<a href="/soluciones">← Soluciones</a>' 'link back to the list of Solutions'
pass

check "nobody else sees \"Editar\" or \"Eliminar\" on the Solution's page"
put_session_aside
open_page "${solution_page}"
expect_page "${solution_actions}</p>" '"Reportar esta Solución" alone, logged out'
browse_as other
open_page "${solution_page}"
expect_page "${solution_actions}</p>" '"Reportar esta Solución" alone, to another Member'
take_session_back
pass

# Searches the Problems for $1 in the block of the run's Solution, as a browser with no JavaScript
# does, and narrows the page to the block.
search_another_problem() {
    open_page "${solution_page}"
    look_within "${ADDRESSING[@]}"
    read_form q
    fill q "$1"
    press
    [[ "${E2E_PAGE}" == "${solution_page}?q=$(url_encode "$1")#otro-problema" ]] ||
        fail "the search of another Problem landed on ${E2E_PAGE}"
    look_within "${ADDRESSING[@]}"
}

# Another Member's, whose limits it spends and not its poster's. "turnos" is in the title of the
# seed's Problem 2 and in the description of 5, which the Solution addresses.
check "another Member searches a Problem from the Solution's page, and the one it addresses already is shown as such and cannot be picked"
put_session_aside
browse_as other
search_another_problem turnos
read_form q
expect_field q turnos
expect_page '<legend>Problemas con «turnos»</legend>' 'line of what was searched'
found_problems="${E2E_BODY}"
look_within '<input type="radio" required="" disabled="" name="problem" value="5"/>' '</label>' "disabled choice of the Problem 5"
expect_page '>Ya lo atiende</span>' '"Ya lo atiende"'
E2E_BODY="${found_problems}"
look_within '<input type="radio" required="" name="problem" value="2"/>' '</label>' "choice of the Problem 2"
[[ "${E2E_BODY}" != *'Ya lo atiende'* ]] || fail "the Problem 2 is shown as addressed already"
pass

check "a search in the block that finds similar Problems, or none, says so"
search_another_problem "semaforp"
expect_page '<legend>No encontramos «semaforp». Problemas parecidos:</legend>' 'line of similar Problems'
search_another_problem xyzzyquark
expect_page "Ningún Problema coincide con «xyzzyquark»." 'sentence that no Problem matches'
[[ "${E2E_BODY}" != *'name="problem"'* ]] || fail "${E2E_PAGE} offers a Problem to pick"
pass

check "nothing picked, a Problem nobody sees, and one addressed already come back to the block with why"
expect_address_refused() {
    request POST "/api/v1/solutions/${solution_number}/address" -H "Origin: ${E2E_URL}" --data-urlencode "problem=$1"
    [[ "${E2E_STATUS}" == 303 ]] || fail "saying it of \"$1\" answered ${E2E_STATUS}"
    expect_location "^${solution_page}\\?error=$2#otro-problema\$"
    follow
    look_within "${ADDRESSING[@]}"
    expect_page "role=\"alert\">$3</p>" "sentence \"$3\""
}
expect_address_refused "" problema "Elige un Problema para enlazarlo con esta Solución."
expect_address_refused 3 problema-no-disponible "Ese Problema no está disponible en el sitio."
expect_address_refused 5 'ya-atiende&problema=5' \
    "Esta Solución ya atiende ese Problema: <a href=\"${first_problem}\">Cuidado de niños entre vecinos</a>."
pass

check "a Solution's page shows one generic line at its top for an unknown error, and nothing for an unknown aviso or a code the API's answer of now contradicts"
expect_unknown_refusal "${solution_page}?error=no-existe"
for query in aviso=no-existe error=bloqueado 'error=limite-enlazar-minuto&minutos=1' error=edicion-oculto; do
    open_page "${solution_page}?${query}"
    [[ "${E2E_BODY%%<h1>*}" != *'class="form-'* ]] || fail "${E2E_PAGE} shows a notice at its top"
    [[ "${E2E_BODY%%</footer>*}" != *'role="alert"'* ]] || fail "${E2E_PAGE} shows a refusal"
done
pass

check "a press of the block's form left open after the session ended answers 303 to the login that comes back to it"
search_another_problem turnos
read_form problem
pick problem 2
press_without_cookies
expect_location "^/entrar\\?destino=otro-problema-${solution_number}\$"
pass

check "another Member picks a Problem and confirms: the Solution's page says so and lists it, and the Problem's page lists the Solution"
search_another_problem turnos
read_form problem
pick problem 2
press
expect_location "^${solution_page}\\?aviso=solucion-enlazada\$"
follow
expect_notice "La Solución fue enlazada."
expect_fact Atiende '>Turnos en centros de salud del barrio</a>'
open_page /problemas/2
third_problem="${E2E_PAGE}"
look_within_new_solution
pass

check "within the minute the block says the limit in place of the search, and the statement is undone on the Problem's page"
open_page "${solution_page}?q=turnos"
expect_no_problem_search "a Member who reached the limit"
expect_page '<p>Acabas de enlazar una Solución. Espera un minuto antes de enlazar otra.</p>' 'sentence of the limit'
expect_address_refused 5 'ya-atiende&problema=5' \
    "Esta Solución ya atiende ese Problema: <a href=\"${first_problem}\">Cuidado de niños entre vecinos</a>."
expect_page '<p>Acabas de enlazar una Solución. Espera un minuto antes de enlazar otra.</p>' 'sentence of the limit under the refusal'
open_page "${third_problem}"
look_within_new_solution
expect_page "${WITHDRAW}" '"Quitar de este Problema"'
read_form
press
expect_location "^${third_problem}\\?aviso=solucion-desenlazada\$"
open_page "${solution_page}"
[[ "${E2E_BODY}" != *"href=\"${third_problem}\""* ]] || fail "${solution_page} still lists the Problem 2"
take_session_back
pass

check "the second step opened again once the Solution addresses the Problem comes back to the block, which links it"
open_page "${second_step}"
look_within "${PROPOSING[@]}"
expect_page "Esa Solución ya atiende este Problema: <a href=\"${solution_page}\">${solution_name}</a>." 'link to the Solution'
pass

check "the same Repository on another Problem shows \"Ya es una Solución del sitio\", and confirming lists it there too"
propose "${second_problem}" "https://${NEW_REPOSITORY}"
expect_location "^${second_problem}/${STEP_TWO}\$"
follow
expect_page '>Ya es una Solución del sitio</h2>' 'heading "Ya es una Solución del sitio"'
expect_page "href=\"${solution_page}\">${solution_name}</a>" "name of the Solution"
expect_page '<p class="solution-excerpt">Dice qué farmacia está de turno esta noche.</p>' "excerpt of the Solution"
expect_page '>Enlazar con este Problema</button>' '"Enlazar con este Problema"'
[[ "${E2E_BODY}" != *'name="description"'* ]] || fail "${E2E_PAGE} asks for what the Solution has already"
look_within '<section class="existing-solution"' '</section>' "row of the existing Solution"
read_form
press
expect_location "^${second_problem}\\?aviso=solucion-enlazada\$"
follow
expect_notice "La Solución fue enlazada."
look_within_new_solution
expect_page "${WITHDRAW}" '"Quitar de este Problema"'
pass

check "nobody else sees \"Quitar de este Problema\""
put_session_aside
open_page "${second_problem}"
look_within_new_solution
[[ "${E2E_BODY}" != *"${WITHDRAW}"* ]] || fail "${second_problem} offers nobody \"Quitar de este Problema\""
browse_as other
open_page "${second_problem}"
look_within_new_solution
[[ "${E2E_BODY}" != *"${WITHDRAW}"* ]] || fail "${second_problem} offers another Member \"Quitar de este Problema\""
take_session_back
pass

check "\"Quitar de este Problema\" pressed on a page left open while the Solution was Hidden lands on the Problem, which says at its top that it is not available"
open_page "${second_problem}"
look_within_new_solution
read_form
"${E2E_COMPOSE[@]}" exec -T prod backend solution hide --number "${solution_number}" --reason spam >/dev/null ||
    fail "'backend solution hide' failed in the prod container"
press
expect_location "^${second_problem}\\?error=desenlazar-no-disponible\$"
follow
expect_withdraw_unavailable
"${E2E_COMPOSE[@]}" exec -T prod backend solution unhide --number "${solution_number}" >/dev/null ||
    fail "'backend solution unhide' failed in the prod container"
pass

# The Member who pressed it has no field for a minute, as the limits close the block to them.
check "the same outcome leaves the field of the block as it was"
put_session_aside
browse_as other
open_page "${second_problem}?error=desenlazar-no-disponible"
expect_withdraw_unavailable
look_within "${PROPOSING[@]}"
expect_page 'name="repository"' "field for a Repository's address"
[[ "${E2E_BODY}" != *aria-invalid* ]] || fail "${E2E_PAGE} marks the field invalid with nothing sent"
pass

check "a Problem's page shows one generic line at its top for an unknown error, and nothing for an unknown aviso or a code the API's answer of now contradicts"
expect_unknown_refusal "${second_problem}?error=no-existe"
for query in aviso=no-existe error=bloqueado 'error=limite-comprobaciones&horas=3'; do
    open_page "${second_problem}?${query}"
    [[ "${E2E_BODY%%<h1>*}" != *'class="form-'* ]] || fail "${E2E_PAGE} shows a notice at its top"
    [[ "${E2E_BODY%%</footer>*}" != *'role="alert"'* ]] || fail "${E2E_PAGE} shows a refusal"
done
take_session_back
pass

check "the Member who said it presses \"Quitar de este Problema\" and lands on the Problem, which says so and no longer lists the Solution"
open_page "${second_problem}"
look_within_new_solution
read_form
press
expect_location "^${second_problem}\\?aviso=solucion-desenlazada\$"
follow
expect_notice "La Solución ya no está enlazada con este Problema."
[[ "${E2E_BODY}" != *"${solution_page}"* ]] || fail "${second_problem} still lists the Solution"
open_page "${first_problem}"
look_within_new_solution
[[ "${E2E_BODY}" != *"${WITHDRAW}"* ]] || fail "the Solution's last statement can be undone"
pass

# Having posted and said so within the minute, the Member can do neither: the statement undone
# still counts.
check "the second step, while the limits refuse both a post and a confirmation, comes back to the block, which says the limit in place of the field"
open_page "${second_problem}/proponer?repositorio=https%3A%2F%2F${NEW_REPOSITORY//\//%2F}"
[[ "${E2E_PAGE}" == "${second_problem}#proponer" ]] || fail "the second step landed on ${E2E_PAGE}"
look_within "${PROPOSING[@]}"
expect_page 'Espera un minuto antes de ' "sentence of the limit"
expect_no_proposing_field "a Member who reached both limits"
pass

check "its poster follows \"Editar\" from the Solution to the fields as stored, and the Repository as text with no field for it"
open_page "${solution_page}"
look_within "${ACTIONS[@]}"
[[ "${E2E_BODY}" =~ \<a\ href=\"([^\"]*)\"\>Editar\</a\> ]] || fail "${solution_page} shows its poster no \"Editar\""
open_page "${BASH_REMATCH[1]}"
[[ "${E2E_PAGE}" == "${solution_page}/editar" ]] || fail "\"Editar\" leads to ${E2E_PAGE}"
expect_page '<h1>Editar tu Solución</h1>' 'heading "Editar tu Solución"'
expect_page '<meta name="robots" content="noindex, nofollow"/>' 'noindex'
expect_page "<dt>Repositorio</dt><dd><span class=\"repository-link\">${NEW_REPOSITORY}</span><p class=\"form-hint\">El repositorio no se puede cambiar. Si no es el correcto, elimina la Solución y publícala de nuevo.</p></dd>" \
    "the Repository as text with the sentence"
expect_page "<a href=\"${solution_page}\">Cancelar</a>" '"Cancelar" back to the Solution'
read_form name
! form_has repository || fail "${E2E_PAGE} has a field for the Repository"
expect_field name "${solution_name}"
expect_field description "Dice qué farmacia está de turno esta noche."
expect_field where_to_use "https://farmacias.example.org"
expect_filing "salud comunidad" "niñez"
pass

check "an edit with no name comes back to the edit page, which says it under the field, with the rest as typed"
fill name " "
fill description "Otra descripción."
press
expect_location "^${solution_page}/editar\\?error=nombre&"
follow
expect_error_under name "Escribe el nombre de la Solución."
expect_page '<h2>No se guardaron tus cambios</h2>' 'heading "No se guardaron tus cambios"'
[[ "${E2E_BODY}" != *'<p>El formulario muestra el texto guardado.'* ]] || fail "${E2E_PAGE} says it holds the text as stored"
read_form name
expect_field name " "
expect_field description "Otra descripción."
pass

check "an edit with no Category comes back with its sentence, and one whose text did not travel holds the text as stored and says so"
fill name "${solution_name}"
file_under "" "niñez"
press
expect_location "^${solution_page}/editar\\?error=categoria&"
follow
expect_filing_error categories "Elige al menos una categoría."
read_form name
expect_field name "${solution_name}"
expect_filing "" "niñez"
open_page "${solution_page}/editar?error=descripcion-larga&name=Turnos&incompleto=1"
expect_page '<p>Si perdiste lo que escribiste, prueba a volver atrás en tu navegador: algunos lo recuperan.</p>' "line on recovering the text"
read_form name
expect_field name "Turnos"
open_page "${solution_page}/editar?error=descripcion-larga"
expect_page "<p>El formulario muestra el texto guardado. " "line that the form holds the text as stored"
read_form name
expect_field name "${solution_name}"
expect_field description "Dice qué farmacia está de turno esta noche."
expect_filing "salud comunidad" "niñez"
pass

check "the Solution's edit page shows one generic line at its top for an unknown error, with what was typed and the line on recovering a text, and says when a block was lifted"
open_page "${solution_page}/editar?error=bloqueado"
expect_page '<h2>No se guardaron tus cambios</h2>' 'heading "No se guardaron tus cambios"'
expect_page 'ya no lo está: ahora puedes guardar tus cambios.' 'sentence that the block was lifted'
[[ "${E2E_BODY}" != *"${UNKNOWN_REFUSAL}"* ]] || fail "${E2E_PAGE} shows the generic refusal for a block"
expect_unknown_refusal "${solution_page}/editar?error=limite-diario&horas=3&name=Turnos&incompleto=1"
expect_page 'class="proposal-recover">Si perdiste lo que escribiste, prueba a volver atrás en tu navegador: algunos lo recuperan.</p>' "line on recovering the text"
read_form name
expect_field name "Turnos"
open_page "${solution_page}/editar"
read_form name
pass

check "its poster saves a new name, Category and Tag and lands on the Solution's new address, which shows them with \"Editado el\""
solution_name="Farmacias abiertas ${run}"
fill name "${solution_name}"
file_under "salud" "turnos"
press
expect_location "^/soluciones/${solution_number}-farmacias-abiertas-${run}\\?aviso=editado\$"
old_page="${solution_page}"
solution_page="${E2E_LOCATION%%\?*}"
follow
expect_notice "Tus cambios fueron guardados."
expect_page "<h1>${solution_name}</h1>" "<h1> with the new name"
expect_fact Publicada 'Editado el <time dateTime="'
expect_page '<p class="solution-filing"><span class="category-links"><span class="visually-hidden">Categorías: </span><a href="/soluciones?categoria=salud">Salud</a></span><span class="tag-links"><span class="visually-hidden">Etiquetas: </span><a href="/soluciones?etiqueta=turnos">turnos</a></span></p>' 'line of its one Category and one Tag now'
expect_outside_link "https://${NEW_REPOSITORY}" "${NEW_REPOSITORY}"
request GET "${old_page}/editar"
[[ "${E2E_STATUS}" == 308 && "$(location_path "${E2E_LOCATION}")" == "${solution_page}/editar" ]] ||
    fail "${old_page}/editar answered ${E2E_STATUS} to \"${E2E_LOCATION}\""
open_page "${first_problem}"
look_within_new_solution
expect_page ">${solution_name}</a>" "new name in its Problem's row"
pass

check "a press of the Solution's edit form left open after the session ended, and its edit and confirmation pages, lead nobody to /entrar?destino=solucion-${solution_number}"
open_page "${solution_page}/editar"
read_form name
press_without_cookies
expect_location "^/entrar\\?destino=solucion-${solution_number}\$"
put_session_aside
for page in editar eliminar; do
    request GET "${solution_page}/${page}"
    [[ "${E2E_STATUS}" == 30[78] && "$(location_path "${E2E_LOCATION}")" == "/entrar?destino=solucion-${solution_number}" ]] ||
        fail "${solution_page}/${page} answered nobody ${E2E_STATUS} to ${E2E_LOCATION}"
done
pass

check "another Member's request for the Solution's edit and confirmation pages answers 404"
browse_as other
for page in editar eliminar; do
    request GET "${solution_page}/${page}"
    [[ "${E2E_STATUS}" == 404 ]] || fail "${solution_page}/${page} answered another Member ${E2E_STATUS}, not 404"
done
pass

# Reports the post at $1 as nobody, from the link $2 at its foot: the form asks $3, shows the
# generic line for an unknown error, comes back when no reason is picked, and is thanked for on the
# post's page once one is.
expect_report_taken() {
    open_page "$1"
    look_within "${ACTIONS[@]}"
    expect_page "<a href=\"$1/reportar\">$2</a>" "\"$2\""
    open_page "$1/reportar"
    [[ "${E2E_PAGE}" == "$1/reportar" ]] || fail "$1/reportar led to ${E2E_PAGE}"
    expect_page "<legend>$3</legend>" "question \"$3\""
    expect_page "<a href=\"$1\">Cancelar</a>" "\"Cancelar\" back to $1"
    expect_unknown_refusal "$1/reportar?error=no-existe"
    read_form reason
    press
    expect_location "^$1/reportar\\?error=motivo\$"
    follow
    expect_page 'role="alert">Elige un motivo.</p>' 'sentence "Elige un motivo."'
    read_form reason
    pick reason spam
    fill text "Una prueba automática del sitio."
    press
    expect_location "^$1\\?aviso=reporte\$"
    follow
    expect_notice "Gracias. Recibimos tu reporte."
}

check "nobody logged in reports a Problem, and then a Solution, which is answered the same"
E2E_COOKIES=()
expect_report_taken "${problem}" "Reportar este Problema" "¿Por qué lo reportas?"
expect_report_taken "${solution_page}" "Reportar esta Solución" "¿Por qué la reportas?"
pass

check "nobody logged in reports a Comment from its thread, refused with what was typed kept, and is thanked at the Comment"
open_page "${long_thread}?pagina=2"
report_page="${long_thread}/comentarios/48/reportar"
expect_page "<a href=\"${report_page}\">Reportar</a>" '"Reportar" of the Comment 48'
open_page "${report_page}"
expect_page '<meta name="robots" content="noindex, nofollow"/>' 'noindex'
expect_page '<div class="reported-comment">' 'the Comment reported'
expect_page "<a href=\"${long_thread}?pagina=2#comentario-48\">Cancelar</a>" '"Cancelar" back to the Comment'
expect_unknown_refusal "${report_page}?error=no-existe"
typed_text=$'Una prueba "automática" & del sitio.\r\nCon dos líneas.'
read_form reason
fill text "${typed_text}"
fill reply_address "e2e@example.test"
press
expect_location "^${report_page}\\?error=motivo&text="
follow
expect_page 'role="alert">Elige un motivo.</p>' 'sentence "Elige un motivo."'
expect_page '<div class="reported-comment">' 'the Comment reported, after the refusal'
read_form reason
form_has text
[[ "${E2E_FORM_VALUES[${E2E_FIELD}]//$'\r'/}" == "${typed_text//$'\r'/}" ]] || fail "the form came back with the text \"${E2E_FORM_VALUES[${E2E_FIELD}]}\""
form_has reply_address
[[ "${E2E_FORM_VALUES[${E2E_FIELD}]}" == "e2e@example.test" ]] || fail "the form came back with the address \"${E2E_FORM_VALUES[${E2E_FIELD}]}\""
# The reason picked is kept too, when something else is what is refused.
pick reason spam
fill reply_address "e2e@example"
press
expect_location "^${report_page}\\?error=correo&"
follow
expect_page 'role="alert">Escribe un correo válido o deja el campo vacío.</p>' 'sentence about the address'
read_form reason
[[ "$(sent_fields | while read -r i; do printf '%s=%s ' "${E2E_FORM_NAMES[${i}]}" "${E2E_FORM_VALUES[${i}]}"; done)" == "reason=spam "* ]] ||
    fail "the form came back without the reason picked"
fill reply_address ""
press
expect_location "^${long_thread}\\?pagina=2&aviso=reporte#comentario-48\$"
follow
expect_notice "Gracias. Recibimos tu reporte."
expect_page '<li id="comentario-48">' 'the Comment 48'
open_page "${report_page}?error=largo&reason=spam&incompleto=1"
expect_page 'Una parte de lo que escribiste era demasiado larga' 'sentence about a text left out of the address'
take_session_back
pass

# A Solution's Images, through the same form, confirmation and caps as a Problem's, in the copy
# that says "imagen". The caps count a Member's Images on both kinds together, and the run's
# Member, on their first day, already uploaded the 3 that day allows to its Problem, so their
# uploads of Images are forgotten first, as the hourly cleanup forgets a day-old one; no command
# does it, so it is written in the `prod-db` container.
solution_image_form="${solution_page}/imagen"
SOLUTION_IMAGE_DESCRIPTION="La pantalla de la farmacia de turno, de la prueba ${run}"
SOLUTION_DESCRIPTION='<p>Dice qué farmacia está de turno esta noche.</p>'

# The Solution's page shows its poster the link named $1 to the form that adds an Image, between
# "Editar" and "Eliminar" on the line under the description.
expect_solution_image_link() {
    open_page "${solution_page}"
    look_within "${ACTIONS[@]}"
    expect_page "<a href=\"${solution_page}/editar\">Editar</a><a href=\"${solution_image_form}\">$1</a><a href=\"${solution_page}/eliminar\">Eliminar</a>" \
        "\"$1\" leading to ${solution_image_form} between \"Editar\" and \"Eliminar\""
}

# The page fetched last, a Solution's page, shows neither the link to the form that adds an Image
# nor a line under an Image, to $1.
expect_no_solution_image_links() {
    [[ "${E2E_BODY}" != *'>Agregar una imagen'* ]] || fail "${E2E_PAGE} shows \"Agregar una imagen\" to $1"
    [[ "${E2E_BODY}" != *'post-image-line'* && "${E2E_BODY}" != *'>Eliminar esta imagen</a>'* ]] ||
        fail "${E2E_PAGE} shows \"Eliminar esta imagen\" to $1"
}

check "the Images its poster added to the Problem count toward the Solution's, whose form says the first day's cap in its place"
open_page "${solution_image_form}"
expect_page '<p class="form-status" role="status">En tu primer día puedes subir 3 imágenes, y ya las subiste. Podrás subir otra mañana.</p>' "sentence of the first day's cap"
[[ "${E2E_BODY}" != *'name="file"'* ]] || fail "${solution_image_form} shows the form past the first day's cap"
pass

check "its poster follows \"Agregar una imagen\" from the Solution's page to a Problem's form, which says \"imagen\" where that says \"foto\""
"${E2E_COMPOSE[@]}" exec -T prod-db psql -U postgres -d problem_repo -v ON_ERROR_STOP=1 -qtA \
    -c "DELETE FROM picture_uploads WHERE kind = 'image' AND member_id = (SELECT id FROM members WHERE username_folded = '${username}')" >/dev/null ||
    fail "forgetting the uploads of ${username} failed in the prod-db container"
expect_solution_image_link "Agregar una imagen"
# With no Image, its link preview is the site's own picture.
open_page "${solution_page}"
expect_open_graph image "${E2E_URL}/og-image.png"
# read_image_form and expect_refused read image_form; the Problem's is set back at the end.
problem_image_form="${image_form}"
image_form="${solution_image_form}"
open_page "${image_form}"
[[ "${E2E_PAGE}" == "${image_form}" ]] || fail "${image_form} sent its poster to ${E2E_PAGE}"
expect_page '<h1>Agregar una imagen</h1>' 'heading "Agregar una imagen"'
expect_page "<p>A «${solution_name}». Tiene 0 de 3.</p>" "line \"A «${solution_name}». Tiene 0 de 3.\""
expect_page '<meta name="robots" content="noindex, nofollow"/>' 'noindex'
expect_page "<a href=\"${solution_page}\">← Volver a la Solución</a>" "\"← Volver a la Solución\" leading to ${solution_page}"
expect_page "<a href=\"${solution_page}\">Cancelar</a>" "\"Cancelar\" leading to ${solution_page}"
expect_page '<label for="image-file">Elige una imagen</label>' 'label "Elige una imagen"'
expect_page '<p class="image-guidance">No subas imágenes donde se reconozca a personas, se lean placas o documentos, o aparezcan menores de edad.</p>' 'guidance on what not to upload'
expect_page '>Subir la imagen</button>' 'button "Subir la imagen"'
read_form file
[[ "${E2E_FORM_ACTION}" == "/api/v1/solutions/${solution_number}/images" && "${E2E_FORM_METHOD}" == post && "${E2E_FORM_ENCODING}" == multipart ]] ||
    fail "the form on ${image_form} sends ${E2E_FORM_METHOD} ${E2E_FORM_ENCODING} to ${E2E_FORM_ACTION}"
[[ "${E2E_FORM_NAMES[*]}" == "description file" ]] || fail "the form on ${image_form} has the fields ${E2E_FORM_NAMES[*]}, not description then file"
pass

check "a file the Solution's form refuses comes back to it with a Problem's sentence, saying \"imagen\" where that says \"foto\""
read_image_form "${E2E_TMP}/not-a-picture.txt" text/plain
press
expect_refused ilegible "No pudimos leer esa imagen. Usa JPG, PNG o WebP."
read_image_form "${E2E_TMP}/heavy.jpg" image/jpeg
press
expect_refused pesada "La imagen pesa más de 8 MB."
pass

check "the Solution's form shows one generic line at its top for an unknown error, and none for a cap shown from the Solution's read"
expect_image_form_refusals
pass

check "its poster adds a JPEG with a description and lands on the Solution, which shows it between the facts and the description, as its Open Graph image"
read_image_form "${IMAGE_FILE}" image/jpeg
fill description "${SOLUTION_IMAGE_DESCRIPTION}"
press
expect_location "^${solution_page}\\?aviso=imagen-agregada\$"
follow
expect_notice "La imagen fue agregada."
images_on="${E2E_BODY#*<div class=\"post-images\">}"
[[ "${images_on}" != "${E2E_BODY}" ]] || fail "${solution_page} shows no Images"
before_images="${E2E_BODY%%<div class=\"post-images\">*}"
[[ "${before_images}" == *'</dl>' && "${images_on}" == *"${SOLUTION_DESCRIPTION}"* ]] ||
    fail "${solution_page}'s Images are not between its sheet of facts and its description"
[[ "${images_on}" =~ ^\<div\ class=\"post-image\"\>\<a\ href=\"(${IMAGE_PATH})\"\>\<img\ src=\"([^\"]*)\"([^>]*)\>\</a\>\<p\ class=\"post-image-line\"\>\<span\>Imagen\ 1\ de\ 1\</span\>\<a\ href=\"([^\"]*)\"\>Eliminar\ esta\ imagen\</a\>\</p\>\</div\>\</div\> ]] ||
    fail "${solution_page}'s one Image is no <img> inside a link to its 1600 px file, with \"Imagen 1 de 1\" and \"Eliminar esta imagen\" under it"
solution_image="${BASH_REMATCH[1]}"
image_tag="${BASH_REMATCH[3]}"
[[ "${BASH_REMATCH[2]}" == "${solution_image}" ]] || fail "${solution_page}'s <img> shows ${BASH_REMATCH[2]}, not ${solution_image}"
solution_image_key="${solution_image#/api/v1/images/}"
solution_image_key="${solution_image_key%%/*}"
[[ "${BASH_REMATCH[4]}" == "${image_form}/${solution_image_key}/eliminar" ]] ||
    fail "${solution_page}'s \"Eliminar esta imagen\" leads to ${BASH_REMATCH[4]}"
[[ "$(attribute "${image_tag}" alt)" == "${SOLUTION_IMAGE_DESCRIPTION}" ]] ||
    fail "${solution_page}'s <img> has the alt \"$(attribute "${image_tag}" alt)\", not its description"
expect_open_graph image "${E2E_URL}${solution_image}"
fetch_picture "${solution_image}"
expect_served_picture "${solution_image}"
expect_solution_image_link "Agregar una imagen (1 de 3)"
pass

check "nobody else sees \"Agregar una imagen\" or \"Eliminar esta imagen\" on the Solution's page, only its Image"
put_session_aside
open_page "${solution_page}"
expect_page "<a href=\"${solution_image}\"><img src=\"${solution_image}\"" "<img> of ${solution_image}, logged out"
expect_no_solution_image_links "nobody"
browse_as other
open_page "${solution_page}"
expect_page "<a href=\"${solution_image}\"><img src=\"${solution_image}\"" "<img> of ${solution_image}, to another Member"
expect_no_solution_image_links "another Member"
for page in "${image_form}" "${image_form}/${solution_image_key}/eliminar"; do
    request GET "${page}"
    [[ "${E2E_STATUS}" == 404 ]] || fail "${page} answered another Member ${E2E_STATUS}, not 404"
done
take_session_back
pass

SOLUTION_THREE='<p class="form-status" role="status">Esta Solución ya tiene 3 imágenes. Para agregar otra, elimina una primero.</p>'

check "with three Images the Solution's page has no \"Agregar una imagen\", and the form says why in its place"
for _ in 2 3; do
    read_image_form "${IMAGE_FILE}" image/jpeg
    press
    expect_location "^${solution_page}\\?aviso=imagen-agregada\$"
done
follow
count="$(grep -o '<img src="/api/v1/images/' <<<"${E2E_BODY}" | wc -l)"
[[ "${count}" -eq 3 ]] || fail "${solution_page} shows ${count} Images, not 3"
# With no description, the page gives the Image its own alt text, which names the Solution.
expect_page "alt=\"Imagen de la Solución: ${solution_name}\"" "alt \"Imagen de la Solución: ${solution_name}\" of an Image with no description"
expect_open_graph image "${E2E_URL}${solution_image}"
look_within "${ACTIONS[@]}"
[[ "${E2E_BODY}" != *'>Agregar una imagen'* ]] || fail "${solution_page} shows \"Agregar una imagen\" at three Images"
open_page "${image_form}"
expect_page "<p>A «${solution_name}». Tiene 3 de 3.</p>" "line \"A «${solution_name}». Tiene 3 de 3.\""
expect_page "${SOLUTION_THREE}" "sentence that the Solution holds three Images"
[[ "${E2E_BODY}" != *'name="file"'* ]] || fail "${image_form} shows the form at three Images"
pass

check "its poster reads \"Imagen n de 3\" and \"Eliminar esta imagen\" under each of the three Images"
open_page "${solution_page}"
lines="$(grep -oE '<p class="post-image-line"><span>Imagen [0-9] de [0-9]</span><a href="[^"]*">Eliminar esta imagen</a></p>' <<<"${E2E_BODY}")" || true
for n in 1 2 3; do
    grep -qF "<span>Imagen ${n} de 3</span>" <<<"${lines}" || fail "${solution_page} shows no \"Imagen ${n} de 3\" with \"Eliminar esta imagen\" under an Image"
done
[[ "$(wc -l <<<"${lines}")" -eq 3 ]] || fail "${solution_page} shows its poster $(wc -l <<<"${lines}") lines under its three Images, not 3"
# The last Image is the one deleted; the first stays.
[[ "$(tail -n 1 <<<"${lines}")" =~ href=\"(${image_form}/([0-9a-f]{32})/eliminar)\" ]] ||
    fail "the third Image's \"Eliminar esta imagen\" on ${solution_page} leads to no confirmation page of an Image"
deletion_page="${BASH_REMATCH[1]}"
deleted_key="${BASH_REMATCH[2]}"
deleted_image="/api/v1/images/${deleted_key}/1600.jpg"
[[ "${deleted_image}" != "${solution_image}" ]] || fail "the third Image on ${solution_page} is the first"
pass

check "a Hidden Solution shows its poster its Images with \"Eliminar esta imagen\" and no \"Agregar una imagen\", and its form answers 404"
"${E2E_COMPOSE[@]}" exec -T prod backend solution hide --number "${solution_number}" --reason spam >/dev/null ||
    fail "'backend solution hide' failed in the prod container"
open_page "${solution_page}"
count="$(grep -o '<img src="/api/v1/images/' <<<"${E2E_BODY}" | wc -l)"
[[ "${count}" -eq 3 ]] || fail "${solution_page}, Hidden, shows its poster ${count} Images, not 3"
expect_page '<span>Imagen 1 de 3</span>' '"Imagen 1 de 3"'
expect_page ">Eliminar esta imagen</a>" '"Eliminar esta imagen"'
look_within "${ACTIONS[@]}"
[[ "${E2E_BODY}" != *'>Agregar una imagen'* ]] || fail "${solution_page}, Hidden, shows \"Agregar una imagen\""
request GET "${image_form}"
[[ "${E2E_STATUS}" == 404 ]] || fail "${image_form}, Hidden, answered its poster ${E2E_STATUS}, not 404"
fetch_picture "${solution_image}"
[[ "${E2E_STATUS}" == 200 ]] || fail "${solution_image}, Hidden, answered its poster ${E2E_STATUS}, not 200"
put_session_aside
fetch_picture "${solution_image}"
[[ "${E2E_STATUS}" == 404 ]] || fail "${solution_image}, Hidden, answered nobody ${E2E_STATUS}, not 404"
take_session_back
"${E2E_COMPOSE[@]}" exec -T prod backend solution unhide --number "${solution_number}" >/dev/null ||
    fail "'backend solution unhide' failed in the prod container"
pass

check "following \"Eliminar esta imagen\" opens a Problem's confirmation, which says \"imagen\", out of the sitemap"
open_page "${deletion_page}"
[[ "${E2E_PAGE}" == "${deletion_page}" ]] || fail "${deletion_page} sent its poster to ${E2E_PAGE}"
expect_page '<h1>Eliminar una imagen</h1>' 'heading "Eliminar una imagen"'
expect_page "<p>¿Eliminar esta imagen de «${solution_name}»? No se puede deshacer.</p>" "question \"¿Eliminar esta imagen de «${solution_name}»? No se puede deshacer.\""
expect_page "<img class=\"image-to-delete\" src=\"/api/v1/images/${deleted_key}/400.jpg\" alt=\"Imagen de la Solución: ${solution_name}\"" "<img> of the Image's 400 px file with the Solution's alt"
expect_page '<meta name="robots" content="noindex, nofollow"/>' 'robots meta "noindex, nofollow"'
expect_page '>Sí, eliminar</button>' 'button "Sí, eliminar"'
expect_page "<a href=\"${solution_page}\">Cancelar</a>" "\"Cancelar\" leading back to ${solution_page}"
request GET /sitemap.xml
[[ "${E2E_STATUS}" == 200 ]] || fail "/sitemap.xml answered ${E2E_STATUS}"
[[ "${E2E_BODY}" != *'/imagen'* ]] || fail "/sitemap.xml lists a page of a Solution's Images"
pass

check "its poster presses \"Sí, eliminar\" and lands on the Solution, which no longer shows the Image, whose address answers 404"
open_page "${deletion_page}"
look_within "<form class=\"form\" action=\"/api/v1/solutions/${solution_number}/images/" '</form>' "confirmation form"
read_form
[[ "${E2E_FORM_ACTION}" == "/api/v1/solutions/${solution_number}/images/${deleted_key}/delete" && "${E2E_FORM_METHOD}" == post ]] ||
    fail "the form on ${deletion_page} sends ${E2E_FORM_METHOD} to ${E2E_FORM_ACTION}"
press
expect_location "^${solution_page}\\?aviso=imagen-eliminada\$"
follow
expect_notice "La imagen fue eliminada."
[[ "${E2E_BODY}" != *"${deleted_image}"* ]] || fail "${solution_page} still shows the deleted Image ${deleted_image}"
count="$(grep -o '<img src="/api/v1/images/' <<<"${E2E_BODY}" | wc -l)"
[[ "${count}" -eq 2 ]] || fail "${solution_page} shows ${count} Images, not 2"
expect_page '<span>Imagen 2 de 2</span>' '"Imagen 2 de 2"'
expect_solution_image_link "Agregar una imagen (2 de 3)"
fetch_picture "${deleted_image}"
[[ "${E2E_STATUS}" == 404 ]] || fail "${deleted_image}, deleted, answered its poster ${E2E_STATUS}, not 404"
request GET "${deletion_page}"
[[ "${E2E_STATUS}" == 404 ]] || fail "${deletion_page}, its Image deleted, answered its poster ${E2E_STATUS}, not 404"
image_form="${problem_image_form}"
pass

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

for page in /problemas "/problemas?orden=votos"; do
    if [[ "${page}" == /problemas ]]; then desde=lista; else desde=mas-votados; fi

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

# The part of the page fetched last, a Solution's card or its page, holds one pill, in the state $1
# names, "Votar: merece usarse" or "Quitar mi voto", for the count $2.
expect_solution_pill() {
    local class='vote-pill( vote-pill-spelled)?'
    [[ "$1" == "Quitar mi voto" ]] && class+=' vote-pill-voted'
    count_pills
    [[ "${E2E_PILLS}" == 1 ]] || fail "${E2E_PAGE} shows ${E2E_PILLS} pills, not 1"
    grep -qE "<button type=\"submit\" class=\"${class}\" aria-label=\"$1 \($(votes_of "$2")\)\"" <<<"${E2E_BODY}" ||
        fail "${E2E_PAGE} shows no pill \"$1\" for $(votes_of "$2")"
}

# Presses the pill of the card of the Solution numbered $1 on the list at $2, and lands back on that
# same address at the card, to which it narrows the page.
press_solution_card() {
    open_page "$2"
    look_within_solution_numbered "$1"
    read_form desde
    press
    [[ "$(location_path "${E2E_LOCATION}")" == "$2#solucion-$1" ]] || fail "the pill on $2 led to ${E2E_LOCATION}"
    follow
    look_within_solution_numbered "$1"
}

# Presses the pill on the Solution's page at $1, and lands back on that page.
press_solution_page() {
    open_page "$1"
    look_within "${HEADING[@]}"
    read_form
    ! form_has desde || fail "the pill on $1 sends desde"
    press
    [[ "$(location_path "${E2E_LOCATION}")" == "$1" ]] || fail "the pill on $1 led to ${E2E_LOCATION}"
    follow
}

UNCATEGORISED=/soluciones/12-hora-de-dormir

check "a Member votes for the sample Solution with no Category on /soluciones, lands back at its card with the count up, and withdraws on its page"
open_page /soluciones
look_within_solution_numbered 12
expect_solution_pill "Votar: merece usarse" 2
press_solution_card 12 /soluciones
expect_solution_pill "Quitar mi voto" 3
press_solution_page "${UNCATEGORISED}"
expect_solution_pill "Votar: merece usarse" 2
pass

check "a Member votes on a Solution's page and lands back on it, and withdraws on the list by Votes"
press_solution_page "${UNCATEGORISED}"
expect_solution_pill "Quitar mi voto" 3
press_solution_card 12 "/soluciones?orden=votos"
expect_solution_pill "Votar: merece usarse" 2
pass

check "a Vote from a list of Solutions narrowed by a Category, ordered by Votes, or on a later page comes back to that same list"
for list in "4 3 /soluciones?categoria=movilidad&orden=votos" "4 3 /soluciones?categoria=movilidad&etiqueta=mapas&orden=votos" "1 1 /soluciones?pagina=2"; do
    read -r solution votes page <<<"${list}"
    press_solution_card "${solution}" "${page}"
    expect_solution_pill "Quitar mi voto" "$((votes + 1))"
    press_solution_card "${solution}" "${page}"
    expect_solution_pill "Votar: merece usarse" "${votes}"
done
pass

check "a press of a Solution's pill on a page left open after the session ended answers 303 to the login that comes back to it"
open_page "/soluciones?orden=votos"
look_within_solution_numbered 12
read_form desde
press_without_cookies
expect_location '^/entrar\?destino=solucion-12$'
pass

check "a Vote from a Solution's card in the results of a search and on a Public page lands on the Solution's page"
for page in "/buscar?q=decibeles&tipo=soluciones" /miembros/tendera/soluciones; do
    open_page "${page}"
    look_within_solution_numbered 12
    read_form
    ! form_has desde || fail "the pill on ${page} sends desde"
    press
    expect_location "^${UNCATEGORISED}\$"
    follow
done
expect_solution_pill "Votar: merece usarse" 2
pass

# Presses the pill of the first card of the home page's section of $1, whose id starts with $2, for
# a Member, and expects to land on the home page at that card, with $3 in the address.
press_home_pill() {
    open_page /
    look_within_home_section "$1"
    look_within "id=\"$2-" '</article>' "first card of the section of the $1"
    [[ "${E2E_BODY}" =~ ^id=\"($2-[0-9]+)\" ]] || fail "the first card of the section of the $1 has no id"
    home_card="${BASH_REMATCH[1]}"
    read_form desde
    expect_field desde inicio
    press
    [[ "$(location_path "${E2E_LOCATION}")" == "/$3#${home_card}" ]] || fail "the pill on / led to ${E2E_LOCATION}"
    follow
}

check "a Member votes for the first Problem and the first Solution of the home page, lands back there at the card, filled, and withdraws the same way"
for section in "problems problema" "solutions solucion"; do
    read -r kind card_id <<<"${section}"
    press_home_pill "${kind}" "${card_id}" ""
    look_within "id=\"${home_card}\"" '</article>' "card ${home_card}"
    expect_page 'class="vote-pill vote-pill-voted"' "filled pill on the card ${home_card}"
    press_home_pill "${kind}" "${card_id}" ""
    look_within "id=\"${home_card}\"" '</article>' "card ${home_card}"
    expect_page 'class="vote-pill"' "outlined pill on the card ${home_card}"
done
pass

check "a Vote from a later page of the list of Problems, or from a narrowed one, comes back to that same list, at the card"
for page in "/problemas?pagina=2" "/problemas?categoria=movilidad&etiqueta=buses&orden=votos"; do
    open_page "${page}"
    listed="$(card_numbers | head -n 1)"
    for turn in 1 2; do
        open_page "${page}"
        look_within_problem_card "${listed}"
        read_form desde
        press
        [[ "$(location_path "${E2E_LOCATION}")" == "${page}#problema-${listed}" ]] ||
            fail "press ${turn} of the pill on ${page} led to ${E2E_LOCATION}"
    done
done
pass

# Presses the pill of the Comment $2 on the page at $1, and lands at $3, which defaults to the Comment on
# that page.
press_comment_pill() {
    open_page "$1"
    look_within_comment_actions "$2"
    read_form orden
    expect_field orden "$(order_read)"
    press
    [[ "$(location_path "${E2E_LOCATION}")" == "${3:-$1#comentario-$2}" ]] || fail "the pill of the Comment $2 led to ${E2E_LOCATION}"
    follow
}

check "a Member votes for a Comment and for a Reply from their pills, lands at each with its pill filled and its count one higher, and withdraws the same way"
for pill in 1:1 2:3; do
    read -r voted votes <<<"${pill/:/ }"
    open_page "${COMMENTED_PROBLEM}"
    expect_comment_pill "${voted}" "Votar: merece leerse" "${votes}"
    press_comment_pill "${COMMENTED_PROBLEM}" "${voted}"
    expect_comment_pill "${voted}" "Quitar mi voto" "$((votes + 1))"
    press_comment_pill "${COMMENTED_PROBLEM}" "${voted}"
    expect_comment_pill "${voted}" "Votar: merece leerse" "${votes}"
done
pass

check "a Vote that moves a Comment to another page of its thread lands at it there, and so does its withdrawal"
press_comment_pill "${long_thread}?pagina=2" 48 "${long_thread}#comentario-48"
expect_comment_pill 48 "Quitar mi voto" 1
press_comment_pill "${long_thread}" 48 "${long_thread}?pagina=2#comentario-48"
expect_comment_pill 48 "Votar: merece leerse" 0
pass

check "a Vote cast from a thread read newest first lands back in that order, at the Comment, and so does its withdrawal"
# Most voted first, the 29 is on the first page.
for pill in "${long_thread}?orden=recientes&pagina=2 29 0" "${COMMENTED_PROBLEM}?orden=recientes 2 3"; do
    read -r page voted votes <<<"${pill}"
    press_comment_pill "${page}" "${voted}"
    expect_comment_pill "${voted}" "Quitar mi voto" "$((votes + 1))"
    press_comment_pill "${page}" "${voted}"
    expect_comment_pill "${voted}" "Votar: merece leerse" "${votes}"
done
pass

check "a press of a Comment's pill on a page left open after the session ended answers 303 to the login that comes back to it"
open_page "${COMMENTED_SOLUTION}"
look_within_comment_actions 16
read_form orden
press_without_cookies
expect_location '^/entrar\?destino=solucion-2-comentario-16$'
pass

# The Comments of this run are written on the Problem it posted, by its poster, and removed again at the
# end of these checks. A Member writes 2 a minute, so theirs are made older when a third is due, and 10
# on their first day, which these stay under until the last check fills the day.
REMINDER='<p class="form-hint">Tu comentario es público. No incluyas datos personales, tampoco los tuyos. Lee las <a href="/normas" target="_blank">Normas para publicar</a>.</p>'

# Moves the Comments of the run's Member $1 minutes into the past.
age_comments() {
    run_sql "UPDATE comments SET written_at = written_at - interval '$1 minutes' FROM members
             WHERE posted_by = members.id AND username = '${username}'" "making the run's Comments older"
}

# Stores a Vote on the Comment $1 of each of the seed's Members whose Usernames follow.
store_votes_on_comment() {
    local number="$1" voter
    shift
    for voter in "$@"; do
        run_sql "INSERT INTO comment_votes (comment_id, member_id, cast_at)
                 SELECT comments.id, members.id, now() FROM comments, members
                 WHERE comments.number = ${number} AND username = '${voter}'" "storing the Vote of ${voter} on the Comment ${number}"
    done
}

# Narrows the page fetched last to the form at the end of its thread.
look_within_new_comment() {
    look_within '<div id="comentar"' '</form>' 'form for a new Comment'
}

# Narrows the page fetched last to the form under the Comment $1, which is $2, `folded` or `open`.
look_within_reply_form() {
    local open=""
    [[ "$2" == folded ]] || open=' open=""'
    look_within "<details id=\"responder-$1\" class=\"reply\"${open}><summary>Responder</summary>" '</details>' "$2 form under the Comment $1"
}

# The form narrowed to holds the text $1, a line break being sent as two characters and read as one.
expect_text() {
    read_form text
    form_has text
    [[ "${E2E_FORM_VALUES[${E2E_FIELD}]//$'\r'/}" == "${1//$'\r'/}" ]] ||
        fail "the form on ${E2E_PAGE} holds the text \"${E2E_FORM_VALUES[${E2E_FIELD}]:0:200}\""
}

# The form narrowed to says $1 beside its field.
expect_reason() {
    expect_page "role=\"alert\">$1</p>" "sentence \"$1\""
}

# On the page fetched last, folded forms are the only ones but those $1 counts.
expect_open_forms() {
    [[ "$(grep -o '<details id="responder-[0-9]*" class="reply" open=""' <<<"${E2E_BODY}" | wc -l)" == "$1" ]] ||
        fail "${E2E_PAGE} does not show $1 open forms"
}

# Follows the 303 to the Comment just written, of which the notice $1 is said, and sets E2E_COMMENT
# to its number.
expect_written() {
    expect_location "^${problem}\\?aviso=$1#comentario-([1-9][0-9]*)\$"
    E2E_COMMENT="${BASH_REMATCH[1]}"
    follow
    expect_page "<p class=\"form-status\" role=\"status\">$2</p><ol class=\"comments\">" "notice \"$2\" at the head of the thread"
    expect_open_forms 0
}

LONG_TEXT="$(printf 'La acción número «%d» & \"más\".\r\n' {1..90})"

check "a Member writes a Comment from the form at the end of a thread with none, refused first when it is blank or too long, with its text kept, and the Problem's card counts it"
open_page "${problem}"
expect_page '>0 comentarios</h2>' 'count of no Comments'
look_within_new_comment
expect_page "${REMINDER}" 'reminder under the form'
expect_text ""
fill text $' \r\n '
press
expect_location "^${problem}\\?error=comentario-vacio&text=[^#]+#comentar\$"
follow
look_within_new_comment
expect_reason "Escribe tu comentario."
expect_text $' \r\n '
fill text "${LONG_TEXT}"
press
expect_location "^${problem}\\?error=comentario-largo&text=[^#]+#comentar\$"
follow
expect_open_forms 0
look_within_new_comment
expect_reason "El comentario tiene más de 2000 caracteres."
expect_text "${LONG_TEXT}"
fill text $'A mí también me pasa, @vecina.\r\n\r\nPrueba '"${run}"
press
expect_written comentario-publicado "Tu comentario fue publicado."
comment="${E2E_COMMENT}"
look_within_comment "${comment}"
expect_page '<div class="comment-text"><p>A mí también me pasa, @vecina.</p><p>Prueba '"${run}"'</p>' 'text of the Comment'
open_page "/buscar?q=${run}"
look_within "${CARD[@]}"
expect_page "<a href=\"${problem}#comentarios\">1 comentario</a>" "\"1 comentario\" on the Problem's card"
pass

check "a Member answers the Comment from the form folded under it, which a refusal opens with the text in it"
open_page "${problem}"
look_within_reply_form "${comment}" folded
expect_page "${REMINDER}" 'reminder under the form'
expect_text ""
fill text "${LONG_TEXT}"
press
expect_location "^${problem}\\?error=comentario-largo&responder=${comment}&text=[^#]+#responder-${comment}\$"
follow
page_body="${E2E_BODY}"
expect_open_forms 1
look_within_reply_form "${comment}" open
expect_reason "El comentario tiene más de 2000 caracteres."
expect_text "${LONG_TEXT}"
fill text "Una respuesta de la prueba ${run}"
E2E_BODY="${page_body}"
look_within_new_comment
[[ "${E2E_BODY}" != *'role="alert"'* ]] || fail "the form at the end says why the Reply was refused"
press
expect_written respuesta-publicada "Tu respuesta fue publicada."
reply="${E2E_COMMENT}"
look_within "<li id=\"comentario-${comment}\">" '</ol>' "Replies to the Comment ${comment}"
expect_page "<li id=\"comentario-${reply}\">" 'Reply under the Comment'
pass

check "a Member answers the Reply too, refused at 2 a minute with the text in its open form, and it hangs under the same Comment"
open_page "${problem}"
look_within_reply_form "${reply}" folded
expect_page "${REMINDER}" 'reminder under the form'
read_form text
fill text "Otra respuesta de la prueba ${run}"
press
expect_location "^${problem}\\?error=limite-comentarios-minuto&responder=${reply}&minutos=1&text=[^#]+#responder-${reply}\$"
follow
expect_open_forms 1
look_within_reply_form "${reply}" open
expect_reason "Acabas de escribir varios comentarios. Espera un minuto antes de enviar otro."
expect_text "Otra respuesta de la prueba ${run}"
age_comments 15
press
expect_written respuesta-publicada "Tu respuesta fue publicada."
look_within "<li id=\"comentario-${comment}\">" '</ol>' "Replies to the Comment ${comment}"
expect_page "<li id=\"comentario-${E2E_COMMENT}\">" 'Reply to the Reply, under the same Comment'
pass

# Narrows the edit page fetched last to its form.
look_within_edit_form() {
    look_within '<form class="form comment-form"' '</form>' 'edit form of the Comment'
}

check "a Member edits a Comment from its thread, refused first when it is blank or too long, with its text kept, and it shows \"editado\""
open_page "${problem}"
comment_edit_page="${problem}/comentarios/${comment}/editar"
expect_page "<a href=\"${comment_edit_page}\">Editar</a>" "\"Editar\" of the Comment ${comment}"
look_within_comment "${comment}"
[[ "${E2E_BODY}" != *'editado el'* ]] || fail "the Comment ${comment} shows \"editado\" before any edit"
open_page "${comment_edit_page}"
expect_page '<h1>Editar tu comentario</h1>' 'heading'
expect_page "<a href=\"${problem}#comentario-${comment}\">Cancelar</a>" '"Cancelar" back to the Comment'
look_within_edit_form
expect_page "${REMINDER}" 'reminder under the form'
expect_text $'A mí también me pasa, @vecina.\n\nPrueba '"${run}"
fill text $' \r\n '
press
expect_location "^${comment_edit_page}\\?error=comentario-vacio&text=[^#]+\$"
follow
look_within_edit_form
expect_reason "Escribe tu comentario."
expect_text $' \r\n '
fill text "${LONG_TEXT}"
press
expect_location "^${comment_edit_page}\\?error=comentario-largo&text=[^#]+\$"
follow
look_within_edit_form
expect_reason "El comentario tiene más de 2000 caracteres."
expect_text "${LONG_TEXT}"
fill text "Ya no me pasa. Prueba ${run}"
press
expect_location "^${problem}\\?aviso=comentario-editado#comentario-${comment}\$"
follow
expect_page '<p class="form-status" role="status">Tu comentario fue editado.</p>' 'notice at the head of the thread'
look_within_comment "${comment}"
expect_page 'editado el <time' '"editado" with its date'
expect_page "<div class=\"comment-text\"><p>Ya no me pasa. Prueba ${run}</p>" 'text as edited'
pass

check "a Reply saved with the text it had shows no \"editado\", and with another it does"
open_page "${problem}/comentarios/${reply}/editar"
look_within_edit_form
expect_text "Una respuesta de la prueba ${run}"
press
expect_location "^${problem}\\?aviso=comentario-editado#comentario-${reply}\$"
follow
look_within_comment "${reply}"
[[ "${E2E_BODY}" != *'editado el'* ]] || fail "the Reply ${reply} shows \"editado\" though nothing changed"
for text in "Una respuesta corregida ${run}" "Una respuesta de la prueba ${run}"; do
    open_page "${problem}/comentarios/${reply}/editar"
    look_within_edit_form
    read_form text
    fill text "${text}"
    press
    follow
    look_within_comment "${reply}"
    expect_page 'editado el <time' '"editado" with its date'
    expect_page "<p>${text}</p>" 'text as edited'
done
pass

check "the edit page says that a refusal that no longer holds can be sent again, fills in the stored text when none came back, and shows an unknown refusal at the top"
open_page "${comment_edit_page}?error=comentario-bloqueado&text=Hola"
look_within_edit_form
expect_reason "Cuando lo enviaste no se podía guardar, pero ahora sí: vuelve a guardarlo."
expect_text "Hola"
open_page "${comment_edit_page}?error=comentario-largo&incompleto=1"
look_within_edit_form
expect_reason "El comentario tiene más de 2000 caracteres."
expect_page 'Lo que escribiste era demasiado largo para traerlo de vuelta.' 'line on a text left out'
expect_text "Ya no me pasa. Prueba ${run}"
expect_unknown_refusal "${comment_edit_page}?error=no-existe"
pass

check "the text of a Comment already there comes back with a link to it"
open_page "${problem}"
look_within_reply_form "${comment}" folded
read_form text
fill text "Una respuesta de la prueba ${run}"
press
expect_location "^${problem}\\?error=comentario-repetido&responder=${comment}&comentario=${reply}&text="
follow
look_within_reply_form "${comment}" open
expect_reason "<a href=\"${problem}/comentarios/${reply}\">Ya escribiste este comentario.</a>"
pass

check "a refusal that no longer holds says that the text can be sent again, one with a text left out says so, and an unknown one shows at the top alone"
open_page "${problem}?error=limite-comentarios-diario&responder=${comment}&horas=3&text=Hola"
look_within_reply_form "${comment}" open
expect_reason "Cuando lo enviaste no se podía publicar, pero ahora sí: vuelve a enviarlo."
expect_text "Hola"
open_page "${problem}?error=comentario-largo&incompleto=1"
look_within_new_comment
expect_reason "El comentario tiene más de 2000 caracteres."
expect_page 'Lo que escribiste era demasiado largo para traerlo de vuelta.' 'line on a text left out'
expect_unknown_refusal "${problem}?error=no-existe&responder=${comment}&text=Hola"
expect_open_forms 0
# The form it names is not on the page, so the text shows at the end.
open_page "${problem}?error=respuestas-completas&responder=1&text=Hola"
look_within_new_comment
expect_reason "El comentario al que respondías ya no está disponible."
expect_text "Hola"
pass

check "a Reply whose Comment is gone comes back in the form at the end of the thread, with its text"
open_page "${problem}"
look_within_reply_form "${reply}" folded
read_form text
fill text "Una respuesta tardía ${run}"
"${E2E_COMPOSE[@]}" exec -T prod backend comment remove --number "${comment}" --reason spam --with-replies >/dev/null ||
    fail "'backend comment remove' failed in the prod container"
press
expect_location "^${problem}\\?error=comentario-no-disponible&text=[^#]+#comentar\$"
follow
look_within_new_comment
expect_reason "El comentario al que respondías ya no está disponible."
expect_text "Una respuesta tardía ${run}"
pass

check "a Comment with 100 Replies shows its sentence in place of every \"Responder\" under it, over the text of one refused for it"
open_page /problemas/11
full_thread="${E2E_PAGE}"
expect_full_thread
full_comment="$(comments_shown)"
full_comment="${full_comment%% *}"
look_within_new_comment
open_page "${full_thread}?error=respuestas-completas&responder=${full_comment}&text=Hola"
look_within "<div id=\"responder-${full_comment}\"" '</textarea>' 'place of the form'
expect_reason "${FULL}"
expect_page '>Hola</textarea>' 'text refused'
pass

check "a Member writes a Comment under a Solution, refused first when it is blank, and lands on it, and the Solution's card counts it"
open_page /soluciones/3
commented_solution="${E2E_PAGE}"
look_within_new_comment
expect_text ""
press
expect_location "^${commented_solution}\\?error=comentario-vacio#comentar\$"
follow
look_within_new_comment
expect_reason "Escribe tu comentario."
read_form text
fill text "Prueba bajo una Solución ${run}"
press
expect_location "^${commented_solution}\\?aviso=comentario-publicado#comentario-([1-9][0-9]*)\$"
solution_comment="${BASH_REMATCH[1]}"
follow
expect_page '<p class="form-status" role="status">Tu comentario fue publicado.</p>' 'notice at the head of the thread'
look_within_comment "${solution_comment}"
expect_page "Prueba bajo una Solución ${run}" 'text of the Comment'
open_page /soluciones
look_within 'id="solucion-3"' '</article>' "card of Solution 3"
expect_page "<a href=\"${commented_solution}#comentarios\">1 comentario</a>" "\"1 comentario\" on the Solution's card"
pass

check "a Member removes a Comment from the thread, told how many Replies stay and Votes go, whose Reply stays under a line with nothing of theirs, and then the Reply"
age_comments 15
open_page "${commented_solution}"
look_within_reply_form "${solution_comment}" folded
read_form text
fill text "Una respuesta que se queda ${run}"
press
expect_location "^${commented_solution}\\?aviso=respuesta-publicada#comentario-([1-9][0-9]*)\$"
solution_reply="${BASH_REMATCH[1]}"
follow
# The next check sends one more, and a removed one still counts among the 2 a minute.
age_comments 15
expect_page "<a href=\"${commented_solution}/comentarios/${solution_comment}/eliminar\">Eliminar</a>" "\"Eliminar\" of the Comment ${solution_comment}"
expect_comment_removal "${commented_solution}/comentarios/${solution_comment}" "Tiene 1 respuesta, que se queda. No se puede deshacer."
store_votes_on_comment "${solution_comment}" vecina tendera
expect_comment_removal "/perfil/comentarios/${solution_comment}" "Tiene 1 respuesta, que se queda. Tiene 2 votos, que se borran. No se puede deshacer."
expect_comment_removal "${commented_solution}/comentarios/${solution_comment}" "Tiene 1 respuesta, que se queda. Tiene 2 votos, que se borran. No se puede deshacer."
expect_page "<a href=\"${commented_solution}#comentario-${solution_comment}\">Cancelar</a>" '"Cancelar" back to the Comment'
read_form post
press
expect_location "^${commented_solution}\\?aviso=comentario-eliminado#comentarios\$"
follow
expect_page '<p class="form-status" role="status">Tu comentario fue eliminado.</p>' 'notice at the head of the thread'
[[ "${E2E_BODY}" != *"Prueba bajo una Solución ${run}"* ]] || fail "${E2E_PAGE} still shows the text removed"
look_within "<li id=\"comentario-${solution_comment}\">" '<ol class="replies">' "place of the Comment ${solution_comment}"
expect_page '<p class="comment-gone">Comentario eliminado</p>' 'line "Comentario eliminado"'
[[ "${E2E_BODY}" != *'<a '* && "${E2E_BODY}" != *'<time'* && "${E2E_BODY}" != *'avatar-circle'* ]] ||
    fail "the place of the Comment ${solution_comment} shows a link, a date or an Avatar"
store_votes_on_comment "${solution_reply}" vecina
expect_comment_removal "/perfil/comentarios/${solution_reply}" "Tiene 1 voto, que se borra. No se puede deshacer."
expect_comment_removal "${commented_solution}/comentarios/${solution_reply}" "Tiene 1 voto, que se borra. No se puede deshacer."
read_form post
press
follow
expect_page '<p class="form-status" role="status">Tu comentario fue eliminado.</p>' 'notice at the head of the thread'
expect_page '>0 comentarios</h2>' 'count of no Comments'
[[ "${E2E_BODY}" != *'class="comment-gone"'* ]] || fail "${E2E_PAGE} keeps a line for the Comment ${solution_comment}"
pass

check "a Comment and a Reply sent from a thread read newest first land back in that order, each refused first where it was sent from"
newest_first="${long_thread}?orden=recientes"
open_page "${newest_first}&pagina=2"
look_within_new_comment
read_form text
expect_field orden recientes
fill text $' \r\n '
press
expect_location "^${newest_first/\?/\\?}&pagina=2&error=comentario-vacio&text=[^#]+#comentar\$"
follow
expect_thread_order "${long_thread}" recientes "29 28 27"
look_within_new_comment
expect_reason "Escribe tu comentario."
read_form text
fill text "El más reciente ${run}"
press
expect_location "^${newest_first/\?/\\?}&aviso=comentario-publicado#comentario-([1-9][0-9]*)\$"
newest="${BASH_REMATCH[1]}"
follow
expect_page '<p class="form-status" role="status">Tu comentario fue publicado.</p>' 'notice at the head of the thread'
expect_thread_order "${long_thread}" recientes "${newest} $(seq -s ' ' 49 -1 31)"
# The Reply is the third of the minute, a removed one included.
age_comments 15
open_page "${newest_first}&pagina=2"
look_within_reply_form 29 folded
read_form text
expect_field orden recientes
fill text $' \r\n '
press
expect_location "^${newest_first/\?/\\?}&pagina=2&error=comentario-vacio&responder=29&text=[^#]+#responder-29\$"
follow
expect_thread_order "${long_thread}" recientes "30 29 28 27"
look_within_reply_form 29 open
expect_reason "Escribe tu comentario."
read_form text
fill text "Una respuesta desde los más recientes ${run}"
press
expect_location "^${newest_first/\?/\\?}&pagina=2&aviso=respuesta-publicada#comentario-([1-9][0-9]*)\$"
newest="${BASH_REMATCH[1]}"
follow
expect_thread_order "${long_thread}" recientes "30 29 ${newest} 28 27"
forget_long_thread_writing
pass

# Said in place of the form at the end and of each "Responder" of the seed's Problem 1, whose pills stay.
expect_commenting_closed() {
    [[ "${E2E_BODY}" != *'>Responder<'* && "${E2E_BODY}" != *'/replies"'* && "${E2E_BODY}" != *'/comments" method="post"'* ]] ||
        fail "${E2E_PAGE} shows a form"
    local number
    for number in 1 2 3 4 5 6 11; do
        expect_page "<div id=\"responder-${number}\" class=\"reply-closed\"><p class=\"comment-closed\">$1" "sentence in place of \"Responder\" under ${number}"
    done
    # The 8 is under a Hidden Comment, where nobody writes, whoever they are.
    [[ "${E2E_BODY}" != *'id="responder-8"'* ]] || fail "${E2E_PAGE} shows a place for a form under 8"
    expect_page "<div id=\"comentar\" class=\"new-comment\"><p class=\"comment-closed\">$1" 'sentence in place of the form at the end'
    expect_comment_pills 9
}

check "a Member who wrote 10 Comments on their first day reads the limit and its wait in place of the form and of every \"Responder\", with the text of one refused for it"
open_page "${problem}"
look_within_new_comment
read_form text
fill text "Uno más ${run}"
run_sql "INSERT INTO removed_comments (number, post_kind, post_number, written_at, removed_at, posted_by)
         SELECT -(${run} * 10 + n), 'problem', ${number}, now() - interval '3 hours', now(), members.id
         FROM generate_series(1, 7) AS n, members WHERE username = '${username}'" "filling the day of the run's Member"
press
expect_location "^${problem}\\?error=limite-comentarios-primer-dia&horas=21&text=[^#]+#comentar\$"
follow
FIRST_DAY="En tu primer día puedes escribir 10 comentarios. Podrás escribir otro en 21 horas."
look_within '<div id="comentar"' '</textarea>' 'place of the form'
expect_reason "${FIRST_DAY}"
expect_page ">Uno más ${run}</textarea>" 'text refused'
open_page "${COMMENTED_PROBLEM}"
expect_commenting_closed "${FIRST_DAY}</p>"
run_sql "DELETE FROM removed_comments USING members
         WHERE posted_by = members.id AND username = '${username}'" "forgetting the Comments of the run's Member"
pass

# Moves the consent of the run's Member $1 versions, -1 back to the Privacy notice before the one
# in force, 1 forward again. No command moves a consent, so it is written in the `prod-db`
# container, as a Member who consented before a material change to the notice would hold it.
move_consent() {
    local moved
    moved="$("${E2E_COMPOSE[@]}" exec -T prod-db psql -U postgres -d problem_repo -v ON_ERROR_STOP=1 -qtA \
        -c "UPDATE members SET consent_version = consent_version + ($1) WHERE username_folded = '${username}' RETURNING consent_version")" ||
        fail "moving the consent of ${username} failed in the prod-db container"
    [[ -n "${moved}" ]] || fail "no Member ${username} to move the consent of"
}

# The page fetched last is that of the Post at $1, whose poster, the reader, is on an older consent: it asks
# them to accept the Privacy notice in force in place of the form at the end of the thread, has no form under
# any Comment, and still shows the text $3 of their own, $2, with its links, and the Post's "Eliminar".
expect_consent_asked_first() {
    [[ "${E2E_PAGE}" == "$1" ]] || fail "$1 sent its poster, on an older consent, to ${E2E_PAGE}"
    [[ "${E2E_BODY}" != *'>Responder<'* && "${E2E_BODY}" != *'id="responder-'* && "${E2E_BODY}" != *'/replies"'* && "${E2E_BODY}" != *'/comments" method="post"'* ]] ||
        fail "$1 shows a form to a Member on an older consent"
    expect_page '<div id="comentar" class="new-comment"><p class="comment-closed">Cambiamos el Aviso de privacidad. Para comentar, primero <a href="/privacidad/aceptar">acepta el aviso vigente</a>.</p>' 'sentence in place of the form at the end'
    expect_page "<li id=\"comentario-$2\">" "Comment $2"
    expect_page "$3</p>" "text of the Comment $2"
    expect_comment_pill "$2" "Votar: merece leerse" 0
    local link
    for link in editar:Editar eliminar:Eliminar reportar:Reportar; do
        expect_page "<a href=\"$1/comentarios/$2/${link%:*}\">${link#*:}</a>" "\"${link#*:}\" of the Comment $2"
    done
    expect_page "<a href=\"$1/eliminar\">Eliminar</a>" '"Eliminar" of the Post'
}

check "a Member on an older consent finds no form in the thread of their own Problem and Solution, but the way to accept the Privacy notice, and every \"Eliminar\", is sent there by a form left open, and finds the forms again once they accept"
# Written straight to the database, so that the limits by the minute count none of the run's.
own_problem_comment="$(run_sql "INSERT INTO comments (id, problem_id, text, posted_by, written_at)
    SELECT gen_random_uuid(), problems.id, 'Bajo mi problema', members.id, now() - interval '1 hour' FROM problems, members
    WHERE problems.number = ${number} AND username = '${username}' RETURNING number" "writing a Comment under the run's Problem")"
own_solution_comment="$(run_sql "INSERT INTO comments (id, solution_id, text, posted_by, written_at)
    SELECT gen_random_uuid(), solutions.id, 'Bajo mi solución', members.id, now() - interval '1 hour' FROM solutions, members
    WHERE solutions.number = ${solution_number} AND username = '${username}' RETURNING number" "writing a Comment under the run's Solution")"
open_page "${problem}"
look_within_new_comment
read_form text
fill text "Con el aviso anterior ${run}"
move_consent -1
press
expect_location '^/privacidad/aceptar$'
open_page "${problem}"
expect_consent_asked_first "${problem}" "${own_problem_comment}" "Bajo mi problema"
[[ "${E2E_BODY}" != *"Con el aviso anterior ${run}"* ]] || fail "${problem} shows a Comment sent on an older consent"
open_page "${solution_page}"
expect_consent_asked_first "${solution_page}" "${own_solution_comment}" "Bajo mi solución"
open_page /privacidad/aceptar
read_form accepts_privacy_notice
tick accepts_privacy_notice
press
expect_location '^/$'
for thread in "${problem} ${own_problem_comment}" "${solution_page} ${own_solution_comment}"; do
    open_page "${thread% *}"
    look_within_new_comment
    open_page "${thread% *}"
    look_within_reply_form "${thread#* }" folded
done
run_sql "DELETE FROM comments WHERE number IN (${own_problem_comment}, ${own_solution_comment})" "forgetting the Comments under the run's own Posts"
pass

check "a Blocked Member's press of a pill on the list is refused, and the list says so"
"${E2E_COMPOSE[@]}" exec -T prod backend member block --username "${username}" --reason spam >/dev/null ||
    fail "'backend member block' failed in the prod container"
open_page /problemas
look_within "${CARD[@]}"
read_form desde
press
expect_location "^/problemas\\?error=voto-bloqueado#problema-${number}\$"
follow
expect_page "No se contó tu voto: tu acceso para publicar y votar está bloqueado." "notice that the Vote was not counted"
expect_pill Votar "Votar (0 votos)"
pass

check "a Blocked Member's press of a pill on the home page is refused, and the home page says so"
press_home_pill solutions solucion "?error=voto-bloqueado"
expect_page "No se contó tu voto: tu acceso para publicar y votar está bloqueado." "notice that the Vote was not counted"
pass

check "the home page and both lists show one generic line at their top for an unknown error, and nothing for an unknown aviso"
for page in / /problemas /soluciones; do
    expect_unknown_refusal "${page}?error=no-existe"
    open_page "${page}?aviso=no-existe"
    [[ "${E2E_BODY%%<h1>*}" != *'class="form-'* ]] || fail "${page} shows a notice for an unknown aviso"
done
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

check "a Blocked Member's press of a Solution's pill is refused, on a narrowed list and on its page, and each says so"
open_page "/soluciones?categoria=movilidad&orden=votos"
look_within_solution_numbered 4
read_form desde
press
[[ "$(location_path "${E2E_LOCATION}")" == "/soluciones?categoria=movilidad&orden=votos&error=voto-bloqueado#solucion-4" ]] ||
    fail "the refusal went to ${E2E_LOCATION}"
follow
expect_page "No se contó tu voto: tu acceso para publicar y votar está bloqueado." "notice that the Vote was not counted"
look_within_solution_numbered 4
expect_solution_pill "Votar: merece usarse" 3
open_page "${UNCATEGORISED}"
look_within "${HEADING[@]}"
read_form
press
expect_location "^${UNCATEGORISED}\\?error=voto-bloqueado\$"
follow
[[ "${E2E_BODY%%<p class=\"back-link\">*}" == *"No se contó tu voto: tu acceso para publicar y votar está bloqueado."* ]] ||
    fail "${E2E_PAGE} shows no notice that the Vote was not counted above the back link"
expect_solution_pill "Votar: merece usarse" 2
pass

check "a Blocked Member's press of a Comment's pill is refused, on the page that holds it in the order read, and the head of the thread says so once"
for pressed in "${COMMENTED_PROBLEM} 1 1 ${COMMENTED_PROBLEM}?" "${long_thread}?pagina=2 48 0 ${long_thread}?pagina=2&" \
    "${long_thread}?orden=recientes&pagina=2 29 0 ${long_thread}?orden=recientes&pagina=2&"; do
    read -r page voted votes back <<<"${pressed}"
    press_comment_pill "${page}" "${voted}" "${back}error=voto-comentario-bloqueado#comentarios"
    [[ "$(grep -o '>No se contó tu voto' <<<"${E2E_BODY}" | wc -l)" == 1 ]] || fail "${E2E_PAGE} does not say once that the Vote was not counted"
    expect_comment_pill "${voted}" "Votar: merece leerse" "${votes}"
    look_within '<section class="comment-thread" id="comentarios"' '<ol class="comments">' 'head of the thread'
    expect_page 'No se contó tu voto: tu acceso para publicar y votar está bloqueado. Escríbenos a <a href="mailto:' "notice that the Vote was not counted"
done
pass

check "a Blocked Member reads the sentence posting shows in the block \"Proponer una Solución\", in place of the field"
open_page "${problem}"
look_within "${PROPOSING[@]}"
expect_page "<p>Tu acceso para publicar está bloqueado. Escríbenos a " "sentence that posting is blocked"
expect_no_proposing_field "a Blocked Member"
pass

check "a Blocked Member reads the same sentence in the block of a Solution's page, in place of the search"
open_page "/soluciones/2-buses-en-vivo?q=turnos"
expect_no_problem_search "a Blocked Member"
expect_page "<p>Tu acceso para publicar está bloqueado. Escríbenos a " "sentence that posting is blocked"
pass

check "a Blocked Member reads that they may not comment in place of the form of a thread and of every \"Responder\""
open_page "${COMMENTED_PROBLEM}"
expect_commenting_closed "No puedes comentar: tu acceso para publicar y comentar está bloqueado. Escríbenos a <a href=\"mailto:"
pass

check "a Blocked Member reads that they may not edit in place of the form of their Comment, over the text refused"
blocked_comment="$(run_sql "INSERT INTO comments (id, problem_id, text, posted_by, written_at)
    SELECT gen_random_uuid(), problems.id, 'De antes', members.id, now() FROM problems, members
    WHERE problems.number = 1 AND username = '${username}' RETURNING number" "writing a Comment of the run's Member")"
open_page "${COMMENTED_PROBLEM}/comentarios/${blocked_comment}/editar?error=comentario-bloqueado&text=Hola"
expect_page 'role="alert">No puedes editar: tu acceso para publicar, comentar y editar está bloqueado. Escríbenos a <a href="mailto:' 'sentence of the block'
expect_page '>Hola</textarea>' 'text refused'
[[ "${E2E_BODY}" != *'action="/api/v1/comments/'* ]] || fail "${E2E_PAGE} shows the form"
pass

# The page fetched last is the list of the run's Member, just after a removal.
expect_removed_from_the_list() {
    expect_location '^/perfil/comentarios\?aviso=comentario-eliminado$'
    follow
    [[ "${E2E_PAGE}" == "/perfil/comentarios?aviso=comentario-eliminado" ]] || fail "the removal landed on ${E2E_PAGE}"
    expect_page '<p class="form-status" role="status">Tu comentario fue eliminado.</p>' 'notice over the list'
    [[ "${E2E_BODY}" != *"/perfil/comentarios/$1/eliminar"* ]] || fail "${E2E_PAGE} still lists the Comment $1"
}

check "a Blocked Member on an older consent opens their list from the leave confirmation and removes from it a Comment under somebody else's Hidden Solution, of which it says nothing"
unseen_place_comment="$(run_sql "INSERT INTO comments (id, solution_id, text, posted_by, written_at)
    SELECT gen_random_uuid(), solutions.id, 'Bajo una oculta', members.id, now() FROM solutions, members
    WHERE solutions.number = 6 AND username = '${username}' RETURNING number" "writing a Comment of the run's Member under a Hidden Solution")"
move_consent -1
open_page /perfil/dejar
expect_page 'Escribiste <a href="/perfil/comentarios">2 comentarios</a>.</li>' 'count of 2 Comments, a link to the list'
open_page /perfil/comentarios
[[ "${E2E_PAGE}" == /perfil/comentarios ]] || fail "the list led a Member on an older consent to ${E2E_PAGE}"
look_within_own_comment "${unseen_place_comment}"
expect_page '<span>en una publicación que ya no está visible</span>' 'sentence in place of the title'
[[ "${E2E_BODY}" != *'>Editar<'* && "${E2E_BODY}" != *'/soluciones/'* ]] || fail "the list offers an edit or a link under a Hidden Solution"
store_votes_on_comment "${unseen_place_comment}" vecina tendera ciclista
expect_comment_removal "/perfil/comentarios/${unseen_place_comment}" "Tiene 3 votos, que se borran. No se puede deshacer."
[[ "${E2E_BODY%%</main>*}" != *'/soluciones/'* ]] || fail "${E2E_PAGE} links to the Hidden Solution"
read_form page
press
expect_removed_from_the_list "${unseen_place_comment}"
pass

check "the same Member removes another from its Post's confirmation page and returns to the list too, while an edit sends them to accept the notice in force"
expect_redirect "${COMMENTED_PROBLEM}/comentarios/${blocked_comment}/editar" 307 /privacidad/aceptar
expect_comment_removal "${COMMENTED_PROBLEM}/comentarios/${blocked_comment}" "No se puede deshacer."
read_form post
press
expect_removed_from_the_list "${blocked_comment}"
expect_page 'No tienes ningún comentario' 'line of an empty list'
pass

check "the same Member is told what changed in the Privacy notice, is refused with the box unticked, accepts it, and is not asked again"
open_page "${COMMENTED_PROBLEM}"
[[ "${E2E_PAGE}" == /privacidad/aceptar ]] || fail "${COMMENTED_PROBLEM} sent a Member on an older consent to ${E2E_PAGE}"
expect_page ': ahora los Miembros pueden escribir comentarios, y más adelante podrán votar por ellos, mencionar a otros Miembros y recibir notificaciones en el sitio. Para seguir' 'sentence of what changed'
expect_page "${WHAT_IS_PUBLIC}" "box that says the Comments are public and others can mention them"
expect_page '<a href="/perfil/dejar">No acepto</a>' 'link "No acepto"'
read_form accepts_privacy_notice
press
expect_location '^/privacidad/aceptar\?error=casilla$'
follow
expect_page 'role="alert">Marca la casilla para aceptar el aviso.</p>' 'sentence "Marca la casilla para aceptar el aviso."'
read_form accepts_privacy_notice
tick accepts_privacy_notice
press
expect_location '^/$'
follow
[[ "${E2E_PAGE}" == / ]] || fail "accepting the notice led to ${E2E_PAGE}"
open_page "${COMMENTED_PROBLEM}"
[[ "${E2E_PAGE}" == "${COMMENTED_PROBLEM}" ]] || fail "a Member who accepted the notice was sent on to ${E2E_PAGE}"
[[ "${E2E_BODY}" != *"id=\"comentario-${blocked_comment}\""* ]] || fail "${E2E_PAGE} still shows the Comment ${blocked_comment}"
pass

check "a Blocked Member reads the same sentence at /publicar/solucion, in place of the field"
open_page /publicar/solucion
expect_page "<p>Tu acceso para publicar está bloqueado. Escríbenos a " "sentence that posting is blocked"
expect_no_first_step_field "a Blocked Member"
pass

check "a Blocked Member whose undoing found the Solution gone reads so at the top of the Problem's page"
open_page "${problem}?error=desenlazar-no-disponible"
expect_withdraw_unavailable
pass

check "a Blocked Member's edit page shows the block in place of the form"
open_page "${edit_page}"
expect_page "<p>No puedes editar: tu acceso para publicar, votar y editar está bloqueado." "notice that editing is blocked"
[[ "${E2E_BODY}" != *'name="title"'* ]] || fail "${edit_page} shows a Blocked Member the form"
open_page "${solution_page}/editar?error=bloqueado"
expect_page '<h2>No se guardaron tus cambios</h2>' 'heading "No se guardaron tus cambios"'
expect_page "<p>No puedes editar: tu acceso para publicar, votar y editar está bloqueado." "notice that editing is blocked"
expect_page "<a href=\"${solution_page}\">Volver a la Solución</a>" 'link back to the Solution'
[[ "${E2E_BODY}" != *'name="where_to_use"'* ]] || fail "${solution_page}/editar shows a Blocked Member the form"
pass

check "a Blocked Member's /perfil shows the block in place of the file control, and \"Quitar la foto\" still removes the Avatar"
open_page /perfil
expect_page "${AVATAR_BLOCKED}" 'sentence that a Blocked Member cannot change their Avatar'
[[ "${E2E_BODY}" != *'name="file"'* ]] || fail "/perfil shows a Blocked Member the file control"
expect_page "<img class=\"avatar\" src=\"${avatar}\"" "circle of ${avatar}"
expect_member_header "" "${avatar}"
remove_avatar
expect_page "${AVATAR_BLOCKED}" 'sentence that a Blocked Member cannot change their Avatar'
[[ "${E2E_BODY}" != *'>Quitar la foto</button>'* ]] || fail "/perfil shows \"Quitar la foto\" once the Avatar is removed"
expect_no_avatar "a Blocked Member who removed theirs"
expect_member_header "" ""
pass

check "another Member casts a Vote from the card on its poster's Public page and lands on the Problem's page"
put_session_aside
browse_as other
open_page "${public_page}"
look_within "${CARD[@]}"
read_form
! form_has desde || fail "the pill on ${public_page} sends desde=${E2E_FORM_VALUES[${E2E_FIELD}]}"
press
expect_location "^${problem}\$"
follow
# The Vote its poster's confirmation page counts.
expect_problem_pills "Quitar mi voto" 1 "${VOTED}"
pass

# The part of the page fetched last says the limit of checks, with its wait.
expect_checks_used_up() {
    [[ "${E2E_BODY}" =~ \<p\>Hoy\ ya\ comprobaste\ 20\ repositorios,\ que\ es\ el\ límite\ diario\.\ Podrás\ comprobar\ otro\ en\ [1-9][0-9]*\ horas\.\</p\> ]] ||
        fail "${E2E_PAGE} does not say the limit of checks with its wait"
}

# A check is counted whatever its host answers, so a missing Repository's address spends them.
check "a Member who used up the day's 20 checks reads why the last address was refused, and the limit with its wait in place of the field"
open_page "${problem}"
read_form repository
fill repository "https://github.com/minka-ec/no-existe"
for _ in $(seq 20); do
    press
    expect_location "^${problem}\\?error=repositorio-no-encontrado#proponer\$"
    follow
    [[ "${E2E_BODY}" == *'name="repository"'* ]] || break
done
look_within "${PROPOSING[@]}"
expect_no_proposing_field "a Member with no check left"
expect_page "role=\"alert\">${NOT_FOUND}</p>" 'sentence about the last address'
expect_checks_used_up
[[ "${E2E_BODY}" != *'Pega la dirección'* ]] || fail "${E2E_PAGE} shows the hint with no field"
press
expect_location "^${problem}\\?error=limite-comprobaciones&horas=[1-9][0-9]*#proponer\$"
follow
look_within "${PROPOSING[@]}"
[[ "$(grep -oF 'Hoy ya comprobaste 20 repositorios' <<<"${E2E_BODY}" | wc -l)" == 1 ]] ||
    fail "${E2E_PAGE} does not say the limit of checks once"
pass

check "the same Member reads the limit and its wait at /publicar/solucion in place of the field, under why the last address was refused, and the form of a Repository already checked still opens"
open_page "/publicar/solucion?error=repositorio-no-encontrado"
expect_no_first_step_field "a Member with no check left"
expect_page "role=\"alert\">${NOT_FOUND}</p>" 'sentence about the last address'
expect_checks_used_up
open_page "${standalone_form}"
[[ "${E2E_PAGE}" == "${standalone_form}" ]] || fail "${standalone_form} led to ${E2E_PAGE}"
take_session_back
pass

# The run's number is a word of the title it posted, and of no other Problem's.
check "its poster finds the Problem they posted by a word of its title, and its pill there sends no desde"
open_page "/buscar?q=${run}"
expect_search_counts "${run}" 1 1 problems
look_within "${CARD[@]}"
expect_page ">${edited_title}</a>" "title of Problem ${number}"
read_form
! form_has desde || fail "the pill on ${E2E_PAGE} sends desde=${E2E_FORM_VALUES[${E2E_FIELD}]}"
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

check "a Hidden Problem's thread shows its Blocked poster no form, but the block over the text of a Comment refused for it"
open_page "${problem}"
[[ "${E2E_BODY}" != *'id="comentar"'* ]] || fail "${problem}, Hidden, shows the form or its place"
open_page "${problem}?error=comentario-bloqueado&text=Hola"
look_within '<div id="comentar"' '</textarea>' 'place of the form'
expect_page 'role="alert">No puedes comentar: tu acceso para publicar y comentar está bloqueado.' 'sentence of the block'
expect_page '>Hola</textarea>' 'text refused'
pass

check "a Hidden Problem's page, read by its poster, shows \"Soluciones\" and no block to propose one"
open_page "${problem}"
expect_page '<h2 id="soluciones">Soluciones</h2>' 'heading "Soluciones"'
[[ "${E2E_BODY}" != *'id="proponer"'* ]] || fail "${problem}, Hidden, shows the block \"Proponer una Solución\""
pass

check "a Hidden Problem's page shows its poster its Image, with \"Eliminar esta foto\", and the Image's address answers 404 with no session and 200 with theirs"
expect_page "<a href=\"${image}\"><img src=\"${image}\"" "<img> of ${image}"
expect_page "<span>Foto 1 de 2</span><a href=\"${image_deletion}\">Eliminar esta foto</a>" "\"Foto 1 de 2\" and \"Eliminar esta foto\" leading to ${image_deletion}"
put_session_aside
fetch_picture "${image}"
[[ "${E2E_STATUS}" == 404 ]] || fail "${image}, of a Hidden Problem, answered ${E2E_STATUS} with no session"
take_session_back
fetch_picture "${image}"
expect_served_picture "${image}"
open_page "${image_deletion}"
[[ "${E2E_PAGE}" == "${image_deletion}" ]] || fail "${image_deletion}, Hidden, sent its poster to ${E2E_PAGE}"
expect_page '<h1>Eliminar una foto</h1>' 'heading "Eliminar una foto"'
pass

check "a Hidden Problem is found by no search, its poster's included"
open_page "/buscar?q=${run}"
[[ "${E2E_BODY}" != *"${card}"* ]] || fail "${E2E_PAGE} shows its poster the Hidden Problem ${number}"
# The run's Solution still holds the word, so the page opens on it.
expect_search_counts "${run}" 0 1 solutions
pass

check "a Hidden Problem is marked \"Oculto\" with no pill on its poster's own Public page, and absent from another reader's"
open_page "${public_page}"
expect_page "${OWN_HIDDEN}" "line explaining the mark \"Oculto\""
expect_public_page_counts "${public_page}" 1 1 problems
look_within "${CARD[@]}"
expect_page '<span class="hidden-badge">Oculto</span>' 'badge "Oculto"'
count_pills
[[ "${E2E_PILLS}" == 0 ]] || fail "the Hidden card on ${public_page} shows ${E2E_PILLS} pills"
put_session_aside
browse_as other
open_page "${public_page}"
[[ "${E2E_BODY}" != *"${card}"* ]] || fail "${public_page} lists the Hidden Problem ${number} to another Member"
expect_public_page_counts "${public_page}" 0 1 problems
expect_empty_list "Todavía no ha publicado ningún Problema."
take_session_back
pass

check "a Hidden Problem shows its poster neither \"Editar\" nor \"Agregar una foto\", and both their addresses answer 404"
open_page "${problem}"
expect_no_edit_link "its poster once Hidden"
expect_no_image_link "its poster once Hidden"
for page in "${edit_page}" "${image_form}"; do
    request GET "${page}"
    [[ "${E2E_STATUS}" == 404 ]] || fail "${page}, Hidden, answered its poster ${E2E_STATUS}, not 404"
done
pass

check "a Hidden Problem shows its poster \"Eliminar\" alone on the line of links"
open_page "${problem}"
look_within "${ACTIONS[@]}"
expect_page "<a href=\"${removal_page}\">Eliminar</a>" "\"Eliminar\" leading to ${removal_page}"
[[ "${E2E_BODY}" != *'Reportar este Problema'* ]] || fail "${problem}, Hidden, shows its poster \"Reportar este Problema\""
expect_no_edit_link "its poster once Hidden"
pass

check "/perfil and the leave confirmation still count the Hidden Problem to its poster"
expect_profile_and_leaving_counts "${public_page}" "1 problema" "1 solución"
pass

# The confirmation page's form, which has no field, apart from the header's "Salir".
CONFIRMATION=('<form class="form" action="/api/v1/problems/' '</form>' "confirmation form")

check "the confirmation page names the Problem, counts its Votes and offers \"Cancelar\" back to it"
open_page "${removal_page}"
[[ "${E2E_PAGE}" == "${removal_page}" ]] || fail "${removal_page} sent its Blocked poster to ${E2E_PAGE}"
expect_page "<h1>${edited_title}</h1>" "<h1> with the Problem's title"
expect_page "<p>¿Eliminar este problema? Tiene 1 voto. No se puede deshacer.</p>" "question counting 1 Vote"
expect_page '<meta name="robots" content="noindex, nofollow"/>' 'noindex'
expect_page '>Sí, eliminar</button>' 'button "Sí, eliminar"'
expect_page "<a href=\"${problem}\">Cancelar</a>" "\"Cancelar\" leading to ${problem}"
pass

check "the sitemap lists no confirmation page"
request GET /sitemap.xml
[[ "${E2E_STATUS}" == 200 ]] || fail "/sitemap.xml answered ${E2E_STATUS}"
[[ "${E2E_BODY}" != *'/eliminar<'* ]] || fail "/sitemap.xml lists a confirmation page"
pass

check "a press of the confirmation form left open after the session ended answers 303 to /entrar?destino=problema-${number}"
open_page "${removal_page}"
look_within "${CONFIRMATION[@]}"
read_form
press_without_cookies
expect_location "^/entrar\\?destino=problema-${number}\$"
open_page "${problem}"
expect_page "<h1>${edited_title}</h1>" "<h1> of the Problem, still there"
pass

check "its poster, on an older consent, is still sent from the home page and the list to /privacidad/aceptar, which shows one generic line at its top for an unknown error"
move_consent -1
expect_unknown_refusal '/privacidad/aceptar?error=no-existe'
for page in / "/?aviso=bienvenida" /problemas; do
    open_page "${page}"
    [[ "${E2E_PAGE}" == /privacidad/aceptar ]] || fail "${page} sent a Member on an older consent to ${E2E_PAGE}"
done
pass

check "its Blocked poster, on an older consent, presses \"Sí, eliminar\" on the Hidden Problem and lands on the home page, which says so, and the list no longer has it"
open_page "${removal_page}"
look_within "${CONFIRMATION[@]}"
read_form
press
expect_location "^/\\?aviso=problema-eliminado\$"
follow
[[ "${E2E_PAGE}" == "/?aviso=problema-eliminado" ]] || fail "the removal sent a Member on an older consent on to ${E2E_PAGE}"
expect_page 'role="status">Tu problema fue eliminado.</p>' 'notice "Tu problema fue eliminado."'
put_session_aside
open_page /problemas
take_session_back
[[ "${E2E_BODY}" != *"${card}"* ]] || fail "the list still shows Problem ${number}"
request GET "${problem}"
[[ "${E2E_STATUS}" == 404 ]] || fail "${problem}, removed, answered ${E2E_STATUS}, not 404"
pass

check "a Member on an older consent, with a Solution and no Problem, reaches both lists of their own Public page from the leave confirmation"
expect_leaving_counts "${public_page}" "0 problemas" "1 solución"
open_page "${public_page}"
[[ "${E2E_PAGE}" == "${public_page}" ]] || fail "${public_page} sent its own Member, on an older consent, to ${E2E_PAGE}"
expect_public_page_counts "${public_page}" 0 1 problems
expect_empty_list "Todavía no has publicado ningún Problema."
expect_page '<p><a href="/publicar">Publicar un Problema</a></p>' 'link "Publicar un Problema" under the sentence'
open_page "${public_page}/soluciones"
[[ "${E2E_PAGE}" == "${public_page}/soluciones" ]] || fail "${public_page}/soluciones sent its own Member, on an older consent, to ${E2E_PAGE}"
look_within_solution_card "${solution_page}" "${solution_name}"
open_page "${VECINA}/soluciones"
[[ "${E2E_PAGE}" == /privacidad/aceptar ]] || fail "${VECINA}/soluciones sent a Member on an older consent to ${E2E_PAGE}"
pass

check "its Blocked poster, on an older consent, reaches the Solution's confirmation page but not its edit page"
open_page "${solution_page}/editar"
[[ "${E2E_PAGE}" == /privacidad/aceptar ]] || fail "${solution_page}/editar sent a Member on an older consent to ${E2E_PAGE}"
open_page "${solution_page}"
[[ "${E2E_PAGE}" == "${solution_page}" ]] || fail "${solution_page} sent its poster, on an older consent, to ${E2E_PAGE}"
look_within "${ACTIONS[@]}"
expect_page "<a href=\"${solution_page}/eliminar\">Eliminar</a>" '"Eliminar"'
expect_removal_question "${solution_page}/eliminar" "¿Eliminar esta Solución? Está enlazada con 1 problema. No se puede deshacer."
expect_page "<h1>${solution_name}</h1>" "<h1> with the Solution's name"
pass

check "they press \"Sí, eliminar\" and land on the home page, which says so, and the Solution is gone from its Problem"
look_within '<form class="form" action="/api/v1/solutions/' '</form>' "confirmation form"
read_form
press_without_cookies
expect_location "^/entrar\\?destino=solucion-${solution_number}\$"
press
expect_location "^/\\?aviso=solucion-eliminada\$"
follow
[[ "${E2E_PAGE}" == "/?aviso=solucion-eliminada" ]] || fail "the removal sent a Member on an older consent on to ${E2E_PAGE}"
expect_page 'role="status">Tu Solución fue eliminada.</p>' 'notice "Tu Solución fue eliminada."'
request GET "${solution_page}"
[[ "${E2E_STATUS}" == 404 ]] || fail "${solution_page}, removed, answered ${E2E_STATUS}, not 404"
put_session_aside
open_page "${first_problem}"
[[ "${E2E_BODY}" != *"/soluciones/${solution_number}-"* ]] || fail "${first_problem} still lists the Solution"
take_session_back
move_consent 1
pass

check "once its one Problem and its one Solution are removed, /perfil says their poster posted nothing, and the leave confirmation is as before"
expect_nothing_counted "${public_page}"
pass

check "a Blocked Member on an older consent sees the same Member menu, logs out with its \"Salir\" and lands on the home page, whose header then holds \"Entrar\""
open_page /perfil
expect_member_header "" ""
look_within '<form action="/api/v1/session/logout" method="post">' '</form>' 'form "Salir"'
read_form
press
expect_location '^/$'
follow
expect_logged_out_header ""
pass

echo "e2e: every check passed"
