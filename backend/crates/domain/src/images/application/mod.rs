//! The use cases of the Images feature and the ports they need.

mod add_image;
#[cfg(test)]
mod fakes;
mod ports;

pub use add_image::{AddImageError, AddImageRequest, add_image};
pub use ports::{
    CleanedImage, CleanedJpeg, Cleaner, CleaningRefusal, ImageRepository, NotAdded, ObjectStore,
    StoreError, StoredObject,
};
