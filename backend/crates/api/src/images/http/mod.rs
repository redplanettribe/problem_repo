//! The HTTP adapter: the routes that add an **Image** to a post of each kind, the routes that
//! delete one, and where the browser is sent after each; the DTOs of an **Image** in the read of
//! its post; and the addresses an **Image** is fetched from. The
//! multipart body an upload reads is the shared `http::upload_form`, which an **Avatar's**
//! upload reads too.
//!
//! This layer hands the upload and the deletion to their use cases with `infrastructure`'s
//! adapters; nothing flows the other way.

mod image_outcome;
mod outcome_codes;
mod requests;
mod responses;
mod routes;

pub use responses::{ImageAddingResponse, ImageResponse};
pub use routes::{routes, serving_routes, solution_routes};
