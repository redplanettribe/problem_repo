//! The adapters of the store pictures are kept in.
//!
//! Nothing here imports from `http`, the feature's or the shared one.

mod directory_store;
mod memory_store;
mod store;

pub use directory_store::DirectoryStore;
pub use memory_store::MemoryStore;
pub use store::StoreAdapter;
