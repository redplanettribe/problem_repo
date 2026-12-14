//! The adapters of the store pictures are kept in, and of the cleaner that makes what is kept.
//!
//! Nothing here imports from `http`, the feature's or the shared one.

mod bucket_store;
mod cleaner;
mod decode_queue;
mod directory_store;
mod memory_store;
mod s3_xml;
mod store;

pub use bucket_store::InvalidBucketSettings;
pub use cleaner::JpegCleaner;
pub use directory_store::DirectoryStore;
pub use memory_store::MemoryStore;
pub use store::StoreAdapter;
