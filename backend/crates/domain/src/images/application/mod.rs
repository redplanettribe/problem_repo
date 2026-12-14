//! The use cases of the Images feature and the ports they need.

mod add_image;
mod clean_up_pictures;
mod delete_image;
#[cfg(test)]
pub(crate) mod fakes;
mod ports;

pub use add_image::{AddImageError, AddImageRequest, ImageAdded, add_image};
pub use clean_up_pictures::{CleanUpPicturesError, clean_up_pictures};
pub use delete_image::{DeleteImageError, delete_image, delete_objects};
pub use ports::{
    CleanedImage, CleanedJpeg, Cleaner, CleaningRefusal, HeldPictures, ImageRepository,
    ObjectStore, StoreError, StoredObject,
};
