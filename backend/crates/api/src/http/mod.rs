//! Shared HTTP pieces every feature's handlers use: the Problem Details error, pagination, the
//! client a request comes from, the CSRF check, the `303` a form is answered with and the pages
//! every feature sends a browser to, what was typed in a form that a refusal carries back, the
//! answer of a stored picture, the multipart body of an upload, a cap's wait and who a post was
//! posted by. Nothing here belongs to a single feature.

pub mod client;
pub mod csrf;
pub mod error;
pub mod pagination;
pub mod picture;
pub mod posted_by;
pub mod redirect;
pub mod site_pages;
pub mod typed_in_query;
pub mod upload_form;
pub mod wait;
