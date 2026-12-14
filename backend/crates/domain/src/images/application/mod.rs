//! The use cases of the Images feature and the ports they need.

mod add_image;
#[cfg(test)]
mod fakes;
mod ports;

pub use add_image::{AddImageError, AddImageRequest, ImageAdded, add_image};
pub use ports::{
    CleanedImage, CleanedJpeg, Cleaner, CleaningRefusal, ImageRepository, ObjectStore, StoreError,
    StoredObject,
};
