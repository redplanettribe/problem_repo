//! **Images** and **Avatars**: the pictures a **Member** attaches to a post or shows on their
//! **Public page** (GLOSSARY.md). Their bytes are kept in a store the API alone reads and
//! writes (ADR 0024), which this feature starts with: the adapters of the `domain` crate's
//! `ObjectStore` port, one of which `IMAGE_STORE` selects, and the adapter of its `Cleaner`
//! port, which makes the JPEGs that are kept of a file.

mod infrastructure;

pub use infrastructure::{
    DirectoryStore, InvalidBucketSettings, JpegCleaner, MemoryStore, StoreAdapter,
};
