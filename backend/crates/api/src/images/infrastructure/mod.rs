//! The adapters of the store pictures are kept in, of the cleaner that makes what is kept, and
//! of the repository the rows of **Images** are kept in; the log of uploads, which an
//! **Avatar's** change is counted and logged in too; and where a new key comes from.
//!
//! Nothing here imports from `http`, the feature's or the shared one.

mod bucket_store;
mod cleaner;
mod decode_queue;
mod directory_store;
mod image_key;
mod image_repository;
mod memory_store;
mod queries;
mod read_models;
mod s3_xml;
mod sample_rows;
mod store;
mod upload_log;

pub use bucket_store::InvalidBucketSettings;
pub use cleaner::{Cleaning, JpegCleaner, MeasuredCleaner};
pub use directory_store::DirectoryStore;
pub use image_key::new_image_key;
pub use image_repository::PgImageRepository;
pub use memory_store::MemoryStore;
pub use queries::{avatar_change_cap_reached, image_upload_cap_reached, images_of};
pub use read_models::ImageReadModel;
pub use sample_rows::{SampleImageRow, add_sample_image, set_sample_avatar};
pub use store::StoreAdapter;
pub use upload_log::{UploadKind, judge_upload, log_upload};
