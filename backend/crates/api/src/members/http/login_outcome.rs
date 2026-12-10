//! Where the browser is sent after it asked for a **Login code** (spec #120).
//!
//! The form is a plain HTML one, so every answer is a `303` to a page of the site, and an
//! answer that sent nothing names why with a short code in the query string. The page picks
//! the Spanish copy for the code. An email address never travels in a URL.

use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use time::Duration;

use super::login_cookie::login_cookie;
use crate::members::infrastructure::LoginToken;

/// The page with the form that asks for a code.
const LOGIN_PAGE: &str = "/entrar";

/// The page that says the code was sent.
const CODE_PAGE: &str = "/entrar/codigo";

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
