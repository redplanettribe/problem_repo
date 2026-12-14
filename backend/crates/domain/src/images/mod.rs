//! **Images** and **Avatars**: the pictures a **Member** attaches to a post or shows on their
//! **Public page** (GLOSSARY.md), kept as objects in a store the API alone reads and writes
//! (ADR 0024), and only as the cleaned copy a cleaner made of the file the **Member** sent.

pub mod application;
mod image;
mod limits;

pub(crate) use image::is_written_key;
pub use image::{ImageError, ImageKey, NewImage, NotAdded, image_description, judge_adding};
pub use limits::{
    AVATAR_CHANGE_CAPS, AVATAR_SIDE, DESCRIPTION_CHARS_MAX, FILE_BYTES_MAX, IMAGE_LARGE_SIDE,
    IMAGE_SMALL_SIDE, IMAGE_UPLOAD_CAPS, IMAGES_PER_PROBLEM_MAX, PIXELS_MAX,
    UNHELD_OBJECT_KEPT_FOR, UPLOADS_KEPT_FOR, fit_within,
};
