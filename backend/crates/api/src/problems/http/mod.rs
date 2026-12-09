//! The HTTP adapter: the handlers and the response DTOs they answer with.
//!
//! This layer calls `infrastructure`'s read queries and maps their read models with `From`;
//! nothing flows the other way. `responses` stays private to this module, so `infrastructure`
//! cannot name a DTO: the compiler keeps that direction.

mod responses;
mod routes;

pub use routes::routes;
