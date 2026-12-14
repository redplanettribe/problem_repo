//! The use cases of the Images feature and the ports they need.

mod add_image;
mod delete_image;
#[cfg(test)]
pub(crate) mod fakes;
mod ports;

pub use add_image::{AddImageError, AddImageRequest, ImageAdded, add_image};
pub use delete_image::{DeleteImageError, delete_image, delete_objects};
pub use ports::{
    CleanedImage, CleanedJpeg, Cleaner, CleaningRefusal, ImageRepository, ObjectStore, StoreError,
    StoredObject,
};
