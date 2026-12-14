//! The HTTP adapter: the route that adds an **Image**, the multipart form it reads, and where
//! the browser is sent after it.
//!
//! This layer hands the upload to its use case with `infrastructure`'s adapters; nothing flows
//! the other way.

mod image_outcome;
mod requests;
mod routes;
mod upload_form;

pub use routes::routes;
