# shellcheck shell=bash
# The helpers of the site check, `just e2e` (e2e/run.sh sources this file). None of them is about
# one feature: a later spec adds its checks to run.sh with these, pressing each new form from the
# rendered page and following the 303.
#
# They drive the running site as a browser would, with bash and curl only: open a page, read a
# form's action and fields out of it, post exactly those with the Origin the CSRF check compares
# against PUBLIC_ORIGIN, follow the 303, and log in a fresh Member through /entrar. A failing
# check exits non-zero and names itself.
#
# The session and login cookies are `__Host-` and `Secure`, served over http://localhost. Not
# every curl keeps those in its cookie jar, so the helpers carry them themselves, from
# `Set-Cookie` to `Cookie`, as a browser does on localhost.

# The site's origin, without a trailing slash, as PUBLIC_ORIGIN names it, and the Compose
# command that reaches the `prod` container, as an array. run.sh sets both from its arguments.
E2E_URL=""
E2E_COMPOSE=()

# The check running now, which a failure names.
E2E_CHECK="(no check started)"

declare -A E2E_COOKIES=()

# The last response: its status, its Location (empty when it has none) and its body.
E2E_STATUS=""
E2E_LOCATION=""
E2E_BODY=""
# The path of the last page `open_page` or `follow` landed on, after any redirect.
E2E_PAGE=""

# The form `read_form` found: where it goes, `post` or `get` as its method says, whether its
# enctype is `multipart/form-data` (`multipart`) or the default (`urlencoded`), and its fields in
# order. A field's kind is `checkbox` for a box and `radio` for one of the choices that share a
# name, which are sent only when ticked, `hidden` for a
# value the page sets and a person cannot change, `file` for a file control, whose value is the
# path of the file `attach` chose and its type, and `value` for anything a person types into.
# <select> is not read yet: the first form that has one teaches read_fields about it.
E2E_FORM_ACTION=""
E2E_FORM_METHOD=""
E2E_FORM_ENCODING=""
E2E_FORM_NAMES=()
E2E_FORM_VALUES=()
E2E_FORM_KINDS=()
E2E_FORM_TICKED=()
# The form's markup as rendered, where `press_button` finds a button.
E2E_FORM_MARKUP=""
# The index of the field `form_has` found last.
E2E_FIELD=""

E2E_TMP="$(mktemp -d)"
trap 'rm -rf "${E2E_TMP}"' EXIT

# Any failure names the check started last.
check() {
    E2E_CHECK="$*"
}

fail() {
    echo "e2e: FAIL: ${E2E_CHECK}: $*" >&2
    exit 1
}

pass() {
    echo "e2e: ok: ${E2E_CHECK}"
}

# The HTML entities React writes in an attribute or a text, decoded. `&amp;` goes last, so an
# encoded entity is not decoded twice; its `&` is escaped, since bash 5.2 reads a bare one in a
# replacement as the text matched.
html_decode() {
    local text="$1"
    text="${text//&quot;/\"}"
    text="${text//&#x27;/\'}"
    text="${text//&#39;/\'}"
    text="${text//&lt;/<}"
    text="${text//&gt;/>}"
    text="${text//&amp;/\&}"
    printf '%s' "${text}"
}

# The value of an attribute of one tag, decoded; empty when the tag has none. React writes every
# attribute with double quotes.
attribute() {
    local tag="$1" name="$2"
    local pattern="[[:space:]]${name}=\"([^\"]*)\""
    if [[ "${tag}" =~ ${pattern} ]]; then
        html_decode "${BASH_REMATCH[1]}"
    fi
}

# Whether a tag carries an attribute, valued or not (`checked`, `checked=""`).
has_attribute() {
    local tag="$1" name="$2"
    local pattern="[[:space:]]${name}([[:space:]=/>]|$)"
    [[ "${tag}" =~ ${pattern} ]]
}

# The browser's cookies as the `Cookie` header carries them, "name=value; name=value", since a
# cookie's value holds no `;`; empty when it has none.
cookie_header() {
    local cookie="" name
    for name in "${!E2E_COOKIES[@]}"; do
        cookie+="${cookie:+; }${name}=${E2E_COOKIES[${name}]}"
    done
    printf '%s' "${cookie}"
}

# One request, with the browser's cookies; sets E2E_STATUS, E2E_LOCATION and E2E_BODY and keeps
# the cookies the response sets. Any further arguments go to curl.
request() {
    local method="$1" path="$2"
    shift 2
    local cookie
    cookie="$(cookie_header)"
    # A site that stops answering fails the check rather than the CI job's timeout.
    local args=(-sS --max-time 30 -X "${method}" -o "${E2E_TMP}/body" -D "${E2E_TMP}/headers" -w '%{http_code}')
    [[ -n "${cookie}" ]] && args+=(-H "Cookie: ${cookie}")
    E2E_STATUS="$(curl "${args[@]}" "$@" "${E2E_URL}${path}")" ||
        fail "${method} ${path} did not answer"
    E2E_BODY="$(<"${E2E_TMP}/body")"
    read_headers
}

# The headers of the response just received: sets E2E_HEADERS to them, one "name: value" per
# line with the names lowercased, and E2E_LOCATION (empty when it has none), and keeps the
# cookies the response sets.
E2E_HEADERS=""
read_headers() {
    E2E_HEADERS=""
    E2E_LOCATION=""
    local line name value
    while IFS= read -r line; do
        line="${line%$'\r'}"
        [[ "${line}" == *:* ]] || continue
        name="${line%%:*}"
        name="${name,,}"
        value="${line#*:}"
        value="${value# }"
        E2E_HEADERS+="${name}: ${value}"$'\n'
        case "${name}" in
            location) E2E_LOCATION="${value}" ;;
            set-cookie) keep_cookie "${value}" ;;
        esac
    done <"${E2E_TMP}/headers"
}

# Fetches the picture at the path $1, an Image or an Avatar, as an <img> does: GET with the
# browser's cookies, its bytes left out, since a shell variable cannot hold them. Sets
# E2E_STATUS and, through read_headers, E2E_HEADERS.
fetch_picture() {
    local path="$1" cookie
    cookie="$(cookie_header)"
    local args=(-sS --max-time 30 -o /dev/null -D "${E2E_TMP}/headers" -w '%{http_code}')
    [[ -n "${cookie}" ]] && args+=(-H "Cookie: ${cookie}")
    E2E_STATUS="$(curl "${args[@]}" "${E2E_URL}${path}")" || fail "GET ${path} did not answer"
    read_headers
}

# Keeps the cookie a `Set-Cookie` value sets, or forgets it when the value clears it.
keep_cookie() {
    local pair="${1%%;*}" attributes="${1,,}"
    local name="${pair%%=*}" value="${pair#*=}"
    if [[ -z "${value}" || "${attributes}" == *"max-age=0"* ]]; then
        unset 'E2E_COOKIES[${name}]'
    else
        E2E_COOKIES["${name}"]="${value}"
    fi
}

# The path a Location names, which the site's origin may precede.
location_path() {
    local location="$1"
    [[ "${location}" == "${E2E_URL}"* ]] && location="${location#"${E2E_URL}"}"
    [[ "${location}" == /* ]] || fail "the Location ${location} is not on ${E2E_URL}"
    printf '%s' "${location}"
}

# Opens a page as a browser does: GET, following the page's own redirects, and it must end in a
# 200. A fragment is kept across a redirect that names none, as a browser keeps it. Sets E2E_PAGE
# to the path it landed on, its fragment included, and E2E_BODY to the page.
open_page() {
    local path="$1" hops fragment=""
    for hops in 0 1 2 3 4 5; do
        request GET "${path}"
        case "${E2E_STATUS}" in
            200)
                E2E_PAGE="${path}"
                return
                ;;
            30[1278])
                [[ -n "${E2E_LOCATION}" ]] || fail "${path} answered ${E2E_STATUS} with no Location"
                [[ "${path}" == *"#"* ]] && fragment="#${path#*#}"
                path="$(location_path "${E2E_LOCATION}")"
                [[ "${path}" == *"#"* ]] || path+="${fragment}"
                ;;
            *) fail "${path} answered ${E2E_STATUS}" ;;
        esac
    done
    fail "${1} still redirects after $((hops + 1)) redirects"
}

# Reads the first form of the page in E2E_BODY that has a field named $1, or with no $1 the
# first form, such as one with no field that `look_within` narrowed the page to: its action, and
# each field with the value the page rendered (a ticked box only when it is `checked`).
read_form() {
    local field="${1:-}" rest="${E2E_BODY}" form
    local which="the form${field:+ with the field ${field}}"
    while [[ "${rest}" == *"<form"* ]]; do
        rest="${rest#*<form}"
        form="<form${rest%%</form>*}"
        read_fields "${form}"
        if [[ -z "${field}" ]] || form_has "${field}"; then
            E2E_FORM_ACTION="$(attribute "${form%%>*}>" action)"
            [[ -n "${E2E_FORM_ACTION}" ]] || fail "${which} on ${E2E_PAGE} has no action"
            E2E_FORM_MARKUP="${form}"
            E2E_FORM_METHOD="$(attribute "${form%%>*}>" method)"
            [[ "${E2E_FORM_METHOD}" == post || "${E2E_FORM_METHOD}" == get ]] ||
                fail "${which} on ${E2E_PAGE} names no method, post or get"
            # React writes the attribute in its own case, `encType`, as it does `noValidate`.
            case "$(attribute "${form%%>*}>" encType)" in
                "" | application/x-www-form-urlencoded) E2E_FORM_ENCODING=urlencoded ;;
                multipart/form-data) E2E_FORM_ENCODING=multipart ;;
                *) fail "${which} on ${E2E_PAGE} has an enctype press cannot send" ;;
            esac
            [[ "${E2E_FORM_ENCODING}" == urlencoded || "${E2E_FORM_METHOD}" == post ]] ||
                fail "${which} on ${E2E_PAGE} is a multipart form sent with GET"
            return
        fi
    done
    fail "${E2E_PAGE} has no form${field:+ with a field named ${field}}"
}

# The fields of one form's markup: its <input>s and <textarea>s that have a name. A button that has
# one is sent only when it is pressed (press_button).
read_fields() {
    local rest="$1" tag name kind value type
    local pattern='<(input|textarea)([[:space:]][^>]*)?>'
    E2E_FORM_NAMES=()
    E2E_FORM_VALUES=()
    E2E_FORM_KINDS=()
    E2E_FORM_TICKED=()
    while [[ "${rest}" =~ ${pattern} ]]; do
        tag="${BASH_REMATCH[0]}"
        rest="${rest#*"${tag}"}"
        name="$(attribute "${tag}" name)"
        [[ -n "${name}" ]] || continue
        kind=value
        if [[ "${tag}" == "<textarea"* ]]; then
            value="$(html_decode "${rest%%</textarea>*}")"
        else
            value="$(attribute "${tag}" value)"
            type="$(attribute "${tag}" type)"
            case "${type}" in
                checkbox)
                    kind=checkbox
                    [[ -n "${value}" ]] || value=on
                    ;;
                hidden) kind=hidden ;;
                # No file is chosen until `attach` chooses one.
                file) kind="file" ;;
                radio) kind=radio ;;
            esac
        fi
        E2E_FORM_NAMES+=("${name}")
        E2E_FORM_VALUES+=("${value}")
        E2E_FORM_KINDS+=("${kind}")
        if [[ "${kind}" == checkbox || "${kind}" == radio ]] && has_attribute "${tag}" checked; then
            E2E_FORM_TICKED+=(yes)
        else
            E2E_FORM_TICKED+=(no)
        fi
    done
}

# Whether the form read last has a field of that name; sets E2E_FIELD to its index.
form_has() {
    local i
    for i in "${!E2E_FORM_NAMES[@]}"; do
        if [[ "${E2E_FORM_NAMES[${i}]}" == "$1" ]]; then
            E2E_FIELD="${i}"
            return 0
        fi
    done
    return 1
}

# Types a value into a field of the form read last, as a person does; the field must be there.
fill() {
    form_has "$1" || fail "the form posting to ${E2E_FORM_ACTION} has no field named $1"
    [[ "${E2E_FORM_KINDS[${E2E_FIELD}]}" == value ]] ||
        fail "$1 is a ${E2E_FORM_KINDS[${E2E_FIELD}]} field, which a person cannot type into"
    E2E_FORM_VALUES[E2E_FIELD]="$2"
}

# Chooses the file at the path $2 in the file control $1 of the form read last, as a person
# picks one, which the browser sends with the type $3 its name tells.
attach() {
    form_has "$1" || fail "the form posting to ${E2E_FORM_ACTION} has no file field named $1"
    [[ "${E2E_FORM_KINDS[${E2E_FIELD}]}" == file ]] || fail "$1 is not a file field"
    [[ -f "$2" ]] || fail "there is no file $2 to attach"
    E2E_FORM_VALUES[E2E_FIELD]="$2;type=$3"
}

# Finds a box of the form read last and sets E2E_FIELD to its index: the box named $1, or, of
# the boxes that share that name, such as the posting form's Categories, the one whose value is
# $2.
find_box() {
    local i
    for i in "${!E2E_FORM_NAMES[@]}"; do
        [[ "${E2E_FORM_NAMES[${i}]}" == "$1" ]] || continue
        [[ $# -lt 2 || "${E2E_FORM_VALUES[${i}]}" == "$2" ]] || continue
        [[ "${E2E_FORM_KINDS[${i}]}" == checkbox ]] || fail "$1 is not a box"
        E2E_FIELD="${i}"
        return
    done
    fail "the form posting to ${E2E_FORM_ACTION} has no box named $1${2:+ valued $2}"
}

# Ticks a box of the form read last, as a person does: the box named $1, or the one valued $2.
tick() {
    find_box "$@"
    E2E_FORM_TICKED[E2E_FIELD]=yes
}

# Unticks a box of the form read last, as `tick` finds it.
untick() {
    find_box "$@"
    E2E_FORM_TICKED[E2E_FIELD]=no
}

# Picks the choice valued $2 among those named $1 of the form read last, as a person does, which
# leaves the others of that name unpicked.
pick() {
    local i found=no
    for i in "${!E2E_FORM_NAMES[@]}"; do
        [[ "${E2E_FORM_NAMES[${i}]}" == "$1" && "${E2E_FORM_KINDS[${i}]}" == radio ]] || continue
        E2E_FORM_TICKED[i]=no
        if [[ "${E2E_FORM_VALUES[${i}]}" == "$2" ]]; then
            E2E_FORM_TICKED[i]=yes
            found=yes
        fi
    done
    [[ "${found}" == yes ]] || fail "the form posting to ${E2E_FORM_ACTION} has no choice named $1 valued $2"
}

# The values of the boxes named $1 of the form read last, in the form's order, separated by
# spaces: every one, or with `ticked` as $2 only those ticked, empty when none is.
boxes() {
    local i values=()
    for i in "${!E2E_FORM_NAMES[@]}"; do
        [[ "${E2E_FORM_NAMES[${i}]}" == "$1" && "${E2E_FORM_KINDS[${i}]}" == checkbox ]] || continue
        [[ "${2:-}" != ticked || "${E2E_FORM_TICKED[${i}]}" == yes ]] || continue
        values+=("${E2E_FORM_VALUES[${i}]}")
    done
    printf '%s' "${values[*]}"
}

# A text percent-encoded byte by byte, as a browser encodes a GET form's field: letters, digits
# and `-._~` as they are, anything else, an accented letter's bytes included, as %XX.
url_encode() {
    local LC_ALL=C text="$1" encoded="" char i
    for ((i = 0; i < ${#text}; i++)); do
        char="${text:i:1}"
        case "${char}" in
            [a-zA-Z0-9.~_-]) encoded+="${char}" ;;
            *) encoded+="$(printf '%%%02X' "'${char}")" ;;
        esac
    done
    printf '%s' "${encoded}"
}

# The indexes of the fields of the form read last that a browser sends, one per line: a box or a
# choice only when it is ticked.
sent_fields() {
    local i
    for i in "${!E2E_FORM_NAMES[@]}"; do
        case "${E2E_FORM_KINDS[${i}]}" in
            checkbox | radio) [[ "${E2E_FORM_TICKED[${i}]}" == yes ]] || continue ;;
        esac
        printf '%s\n' "${i}"
    done
}

# Presses the form read last, as the browser does. A GET form, such as the header's search box,
# opens the page at its action with its fields in the query string, as open_page does. A POST
# form posts exactly its action and fields with the site's Origin, urlencoded or as a multipart
# body in the order of its fields as its enctype says, and expects the 303 every posting form of
# the site answers; it sets E2E_LOCATION.
press() {
    if [[ "${E2E_FORM_METHOD}" == get ]]; then
        local query="" i
        for i in $(sent_fields); do
            query+="${query:+&}$(url_encode "${E2E_FORM_NAMES[${i}]}")=$(url_encode "${E2E_FORM_VALUES[${i}]}")"
        done
        # The query goes before a fragment the action names, which a browser keeps.
        local fragment=""
        [[ "${E2E_FORM_ACTION}" == *"#"* ]] && fragment="#${E2E_FORM_ACTION#*#}"
        open_page "${E2E_FORM_ACTION%%#*}?${query}${fragment}"
        return
    fi
    local args=(-H "Origin: ${E2E_URL}") i sent=0 name value
    for i in $(sent_fields); do
        name="${E2E_FORM_NAMES[${i}]}"
        value="${E2E_FORM_VALUES[${i}]}"
        if [[ "${E2E_FORM_ENCODING}" == urlencoded ]]; then
            args+=(--data-urlencode "${name}=${value}")
        elif [[ "${E2E_FORM_KINDS[${i}]}" == file ]]; then
            # The control is `required`, so a browser sends no form whose file is not chosen.
            [[ -n "${value}" ]] || fail "no file is attached to ${name} of the form posting to ${E2E_FORM_ACTION}"
            args+=(-F "${name}=@${value}")
        else
            # Taken as text, so a value that starts with `@` or `<` is not read as a file.
            args+=(--form-string "${name}=${value}")
        fi
        sent=$((sent + 1))
    done
    # A form with nothing to send still posts an empty form body.
    [[ "${sent}" -gt 0 ]] || args+=(--data "")
    request POST "${E2E_FORM_ACTION}" "${args[@]}"
    [[ "${E2E_STATUS}" == 303 ]] ||
        fail "POST ${E2E_FORM_ACTION} answered ${E2E_STATUS}, not 303: ${E2E_BODY:0:300}"
    [[ -n "${E2E_LOCATION}" ]] || fail "POST ${E2E_FORM_ACTION} answered 303 with no Location"
}

# Presses the button of the form read last that says $1 and names where it goes itself, as a browser
# does: its action and method take the place of the form's, and its name and value, if it has them, go
# with the fields, after them: every such button of the site comes after any field of its name.
press_button() {
    local pattern="<button([^>]*)>$1</button>" action method name
    [[ "${E2E_FORM_MARKUP}" =~ ${pattern} ]] ||
        fail "the form posting to ${E2E_FORM_ACTION} has no button \"$1\""
    action="$(attribute "${BASH_REMATCH[0]%%>*}>" formAction)"
    method="$(attribute "${BASH_REMATCH[0]%%>*}>" formMethod)"
    [[ -n "${action}" && -n "${method}" ]] || fail "the button \"$1\" on ${E2E_PAGE} names no action and method"
    name="$(attribute "${BASH_REMATCH[0]%%>*}>" name)"
    if [[ -n "${name}" ]]; then
        E2E_FORM_NAMES+=("${name}")
        E2E_FORM_VALUES+=("$(attribute "${BASH_REMATCH[0]%%>*}>" value)")
        E2E_FORM_KINDS+=(hidden)
        E2E_FORM_TICKED+=(no)
    fi
    E2E_FORM_ACTION="${action}"
    E2E_FORM_METHOD="${method}"
    press
}

# Presses the form read last as a browser whose session ended while the page was open does: with
# no cookie at all. The cookies come back afterwards, for the checks that follow.
press_without_cookies() {
    local -A kept=()
    local name
    for name in "${!E2E_COOKIES[@]}"; do
        kept["${name}"]="${E2E_COOKIES[${name}]}"
    done
    E2E_COOKIES=()
    press
    for name in "${!kept[@]}"; do
        E2E_COOKIES["${name}"]="${kept[${name}]}"
    done
}

# Sessions kept by `keep_session`, by the name it was given: each as the `Cookie` header that
# carries it, "name=value; name=value", since a cookie's value holds no `;`.
declare -A E2E_KEPT=()

# Keeps the browser's cookies under the name $1, so a later check can browse as that Member
# again with `browse_as $1`, with no second Login code.
keep_session() {
    E2E_KEPT["$1"]="$(cookie_header)"
}

# Replaces the browser's cookies with those `keep_session` kept under the name $1.
browse_as() {
    [[ -v "E2E_KEPT[$1]" ]] || fail "no session was kept as $1"
    local pair
    local -a pairs=()
    E2E_COOKIES=()
    [[ -n "${E2E_KEPT[$1]}" ]] && IFS=';' read -ra pairs <<<"${E2E_KEPT[$1]}"
    for pair in "${pairs[@]}"; do
        pair="${pair# }"
        E2E_COOKIES["${pair%%=*}"]="${pair#*=}"
    done
}

# Sets the browser's cookies aside, so the checks that follow run as nobody, or as another Member
# who logs in, until `take_session_back` restores them. One session aside at a time.
put_session_aside() {
    keep_session aside
    E2E_COOKIES=()
}

take_session_back() {
    browse_as aside
    unset 'E2E_KEPT[aside]'
}

# Follows the 303 just answered: fetches the page its Location names, as open_page does.
follow() {
    # A helper that fails inside "$(...)" exits only that subshell, so its answer is assigned on
    # a line of its own, where `set -e` stops the run.
    local path
    path="$(location_path "${E2E_LOCATION}")"
    open_page "${path}"
}

# The Location answered last must match the extended regular expression $1.
expect_location() {
    [[ "${E2E_LOCATION}" =~ $1 ]] || fail "the 303 went to ${E2E_LOCATION}, expected $1"
}

# The page fetched last must hold the text $1, as written in the HTML, which $2 describes. Taken
# literally, so a posted title with a `.` or a `?` matches only itself.
expect_page() {
    grep -qF -- "$1" <<<"${E2E_BODY}" || fail "${E2E_PAGE} shows no $2"
}

# Narrows the page fetched last to one part of it, from the first occurrence of $1 to the first
# $2 after it, both kept, which $3 describes; `read_form` and `expect_page` then read only that
# part, such as one card of a list. Taken literally, as `expect_page` takes its text.
look_within() {
    local start="$1" end="$2" part
    [[ "${E2E_BODY}" == *"${start}"* ]] || fail "${E2E_PAGE} shows no $3"
    part="${start}${E2E_BODY#*"${start}"}"
    [[ "${part}" == *"${end}"* ]] || fail "the $3 on ${E2E_PAGE} has no ${end}"
    E2E_BODY="${part%%"${end}"*}${end}"
}

# The lines of the `prod` container's log, Node's and Rust's, that hold the text $1, taken
# literally; empty when none does.
prod_log_lines() {
    "${E2E_COMPOSE[@]}" logs --no-log-prefix prod 2>&1 | grep -F "$1" || true
}

# The Login code the `prod` container's log holds for the address $1: the last one sent to it, once
# the log has more than the $2 lines about that address it had before the code was asked for, so a
# code an earlier run was sent is never taken for it.
login_code_for() {
    local email="$1" before="$2" line code
    for _ in $(seq 10); do
        line="$(prod_log_lines "\"address\":\"${email}\"" | tail -n "+$((before + 1))" | tail -n 1)"
        if [[ "${line}" =~ \"code\":\"([0-9]{6})\" ]]; then
            code="${BASH_REMATCH[1]}"
            printf '%s' "${code}"
            return
        fi
        sleep 1
    done
    fail "the prod container's log has no Login code for ${email}"
}

# Logs in at the address $1 through the site, as a person does: opens the login page at $2 (/entrar
# unless given, such as the address a pill links to), asks it for a Login code, reads it from the
# container's log and sends it. One Login code per call, so a run stays under the login limits
# (ADR 0015). Lands on the page the login returns to, or, for an address with no Member, on the one
# that asks for a Username, in E2E_PAGE and E2E_BODY.
log_in() {
    ask_for_login_code "$1" "${2:-/entrar}"
    type_login_code "$1"
}

# The first half of `log_in`: asks for a Login code for the address $1 at the login page $2, and
# lands on the code page. Sets E2E_CODES_BEFORE, how many codes the log already had for the address.
ask_for_login_code() {
    local email="$1"
    E2E_CODES_BEFORE="$(prod_log_lines "\"address\":\"${email}\"" | wc -l)"
    open_page "$2"
    read_form email
    fill email "${email}"
    press
    follow
    [[ "${E2E_PAGE}" == /entrar/codigo* ]] || fail "asking for a code landed on ${E2E_PAGE}"
}

# The second half: types the Login code just sent to the address $1 on the code page, read last.
type_login_code() {
    local email="$1" code
    read_form code
    # On a line of its own, as in `follow`.
    code="$(login_code_for "${email}" "${E2E_CODES_BEFORE}")"
    fill code "${code}"
    press
    follow
}

# Logs in a new Member with the address $1 as `log_in` does, from the login page at $3, and picks
# the Username $2 with both boxes ticked. Lands on the page the login returns to.
log_in_new_member() {
    log_in "$1" "${3:-/entrar}"
    pick_username "$2"
}

# Picks the Username $1 with both boxes ticked on the page that asks for one, read last.
pick_username() {
    local username="$1"
    [[ "${E2E_PAGE}" == /entrar/nombre* ]] || fail "a right code for a new address landed on ${E2E_PAGE}"
    read_form username
    fill username "${username}"
    tick is_15_or_older
    tick accepts_privacy_notice
    press
    follow
}
