//! The HTTP adapter: the handlers and the response DTOs they answer with.
//!
//! `responses` stays private to this module, so `infrastructure` cannot name a DTO: the compiler
//! keeps that half of "http and infrastructure never import each other".

mod responses;
mod routes;

pub use routes::routes;
