//! The HTTP adapter: the route that adds an **Image**, the route that deletes one, and where
//! the browser is sent after each; and the addresses an **Image** is fetched from. The
//! multipart body an upload reads is the shared `http::upload_form`, which an **Avatar's**
//! upload reads too.
//!
//! This layer hands the upload and the deletion to their use cases with `infrastructure`'s
//! adapters; nothing flows the other way.

mod image_outcome;
mod requests;
mod routes;

pub use routes::{routes, serving_routes};
