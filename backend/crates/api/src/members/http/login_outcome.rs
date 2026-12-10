//! Where the browser is sent after it asked for a **Login code**, and after it typed one
//! (spec #120).
//!
//! Both forms are plain HTML ones, so every answer is a `303` to a page of the site, and an
//! answer that sent nothing, or logged nobody in, names why with a short code in the query
//! string. The page picks
//! the Spanish copy for the code. An email address never travels in a URL.

use axum::http::{StatusCode, header};
use axum::response::{AppendHeaders, IntoResponse, Response};
use time::Duration;

use super::login_cookie::{cleared_login_cookie, login_cookie};
use super::session_cookie::session_cookie;
use crate::members::infrastructure::{LoginToken, SessionToken};

/// The home page, where a **Member** lands once logged in.
const HOME_PAGE: &str = "/";

/// The page with the form that asks for a code.
const LOGIN_PAGE: &str = "/entrar";

/// The page that says the code was sent and asks for it.
const CODE_PAGE: &str = "/entrar/codigo";

/// The page where a person who is not a **Member** yet picks a **Username**.
const USERNAME_PAGE: &str = "/entrar/nombre";

/// To the code page, with the cookie that names the attempt.
pub fn code_sent(token: &LoginToken) -> Response {
    see_other_with_cookie(CODE_PAGE.to_owned(), token)
}

/// To the code page, which says the earlier code no longer works.
pub fn code_sent_again(token: &LoginToken) -> Response {
    see_other_with_cookie(format!("{CODE_PAGE}?aviso=reenviado"), token)
}

/// Back to the form: what was typed is not an email address.
pub fn invalid_address() -> Response {
    see_other(format!("{LOGIN_PAGE}?error=correo"))
}

/// Back to the form: a cap on the address or the client is reached for another `wait`, told
/// in whole minutes, rounded up.
pub fn too_many(wait: Duration) -> Response {
    let minutes = ((wait.whole_seconds() + 59) / 60).max(1);
    see_other(format!("{LOGIN_PAGE}?error=limite&minutos={minutes}"))
}

/// Back to the form: no code can be sent right now, to anyone.
pub fn sending_is_closed() -> Response {
    see_other(format!("{LOGIN_PAGE}?error=cerrado"))
}

/// To the home page, logged in: the session cookie takes the place of the login cookie, whose
/// attempt is gone.
pub fn logged_in(token: &SessionToken) -> Response {
    let headers = AppendHeaders([
        (header::LOCATION, HOME_PAGE.to_owned()),
        (header::SET_COOKIE, session_cookie(token)),
        (header::SET_COOKIE, cleared_login_cookie()),
    ]);
    (StatusCode::SEE_OTHER, headers).into_response()
}

/// On to the page that asks for a **Username**: the code is right and the address is no
/// **Member**'s yet.
pub fn no_member_yet() -> Response {
    see_other(USERNAME_PAGE.to_owned())
}

/// Back to the code page: what was typed is not 6 digits.
pub fn not_a_code() -> Response {
    see_other(format!("{CODE_PAGE}?error=formato"))
}

/// Back to the code page, which reads the tries left from the attempt: the code is not the
/// one that was sent.
pub fn wrong_code() -> Response {
    see_other(format!("{CODE_PAGE}?error=incorrecto"))
}

/// Back to the code page, which offers a new code: this one no longer works.
pub fn void_code() -> Response {
    see_other(format!("{CODE_PAGE}?error=caducado"))
}

/// Back to the code page: this browser has no login attempt, so the code was asked for from
/// another one.
pub fn other_browser() -> Response {
    see_other(format!("{CODE_PAGE}?error=navegador"))
}

fn see_other(location: String) -> Response {
    (StatusCode::SEE_OTHER, [(header::LOCATION, location)]).into_response()
}

fn see_other_with_cookie(location: String, token: &LoginToken) -> Response {
    let headers = [
        (header::LOCATION, location),
        (header::SET_COOKIE, login_cookie(token)),
    ];
    (StatusCode::SEE_OTHER, headers).into_response()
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
            let response = too_many(Duration::seconds(seconds));

            assert_eq!(
                location(&response),
                format!("/entrar?error=limite&minutos={expected}"),
                "{seconds} seconds"
            );
        }
    }

    #[test]
    fn a_wait_that_just_ended_is_still_told_as_a_minute() {
        assert_eq!(
            location(&too_many(Duration::ZERO)),
            "/entrar?error=limite&minutos=1"
        );
    }
}
