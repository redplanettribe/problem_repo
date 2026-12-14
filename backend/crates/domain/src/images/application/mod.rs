//! The ports of the Images feature.

#[cfg(test)]
#[expect(
    dead_code,
    reason = "the use cases of spec #281 that add an Image and set an Avatar are its first callers"
)]
mod fakes;
mod ports;

pub use ports::{
    CleanedImage, CleanedJpeg, Cleaner, CleaningRefusal, ObjectStore, StoreError, StoredObject,
};
