//! Where the browser is sent after it asked for a **Login code**, after it typed one, after
//! it picked a **Username** or pressed "Cancelar", after its **Member** accepted a changed
//! **Privacy notice**, and after they left the site (spec #120).
//!
//! Every form is a plain HTML one, so every answer is a `303` to a page of the site, and an
//! answer that sent nothing, logged nobody in or made nobody a **Member** names why with a
//! code of its page's set (`outcome_codes.rs`), whose Spanish copy the page picks. An email
//! address never travels in a URL; a refused **Username** does, so its field can be refilled.
//!
//! A login on the way somewhere returns the person there instead of the home page, but only
//! to a page on the fixed list of [`LoginDestination`], so login cannot be used as an open
//! redirect (specs #202, #237, #333, #402 and #480).

use axum::http::header;
use axum::response::{AppendHeaders, IntoResponse, Response};
use domain::members::{DestinationNumber, LoginDestination, UsernameError};
use domain::problems::{PostKind, PostNumber};
use time::Duration;

use super::login_cookie::{cleared_login_cookie, login_cookie, pending_login_cookie};
use super::outcome_codes::{
    ConsentPageError, LoginCodePageError, LoginCodePageNotice, LoginPageError, UsernamePageError,
};
use super::session_cookie::{cleared_session_cookie, session_cookie};
use crate::comments::{comment_form_path, comment_path};
use crate::http::redirect::{
    percent_encoded, see_other, see_other_with_code, with_code, with_parameter,
};
use crate::http::site_pages::{self, HOME_PAGE, LOGIN_PAGE, RECONSENT_PAGE, destination_in_query};
use crate::http::wait::minutes_in_query;
use crate::members::infrastructure::{LoginToken, SessionToken};
use crate::problems::{HomePageNotice, post_number_path, problem_number_path};
use crate::solutions::{addressing_block_path, proposing_block_path, solution_number_path};

/// The page that says the code was sent and asks for it.
const CODE_PAGE: &str = "/entrar/codigo";

/// The page where a person who is not a **Member** yet picks a **Username**.
const USERNAME_PAGE: &str = "/entrar/nombre";

/// The form a **Member** posts a **Problem** with.
const POSTING_FORM: &str = "/publicar";

/// The list of **Problems** ordered by **Votes**, most first.
const MOST_VOTED: &str = "/problemas?orden=votos";

/// The form a **Member** posts a **Solution** with, started from no **Problem's** page.
const SOLUTION_POSTING_FORM: &str = "/publicar/solucion";

/// To the code page, with the cookie that names the attempt.
pub fn code_sent(token: &LoginToken) -> Response {
    see_other_with_cookie(CODE_PAGE.to_owned(), token)
}

/// To the code page, which says the earlier code no longer works.
pub fn code_sent_again(token: &LoginToken) -> Response {
    see_other_with_cookie(with_code(CODE_PAGE, LoginCodePageNotice::SentAgain), token)
}

/// Back to the form: what was typed is not an email address. The form passes `destination`
/// on again.
pub fn invalid_address(destination: Option<LoginDestination>) -> Response {
    back_to_login_page(LoginPageError::InvalidAddress, None, destination)
}

/// Back to the form: a cap on the address or the client is reached for another `wait`, told
/// in whole minutes, rounded up. The form passes `destination` on again.
pub fn too_many(wait: Duration, destination: Option<LoginDestination>) -> Response {
    let minutes = ((wait.whole_seconds() + 59) / 60).max(1);
    back_to_login_page(LoginPageError::TooMany, Some(minutes), destination)
}

/// Back to the form: no code can be sent right now, to anyone. The form passes `destination`
/// on again.
pub fn sending_is_closed(destination: Option<LoginDestination>) -> Response {
    back_to_login_page(LoginPageError::SendingClosed, None, destination)
}

/// To `destination`, or the home page, logged in: the session cookie takes the place of the
/// login cookie, whose attempt is gone.
pub fn logged_in(token: &SessionToken, destination: Option<LoginDestination>) -> Response {
    see_other_logged_in(landing(destination, HOME_PAGE), token)
}

/// On to the page that asks for a **Username**: the code is right and the address is no
/// **Member**'s yet. The login cookie is set again, to outlast the hour the **Pending login**
/// is held: without it the browser would drop the cookie before the hold ends, and with it a
/// person who comes back too late can be told so.
pub fn pending_login(token: &LoginToken) -> Response {
    let cookie = [(header::SET_COOKIE, pending_login_cookie(token))];
    (cookie, see_other(USERNAME_PAGE.to_owned())).into_response()
}

/// To `destination`, or else the home page, which welcomes the new **Member** by their
/// **Username**. The session cookie takes the place of the login cookie, whose **Pending
/// login** is gone.
pub fn became_member(token: &SessionToken, destination: Option<LoginDestination>) -> Response {
    see_other_logged_in(
        landing(
            destination,
            &with_code(HOME_PAGE, HomePageNotice::BecameMember),
        ),
        token,
    )
}

/// To `destination`, or else the home page, which says which **Username** the person already
/// had: another browser made them a **Member** first, and this one is logged in as that
/// Member.
pub fn already_a_member(token: &SessionToken, destination: Option<LoginDestination>) -> Response {
    see_other_logged_in(
        landing(
            destination,
            &with_code(HOME_PAGE, HomePageNotice::AlreadyMember),
        ),
        token,
    )
}

/// Back to the form that asks for a code: this browser has no **Pending login**, most likely
/// because its hour passed.
pub fn no_pending_login() -> Response {
    see_other_with_code(LOGIN_PAGE, LoginPageError::NoPendingLogin)
}

/// Back to the **Username** page, naming the rule `typed` breaks, or that it is not
/// available, whatever the reason.
pub fn username_refused(error: UsernameError, typed: &str) -> Response {
    back_to_username_page(error.into(), typed)
}

/// Back to the **Username** page: one of the two boxes was not ticked.
pub fn boxes_not_ticked(typed: &str) -> Response {
    back_to_username_page(UsernamePageError::BoxesNotTicked, typed)
}

/// To the home page, with nothing kept: the person pressed "Cancelar", so the browser forgets
/// its login cookie too.
pub fn cancelled() -> Response {
    let cookie = [(header::SET_COOKIE, cleared_login_cookie())];
    (cookie, see_other(HOME_PAGE.to_owned())).into_response()
}

/// To the home page, which says the person left the site: they are nobody's **Member** now,
/// so the browser forgets its session cookie, and its login cookie with it, since whatever
/// that named for their address is erased too.
pub fn left_the_site() -> Response {
    let cookies = AppendHeaders([
        (header::SET_COOKIE, cleared_session_cookie()),
        (header::SET_COOKIE, cleared_login_cookie()),
    ]);
    (
        cookies,
        see_other_with_code(HOME_PAGE, HomePageNotice::LeftTheSite),
    )
        .into_response()
}

/// To the form that asks for a code: nobody is logged in, so nobody left. The private pages
/// send a logged-out person there too.
pub fn nobody_to_leave() -> Response {
    site_pages::log_in_first(None)
}

/// To the home page: the **Member**'s consent is to the **Privacy notice** in force, so the
/// site no longer asks them.
pub fn privacy_notice_accepted() -> Response {
    see_other(HOME_PAGE.to_owned())
}

/// Back to the page that asks a **Member** to accept the **Privacy notice** in force: its box
/// was not ticked.
pub fn consent_box_not_ticked() -> Response {
    see_other_with_code(RECONSENT_PAGE, ConsentPageError::BoxNotTicked)
}

/// To the form that asks for a code: nobody is logged in, so nobody accepted anything. The
/// private pages send a logged-out person there too.
pub fn nobody_to_accept() -> Response {
    site_pages::log_in_first(None)
}

/// Back to the code page: what was typed is not 6 digits.
pub fn not_a_code() -> Response {
    see_other_with_code(CODE_PAGE, LoginCodePageError::NotSixDigits)
}

/// Back to the code page, which reads the tries left from the attempt: the code is not the
/// one that was sent.
pub fn wrong_code() -> Response {
    see_other_with_code(CODE_PAGE, LoginCodePageError::Wrong)
}

/// Back to the code page, which offers a new code: this one no longer works.
pub fn void_code() -> Response {
    see_other_with_code(CODE_PAGE, LoginCodePageError::Void)
}

/// Back to the code page, as for any code that no longer works: this browser carries a login
/// cookie whose attempt is gone, so it is the browser that asked. The cookie outlives the
/// attempt, which the hourly cleanup deletes once the code has run out and a login deletes at
/// once.
pub fn attempt_is_gone() -> Response {
    void_code()
}

/// Back to the code page: this browser carries no login cookie, so the code was asked for
/// from another one.
pub fn other_browser() -> Response {
    see_other_with_code(CODE_PAGE, LoginCodePageError::OtherBrowser)
}

/// The page of the site `destination` names, or `otherwise` when there is none.
/// A **Problem's** page, and a **Solution's**, is its bare number, which redirects to its
/// current address, or renders the `404` page when the **Member** may not see it, as when one
/// somebody else posted was **Hidden** meanwhile. A browser carries the fragment of the block that
/// proposes a **Solution**, or that says one addresses another **Problem**, along that redirect, and
/// that of the form for a **Comment**. A **Comment's** address redirects to where it is read.
fn landing(destination: Option<LoginDestination>, otherwise: &str) -> String {
    destination.map_or_else(
        || otherwise.to_owned(),
        |destination| match destination {
            LoginDestination::PostingForm => POSTING_FORM.to_owned(),
            LoginDestination::MostVoted => MOST_VOTED.to_owned(),
            LoginDestination::ProblemPage(number) => problem_number_path(number.get()),
            LoginDestination::ProposingBlock(number) => proposing_block_path(number.get()),
            LoginDestination::SolutionPage(number) => solution_number_path(number.get()),
            LoginDestination::AddressingBlock(number) => addressing_block_path(number.get()),
            LoginDestination::SolutionPostingForm => SOLUTION_POSTING_FORM.to_owned(),
            LoginDestination::CommentForm(kind, post) => comment_form_path(&post_page(kind, post)),
            LoginDestination::Comment {
                kind,
                post,
                comment,
            } => comment_path(&post_page(kind, post), comment.get()),
        },
    )
}

/// The page of the post of `kind` with that number, whatever its slug.
fn post_page(kind: PostKind, number: DestinationNumber) -> String {
    post_number_path(PostNumber {
        kind,
        number: number.get(),
    })
}

/// Back to the login page with `code`, the minutes to wait when a cap refused, and `destination`'s code, so
/// the form passes it on again.
fn back_to_login_page(
    code: LoginPageError,
    minutes: Option<i64>,
    destination: Option<LoginDestination>,
) -> Response {
    let refused = with_parameter(with_code(LOGIN_PAGE, code), minutes.map(minutes_in_query));
    see_other(with_parameter(
        refused,
        destination.map(destination_in_query),
    ))
}

/// How much of a refused **Username** travels back in the URL. Twice the longest a Username
/// may be: enough to show the person what they typed, and a bound on the `Location` header.
const REFILLED_CHARACTERS: usize = 40;

fn back_to_username_page(code: UsernamePageError, typed: &str) -> Response {
    let refill: String = typed.chars().take(REFILLED_CHARACTERS).collect();
    see_other(with_parameter(
        with_code(USERNAME_PAGE, code),
        Some(format!("nombre={}", percent_encoded(&refill))),
    ))
}

fn see_other_logged_in(location: String, token: &SessionToken) -> Response {
    let cookies = AppendHeaders([
        (header::SET_COOKIE, session_cookie(token)),
        (header::SET_COOKIE, cleared_login_cookie()),
    ]);
    (cookies, see_other(location)).into_response()
}

fn see_other_with_cookie(location: String, token: &LoginToken) -> Response {
    let cookie = [(header::SET_COOKIE, login_cookie(token))];
    (cookie, see_other(location)).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn location(response: &Response) -> &str {
        response.headers()[header::LOCATION]
            .to_str()
            .unwrap_or_default()
    }

    #[test]
    fn the_wait_is_told_in_whole_minutes_rounded_up() {
        for (seconds, expected) in [(1, 1), (59, 1), (60, 1), (61, 2), (3_240, 54), (3_241, 55)] {
            let response = too_many(Duration::seconds(seconds), None);

            assert_eq!(
                location(&response),
                format!("/entrar?error=limite&minutos={expected}"),
                "{seconds} seconds"
            );
        }
    }

    #[test]
    fn a_refused_username_travels_back_percent_encoded() {
        let response = username_refused(UsernameError::ContainsSpace, "Ana María&x=1");

        assert_eq!(
            location(&response),
            "/entrar/nombre?error=espacios&nombre=Ana%20Mar%C3%ADa%26x%3D1"
        );
    }

    #[test]
    fn only_the_first_40_characters_of_a_refused_username_travel_back() {
        let response = username_refused(UsernameError::TooLong, &"ñ".repeat(500));

        assert_eq!(
            location(&response),
            format!("/entrar/nombre?error=largo&nombre={}", "%C3%B1".repeat(40))
        );
    }

    #[test]
    fn the_login_page_is_given_the_destination_back_with_why_no_code_was_sent() {
        let destination = Some(LoginDestination::PostingForm);

        assert_eq!(
            location(&invalid_address(destination)),
            "/entrar?error=correo&destino=publicar"
        );
        assert_eq!(
            location(&too_many(Duration::minutes(3), destination)),
            "/entrar?error=limite&minutos=3&destino=publicar"
        );
        assert_eq!(
            location(&sending_is_closed(destination)),
            "/entrar?error=cerrado&destino=publicar"
        );
        assert_eq!(location(&invalid_address(None)), "/entrar?error=correo");
    }

    #[test]
    fn a_wait_that_just_ended_is_still_told_as_a_minute() {
        assert_eq!(
            location(&too_many(Duration::ZERO, None)),
            "/entrar?error=limite&minutos=1"
        );
    }
}
