//! The HTTP adapter: the handlers and the response DTOs they answer with, and a Problem's
//! address on the site.
//!
//! This layer calls `infrastructure`'s read queries and maps their read models with `From`;
//! nothing flows the other way. `responses` stays private to this module, so `infrastructure`
//! cannot name a DTO: the compiler keeps that direction.

mod address;
mod responses;
mod routes;

pub use address::{problem_number, problem_number_path, problem_path};
pub use routes::routes;
