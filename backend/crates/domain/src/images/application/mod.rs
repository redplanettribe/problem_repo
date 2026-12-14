//! The use cases of the Images feature and the ports they need.

mod add_image;
mod clean_up_pictures;
mod delete_image;
mod erase_image;
#[cfg(test)]
pub(crate) mod fakes;
mod ports;
mod reconcile_pictures;

pub use add_image::{AddImageError, AddImageRequest, ImageAdded, add_image};
pub use clean_up_pictures::{CleanUpPicturesError, clean_up_pictures};
pub use delete_image::{DeleteImageError, delete_image, delete_objects};
pub use erase_image::{EraseImageError, erase_image};
pub use ports::{
    CleanedImage, CleanedJpeg, Cleaner, CleaningRefusal, DroppedPictures, HeldPictures,
    ImageRepository, ObjectStore, StoreError, StoredObject,
};
pub use reconcile_pictures::{ReconcilePicturesError, reconcile_pictures};
