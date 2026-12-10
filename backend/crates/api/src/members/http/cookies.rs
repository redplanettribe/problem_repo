//! What the two cookies this API sets share (ADR 0011).

use axum::http::{HeaderMap, HeaderValue, header};

/// What every cookie this API sets carries besides its value: unreadable by scripts, sent only
/// over HTTPS (browsers count `http://localhost` as that), to every path of this host alone,
/// and with a link followed from another site but not with a request another site makes.
pub const ATTRIBUTES: &str = "HttpOnly; Secure; Path=/; SameSite=Lax";

/// The `Set-Cookie` value that makes the browser forget the cookie called `name`: it expires at
/// once, with the attributes it was set with, or the browser would keep it.
pub fn cleared_cookie(name: &str) -> String {
    format!("{name}=; {ATTRIBUTES}; Max-Age=0")
}

/// The value of the cookie called `name` among the request's cookies, if it carries one.
pub fn cookie_value<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value: &HeaderValue| value.to_str().ok())
        .flat_map(|cookies| cookies.split(';'))
        .filter_map(|cookie| cookie.trim().split_once('='))
        .find(|(cookie_name, _)| *cookie_name == name)
        .map(|(_, value)| value)
}
