//! The `303 See Other` every plain HTML form is answered with (ADR 0001): each feature's
//! outcome module picks the page and the outcome code, and this sends the browser there.

use std::fmt::{self, Display, Formatter};

use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use utoipa::ToSchema;

/// What an outcome code tells the page it is sent to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutcomeKind {
    /// What the person sent was refused.
    Error,
    /// What the person asked for was done.
    Notice,
}

impl OutcomeKind {
    /// The query parameter the site reads the code from.
    const fn parameter(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Notice => "aviso",
        }
    }
}

/// The set of outcome codes one page of the site can receive, all of one kind (ADR 0028).
///
/// Implement it only for the enum of a page's whole set, never for one nested in it: the site
/// checks its copy against the set, published in the API contract. Every variant is a unit one,
/// or holds an enum whose variants are, so that the enum serializes to the bare code.
pub trait OutcomeCode: Serialize + ToSchema {
    /// Whether the page reads the set as `error` or as `aviso`.
    const KIND: OutcomeKind;
}

/// The address of `page` with `code` in its query string, after what `page` already has there, as a
/// narrowed list does. A value that travels with the code follows it as `&<name>=<value>`, and a
/// fragment comes last, so `page` has none.
pub fn with_code<C: OutcomeCode>(page: &str, code: C) -> String {
    let separator = if page.contains('?') { '&' } else { '?' };
    format!("{page}{separator}{}={}", C::KIND.parameter(), Bare(code))
}

/// A `303 See Other` to `page`, told `code`.
pub fn see_other_with_code(page: &str, code: impl OutcomeCode) -> Response {
    see_other(with_code(page, code))
}

/// `code` alone, for an outcome module that still builds its addresses from strings because its
/// page has no set yet: spec #388 converts the last of them, and this goes with it.
pub fn bare_code(code: impl Serialize) -> String {
    Bare(code).to_string()
}

/// `address`, which ends in an outcome code, with `parameter` after it when there is one.
pub fn with_parameter(address: String, parameter: Option<String>) -> String {
    match parameter {
        Some(parameter) => format!("{address}&{parameter}"),
        None => address,
    }
}

/// A code as the contract spells it, without the quotes JSON puts around it.
struct Bare<C>(C);

impl<C: Serialize> Display for Bare<C> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        self.0.serialize(formatter)
    }
}

/// A `303 See Other` to `location`, a page of the site.
pub fn see_other(location: String) -> Response {
    (StatusCode::SEE_OTHER, [(header::LOCATION, location)]).into_response()
}

/// `text` as the value of a query parameter: every byte but RFC 3986's unreserved ones is
/// percent-encoded, so whatever a person typed stays one value and a valid header.
pub fn percent_encoded(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}
