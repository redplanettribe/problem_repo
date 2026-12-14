//! The HTTP adapter: the route that adds an **Image**, the multipart form it reads, the route
//! that deletes one, and where the browser is sent after each; and the addresses an **Image**
//! is fetched from.
//!
//! This layer hands the upload and the deletion to their use cases with `infrastructure`'s adapters; nothing flows
//! the other way.

mod image_outcome;
mod requests;
mod routes;
mod upload_form;

pub use routes::{routes, serving_routes};
