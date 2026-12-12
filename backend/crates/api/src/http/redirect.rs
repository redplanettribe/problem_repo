//! The `303 See Other` every plain HTML form is answered with (ADR 0001): each feature's
//! outcome module picks the page and the outcome code, and this sends the browser there.

use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};

/// A `303 See Other` to `location`, a page of the site.
pub fn see_other(location: String) -> Response {
    (StatusCode::SEE_OTHER, [(header::LOCATION, location)]).into_response()
}
