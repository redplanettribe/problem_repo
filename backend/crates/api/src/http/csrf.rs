//! The CSRF defence: the API refuses any state-changing request a browser did not make from the
//! site itself (ADR 0011).
//!
//! A browser says where a request comes from in `Sec-Fetch-Site`, which a page cannot set or
//! change. A browser too old to send it still sends `Origin` on every non-safe request, and that
//! is compared with the configured `PUBLIC_ORIGIN`. `Host` and `x-forwarded-host` are never
//! read: behind Node they name whatever the proxy chain says, not the site the visitor is on.

use std::fmt;
use std::str::FromStr;

use axum::extract::{Request, State};
use axum::http::uri::Authority;
use axum::http::{HeaderMap, HeaderName, Method, header};
use axum::middleware::Next;
use axum::response::Response;

use crate::app::AppState;
use crate::http::error::AppError;

const SEC_FETCH_SITE: HeaderName = HeaderName::from_static("sec-fetch-site");

/// The only `Sec-Fetch-Site` value a write is accepted with. `same-site` is a sibling
/// subdomain and `none` is a navigation the visitor typed, neither of which is the site's form.
const SAME_ORIGIN: &str = "same-origin";

/// The origin the site is served from, in the form a browser serialises it in `Origin`:
/// a lowercase scheme and host, and the port only when it is not the scheme's default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicOrigin(String);

/// Why a `PUBLIC_ORIGIN` value was refused; it carries the value so the start-up error shows it.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("not an origin (a scheme, a host and an optional port, with no path): {0}")]
pub struct InvalidPublicOrigin(String);

impl FromStr for PublicOrigin {
    type Err = InvalidPublicOrigin;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        serialise_origin(value)
            .map(Self)
            .ok_or_else(|| InvalidPublicOrigin(value.to_owned()))
    }
}

impl fmt::Display for PublicOrigin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// `value` as a browser would send it in `Origin`, or `None` when it is not an origin.
fn serialise_origin(value: &str) -> Option<String> {
    let (scheme, rest) = value.split_once("://")?;
    let scheme = scheme.to_ascii_lowercase();
    let default_port = match scheme.as_str() {
        "http" => 80,
        "https" => 443,
        _ => return None,
    };
    // Parsing as an authority refuses a path, a query and a fragment, a trailing slash included.
    let authority: Authority = rest.parse().ok()?;
    let host = authority.host();
    if host.is_empty() {
        return None;
    }
    // Whatever follows the host must be a port; this also refuses `user@host`.
    let port = match authority.as_str().strip_prefix(host)? {
        "" => None,
        after_host => Some(parse_port(after_host.strip_prefix(':')?)?),
    };
    let host = host.to_ascii_lowercase();
    Some(match port {
        Some(port) if port != default_port => format!("{scheme}://{host}:{port}"),
        _ => format!("{scheme}://{host}"),
    })
}

/// A port written in digits only: `u16`'s own parser would also take a leading `+`.
fn parse_port(value: &str) -> Option<u16> {
    if value.bytes().all(|byte| byte.is_ascii_digit()) {
        value.parse().ok()
    } else {
        None
    }
}

/// The middleware around every route: lets safe methods through and refuses any other request
/// that is not provably from the site itself.
pub async fn refuse_cross_site_writes(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Result<Response, AppError> {
    if is_safe(request.method()) || is_from_the_site(request.headers(), &state.public_origin) {
        Ok(next.run(request).await)
    } else {
        Err(AppError::CrossSite)
    }
}

/// The methods RFC 9110 defines as safe; no route changes state on them (ADR 0011).
fn is_safe(method: &Method) -> bool {
    [Method::GET, Method::HEAD, Method::OPTIONS, Method::TRACE].contains(method)
}

fn is_from_the_site(headers: &HeaderMap, public_origin: &PublicOrigin) -> bool {
    match single_value(headers, &SEC_FETCH_SITE) {
        HeaderValues::One(site) => site == SAME_ORIGIN.as_bytes(),
        HeaderValues::Absent => match single_value(headers, &header::ORIGIN) {
            HeaderValues::One(origin) => origin == public_origin.0.as_bytes(),
            HeaderValues::Absent | HeaderValues::Repeated => false,
        },
        HeaderValues::Repeated => false,
    }
}

/// A browser sends each of these headers once, so a repeated one proves nothing.
enum HeaderValues<'a> {
    Absent,
    One(&'a [u8]),
    Repeated,
}

fn single_value<'a>(headers: &'a HeaderMap, name: &HeaderName) -> HeaderValues<'a> {
    let mut values = headers.get_all(name).iter();
    match (values.next(), values.next()) {
        (None, _) => HeaderValues::Absent,
        (Some(value), None) => HeaderValues::One(value.as_bytes()),
        (Some(_), Some(_)) => HeaderValues::Repeated,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn serialised(value: &str) -> Option<String> {
        value.parse::<PublicOrigin>().ok().map(|o| o.to_string())
    }

    #[test]
    fn an_origin_is_kept_as_a_browser_serialises_it() {
        for (value, expected) in [
            ("https://example.org", "https://example.org"),
            ("http://localhost:3000", "http://localhost:3000"),
            ("HTTPS://Example.ORG", "https://example.org"),
            ("https://example.org:443", "https://example.org"),
            ("http://example.org:80", "http://example.org"),
            ("https://example.org:80", "https://example.org:80"),
            ("http://[::1]:3000", "http://[::1]:3000"),
        ] {
            assert_eq!(serialised(value).as_deref(), Some(expected), "{value}");
        }
    }

    #[test]
    fn anything_but_a_scheme_a_host_and_a_port_is_refused() {
        for value in [
            "",
            "example.org",
            "localhost:3000",
            "//example.org",
            "ftp://example.org",
            "https://",
            "https://:443",
            "https://example.org/",
            "https://example.org/path",
            "https://example.org?query",
            "https://example.org#fragment",
            "https://user@example.org",
            "https://user:secret@example.org",
            "https://example.org:",
            "https://example.org:port",
            "https://example.org:+443",
            "https://example.org:-1",
            "https://example.org:99999",
            "https://example.org https://other.example",
            " https://example.org",
        ] {
            assert_eq!(serialised(value), None, "{value:?}");
        }
    }
}
