//! The `__Host-login` cookie, which names one browser's login attempt (ADR 0012). Only this
//! API sets it.

use axum::http::HeaderMap;
use time::Duration;

use super::cookies::{ATTRIBUTES, cleared_cookie, cookie_value};
use crate::members::infrastructure::LoginToken;

/// The name of the cookie that carries a login attempt's token. The `__Host-` prefix makes a
/// browser refuse it unless it is `Secure`, has `Path=/` and names no `Domain`.
pub const LOGIN_COOKIE: &str = "__Host-login";

/// How long the browser keeps the cookie. Longer than the 10 minutes a **Login code** lasts,
/// so the page can still say whose code ran out and offer another; an hour, because that is
/// as long as anything the cookie names is held (ADR 0012).
const LIFETIME: Duration = Duration::hours(1);

/// The `Set-Cookie` value that hands `token` to the browser when its **Login code** is sent.
#[must_use]
pub fn login_cookie(token: &LoginToken) -> String {
    format!(
        "{LOGIN_COOKIE}={}; {ATTRIBUTES}; Max-Age={}",
        token.as_text(),
        LIFETIME.whole_seconds(),
    )
}

/// How long the browser keeps the cookie of a **Pending login**. Far longer than the hour the
/// Pending login is held (ADR 0012), on purpose: a person who comes back after that hour still
/// carries the cookie, which by then names nothing, and that is how the login page knows to
/// tell them too much time passed. The cookie alone is a random token that logs nobody in.
const PENDING_LOGIN_LIFETIME: Duration = Duration::days(1);

/// The `Set-Cookie` value that hands `token` to the browser again once its **Login code** is
/// verified and its attempt is a **Pending login**.
pub fn pending_login_cookie(token: &LoginToken) -> String {
    format!(
        "{LOGIN_COOKIE}={}; {ATTRIBUTES}; Max-Age={}",
        token.as_text(),
        PENDING_LOGIN_LIFETIME.whole_seconds(),
    )
}

/// The `Set-Cookie` value that makes the browser forget its login cookie, once the attempt it
/// names is gone.
pub fn cleared_login_cookie() -> String {
    cleared_cookie(LOGIN_COOKIE)
}

/// The login token the request's cookies carry, or `None` when they carry none this API could
/// have issued.
pub fn login_token(headers: &HeaderMap) -> Option<LoginToken> {
    cookie_value(headers, LOGIN_COOKIE).and_then(LoginToken::parse)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use axum::http::{HeaderValue, header};

    use super::*;

    fn cookies(value: &str) -> HeaderMap {
        [(header::COOKIE, HeaderValue::from_str(value).unwrap())]
            .into_iter()
            .collect()
    }

    #[test]
    fn the_cookie_lasts_an_hour_and_is_kept_from_scripts_other_sites_and_plain_http() {
        let token = LoginToken::generate().unwrap();

        assert_eq!(
            login_cookie(&token),
            format!(
                "__Host-login={}; HttpOnly; Secure; Path=/; SameSite=Lax; Max-Age=3600",
                token.as_text()
            )
        );
    }

    #[test]
    fn the_cookie_of_a_pending_login_outlasts_the_hour_it_is_held() {
        let token = LoginToken::generate().unwrap();

        assert_eq!(
            pending_login_cookie(&token),
            format!(
                "__Host-login={}; HttpOnly; Secure; Path=/; SameSite=Lax; Max-Age=86400",
                token.as_text()
            )
        );
    }

    #[test]
    fn the_cleared_cookie_expires_at_once_with_the_attributes_it_was_set_with() {
        assert_eq!(
            cleared_login_cookie(),
            "__Host-login=; HttpOnly; Secure; Path=/; SameSite=Lax; Max-Age=0"
        );
    }

    #[test]
    fn the_token_is_read_from_among_other_cookies() {
        let token = LoginToken::generate().unwrap();
        let header = format!("__Host-session=abc; {LOGIN_COOKIE}={}", token.as_text());

        let read = login_token(&cookies(&header)).unwrap();

        assert_eq!(read.hash(), token.hash());
    }

    #[test]
    fn a_request_without_the_cookie_or_with_one_that_is_no_token_carries_no_token() {
        assert!(login_token(&HeaderMap::new()).is_none());
        assert!(login_token(&cookies("__Host-session=abc")).is_none());
        assert!(login_token(&cookies("__Host-login=not-a-token")).is_none());
    }
}
