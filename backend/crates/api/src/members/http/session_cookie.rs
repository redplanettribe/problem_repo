//! The `__Host-session` cookie (ADR 0011). Only this API sets or clears it.

use axum::http::{HeaderMap, HeaderValue, header};
use domain::members::Session;

use crate::members::infrastructure::SessionToken;

/// The name of the cookie that carries a session's token. The `__Host-` prefix makes a browser
/// refuse it unless it is `Secure`, has `Path=/` and names no `Domain`, so no other host can
/// set one.
pub const SESSION_COOKIE: &str = "__Host-session";

/// What every cookie this API sets carries besides its value: unreadable by scripts, sent only
/// over HTTPS (browsers count `http://localhost` as that), to every path of this host alone,
/// and with a link followed from another site but not with a request another site makes.
const ATTRIBUTES: &str = "HttpOnly; Secure; Path=/; SameSite=Lax";

/// The `Set-Cookie` value that hands `token` to the browser at login.
///
/// The cookie lasts as long as a session can and is never set again, so it never outlives the
/// session: the idle limit is held in the session's row instead.
#[must_use]
pub fn session_cookie(token: &SessionToken) -> String {
    format!(
        "{SESSION_COOKIE}={}; {ATTRIBUTES}; Max-Age={}",
        token.as_text(),
        Session::ABSOLUTE_LIFETIME.whole_seconds(),
    )
}

/// The `Set-Cookie` value that makes the browser forget its session cookie.
pub fn cleared_session_cookie() -> String {
    format!("{SESSION_COOKIE}=; {ATTRIBUTES}; Max-Age=0")
}

/// The session token the request's cookies carry, or `None` when they carry none this API
/// could have issued.
pub fn session_token(headers: &HeaderMap) -> Option<SessionToken> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value: &HeaderValue| value.to_str().ok())
        .flat_map(|cookies| cookies.split(';'))
        .filter_map(|cookie| cookie.trim().split_once('='))
        .find(|(name, _)| *name == SESSION_COOKIE)
        .and_then(|(_, value)| SessionToken::parse(value))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn cookies(values: &[&str]) -> HeaderMap {
        values
            .iter()
            .map(|value| (header::COOKIE, HeaderValue::from_str(value).unwrap()))
            .collect()
    }

    #[test]
    fn the_token_is_read_from_among_other_cookies() {
        let token = SessionToken::generate().unwrap();
        let header = format!("theme=dark; {SESSION_COOKIE}={}; other=1", token.as_text());

        let read = session_token(&cookies(&[&header])).unwrap();

        assert_eq!(read.hash(), token.hash());
    }

    #[test]
    fn the_token_is_read_from_a_second_cookie_header() {
        let token = SessionToken::generate().unwrap();
        let header = format!("{SESSION_COOKIE}={}", token.as_text());

        let read = session_token(&cookies(&["theme=dark", &header])).unwrap();

        assert_eq!(read.hash(), token.hash());
    }

    #[test]
    fn a_request_without_the_cookie_carries_no_token() {
        assert!(session_token(&HeaderMap::new()).is_none());
        assert!(session_token(&cookies(&["theme=dark"])).is_none());
    }

    #[test]
    fn a_cookie_whose_name_only_ends_like_the_sessions_carries_no_token() {
        let token = SessionToken::generate().unwrap();
        let header = format!("x{SESSION_COOKIE}={}", token.as_text());

        assert!(session_token(&cookies(&[&header])).is_none());
    }

    #[test]
    fn a_cookie_that_is_not_a_token_carries_no_token() {
        let header = format!("{SESSION_COOKIE}=not-a-token");

        assert!(session_token(&cookies(&[&header])).is_none());
    }

    #[test]
    fn the_cleared_cookie_expires_at_once_with_the_attributes_it_was_set_with() {
        assert_eq!(
            cleared_session_cookie(),
            "__Host-session=; HttpOnly; Secure; Path=/; SameSite=Lax; Max-Age=0"
        );
    }
}
