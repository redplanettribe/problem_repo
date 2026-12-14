//! A handwritten fake of the cleaner, for the use cases' unit tests.

use std::cell::Cell;

use super::ports::{CleanedImage, CleanedJpeg, Cleaner, CleaningRefusal};
use crate::images::{AVATAR_SIDE, IMAGE_LARGE_SIDE, IMAGE_SMALL_SIDE};

/// A cleaner that decodes nothing: it answers fixed versions, or the refusal it was told to,
/// and counts the files it was handed.
#[derive(Default)]
pub struct FakeCleaner {
    refusal: Option<CleaningRefusal>,
    handed: Cell<usize>,
}

impl FakeCleaner {
    /// A cleaner that refuses every file for `refusal`.
    pub fn refusing(refusal: CleaningRefusal) -> Self {
        Self {
            refusal: Some(refusal),
            handed: Cell::new(0),
        }
    }

    /// How many files it was handed.
    pub fn handed(&self) -> usize {
        self.handed.get()
    }

    fn answer<T>(&self, cleaned: T) -> Result<T, CleaningRefusal> {
        self.handed.set(self.handed.get() + 1);
        self.refusal.map_or(Ok(cleaned), Err)
    }
}

/// The fake's version of a file: bytes that name it, at the given size.
pub fn cleaned_jpeg(name: &str, width: u32, height: u32) -> CleanedJpeg {
    CleanedJpeg {
        bytes: name.as_bytes().to_vec(),
        width,
        height,
    }
}

impl Cleaner for FakeCleaner {
    async fn clean_image(&self, _file: Vec<u8>) -> Result<CleanedImage, CleaningRefusal> {
        self.answer(CleanedImage {
            large: cleaned_jpeg("large", IMAGE_LARGE_SIDE, IMAGE_LARGE_SIDE * 3 / 4),
            small: cleaned_jpeg("small", IMAGE_SMALL_SIDE, IMAGE_SMALL_SIDE * 3 / 4),
        })
    }

    async fn clean_avatar(&self, _file: Vec<u8>) -> Result<CleanedJpeg, CleaningRefusal> {
        self.answer(cleaned_jpeg("avatar", AVATAR_SIDE, AVATAR_SIDE))
    }
}
