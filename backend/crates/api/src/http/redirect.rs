//! The `303 See Other` every plain HTML form is answered with (ADR 0001): each feature's
//! outcome module picks the page and the outcome code, and this sends the browser there.

use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};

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
