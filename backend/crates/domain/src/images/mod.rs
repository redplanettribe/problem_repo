//! **Images** and **Avatars**: the pictures a **Member** attaches to a post or shows on their
//! **Public page** (GLOSSARY.md), kept as objects in a store the API alone reads and writes
//! (ADR 0024), and only as the cleaned copy a cleaner made of the file the **Member** sent.

pub mod application;
mod limits;

pub use limits::{
    AVATAR_SIDE, FILE_BYTES_MAX, IMAGE_LARGE_SIDE, IMAGE_SMALL_SIDE, PIXELS_MAX, fit_within,
};
