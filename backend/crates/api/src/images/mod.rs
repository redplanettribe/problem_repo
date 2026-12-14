//! **Images** and **Avatars**: the pictures a **Member** attaches to a post or shows on their
//! **Public page** (GLOSSARY.md). Their bytes are kept in a store the API alone reads and
//! writes (ADR 0024): the adapters of the `domain` crate's `ObjectStore` port, one of which
//! `IMAGE_STORE` selects, and the adapter of its `Cleaner` port, which makes the JPEGs that are
//! kept of a file. A **Member** adds an **Image** to a **Problem** they posted, and deletes one,
//! through the routes here; they sit under the Problems' in `app.rs`, since an **Image** hangs
//! from one. The
//! addresses an **Image** is fetched from sit under `/api/v1/images`, named by its key alone.

mod http;
mod infrastructure;

pub use http::{routes, serving_routes};
pub use infrastructure::{
    DirectoryStore, InvalidBucketSettings, JpegCleaner, MemoryStore, StoreAdapter,
    image_upload_cap_reached,
};
